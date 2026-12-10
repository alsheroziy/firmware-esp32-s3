mod sntp;

use alloc::boxed::Box;
use core::sync::atomic::{AtomicU32, Ordering};

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_net::{Runner, Stack, StackResources};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer};
use esp_hal::peripherals::WIFI;
use esp_hal::rng::Rng;
use esp_radio::wifi::scan::ScanConfig;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{
    AuthenticationMethod, AuthenticationMethodConfig, Config, ControllerConfig, Interface,
    WifiController,
};
use heapless::{String, Vec};
use log::{info, warn};
use static_cell::StaticCell;

pub const MAX_NETWORKS: usize = 16;
const RETRY: Duration = Duration::from_secs(10);
const SNTP_PERIOD: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPoint {
    pub ssid: String<32>,
    pub rssi: i8,
    pub secure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiEvent {
    Scanning,
    Networks(Box<Vec<AccessPoint, MAX_NETWORKS>>),
    Connecting(String<32>),
    Connected(String<32>),
    Address(String<16>),
    Disconnected,
    Failed(String<32>),
    TimeSynced(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiCommand {
    Scan,
    Connect(String<32>),
}

pub static EVENTS: Channel<CriticalSectionRawMutex, WifiEvent, 8> = Channel::new();
pub static COMMANDS: Channel<CriticalSectionRawMutex, WifiCommand, 4> = Channel::new();

static UNIX_AT_BOOT: AtomicU32 = AtomicU32::new(0);

pub fn unix_time() -> Option<u64> {
    match UNIX_AT_BOOT.load(Ordering::Relaxed) {
        0 => None,
        base => Some(base as u64 + Instant::now().as_secs()),
    }
}

fn publish(event: WifiEvent) {
    if EVENTS.try_send(event).is_err() {
        warn!("wifi: event queue full");
    }
}

fn short(text: &str) -> String<32> {
    let mut out = String::new();
    for ch in text.chars() {
        if out.push(ch).is_err() {
            break;
        }
    }
    out
}

struct Target {
    ssid: String<32>,
    password: Option<String<64>>,
}

fn configured() -> Option<Target> {
    let ssid = option_env!("WIFI_SSID")?;
    let mut password = String::new();
    password
        .push_str(option_env!("WIFI_PASSWORD").unwrap_or(""))
        .ok()?;
    Some(Target {
        ssid: short(ssid),
        password: (!password.is_empty()).then_some(password),
    })
}

fn station(target: &Target) -> Option<Config> {
    let auth = match &target.password {
        Some(p) => AuthenticationMethodConfig::Wpa2Personal(p.as_str().try_into().ok()?),
        None => AuthenticationMethodConfig::Open,
    };
    Some(Config::Station(
        StationConfig::default()
            .with_ssid(target.ssid.as_str().try_into().ok()?)
            .with_authentication(auth),
    ))
}

pub fn start(spawner: &Spawner, wifi: WIFI<'static>) -> bool {
    let target = configured();
    let initial = target
        .as_ref()
        .and_then(station)
        .unwrap_or(Config::Station(StationConfig::default()));
    let controller = match WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(initial),
    ) {
        Ok(c) => c,
        Err(e) => {
            warn!("wifi: init failed: {e:?}");
            return false;
        }
    };

    static RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();
    let rng = Rng::new();
    let seed = ((rng.random() as u64) << 32) | rng.random() as u64;
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(Default::default()),
        RESOURCES.init(StackResources::new()),
        seed,
    );

    let tokens = (
        net_task(runner),
        control_task(controller, target),
        address_task(stack),
    );
    match tokens {
        (Ok(net), Ok(control), Ok(address)) => {
            spawner.spawn(net);
            spawner.spawn(control);
            spawner.spawn(address);
        }
        _ => {
            warn!("wifi: failed to spawn tasks");
            return false;
        }
    }
    info!(
        "wifi: started, target {}",
        configured().map(|t| t.ssid).unwrap_or_default()
    );
    true
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface>) -> ! {
    runner.run().await
}

async fn scan(controller: &mut WifiController<'static>) -> Vec<AccessPoint, MAX_NETWORKS> {
    publish(WifiEvent::Scanning);
    let mut found: Vec<AccessPoint, MAX_NETWORKS> = Vec::new();
    match controller
        .scan_async(&ScanConfig::default().with_max(MAX_NETWORKS))
        .await
    {
        Ok(list) => {
            for ap in list {
                let ssid = short(ap.ssid.as_str());
                if ssid.is_empty() || found.iter().any(|f| f.ssid == ssid) {
                    continue;
                }
                let secure = !matches!(ap.auth_method, None | Some(AuthenticationMethod::None));
                let _ = found.push(AccessPoint {
                    ssid,
                    rssi: ap.signal_strength,
                    secure,
                });
            }
            found.sort_unstable_by_key(|a| core::cmp::Reverse(a.rssi));
            info!("wifi: scan found {} networks", found.len());
            for ap in &found {
                info!(
                    "  {:>4} dBm {} {}",
                    ap.rssi,
                    if ap.secure { "*" } else { " " },
                    ap.ssid
                );
            }
        }
        Err(e) => warn!("wifi: scan failed: {e:?}"),
    }
    publish(WifiEvent::Networks(Box::new(found.clone())));
    found
}

async fn connect(controller: &mut WifiController<'static>, target: &Target) -> bool {
    let Some(config) = station(target) else {
        publish(WifiEvent::Failed(short("Bad credentials")));
        return false;
    };
    if let Err(e) = controller.set_config(&config) {
        warn!("wifi: config failed: {e:?}");
        publish(WifiEvent::Failed(short("Config error")));
        return false;
    }
    publish(WifiEvent::Connecting(target.ssid.clone()));
    info!("wifi: connecting to {}", target.ssid);
    match controller.connect_async().await {
        Ok(_) => {
            info!("wifi: connected to {}", target.ssid);
            publish(WifiEvent::Connected(target.ssid.clone()));
            true
        }
        Err(e) => {
            warn!("wifi: connect failed: {e:?}");
            publish(WifiEvent::Failed(target.ssid.clone()));
            false
        }
    }
}

fn pick(
    networks: &[AccessPoint],
    ssid: &str,
    configured: &Option<Target>,
) -> Result<Target, &'static str> {
    let ap = networks
        .iter()
        .find(|ap| ap.ssid == ssid)
        .ok_or("No such network")?;
    if let Some(c) = configured
        && c.ssid == ap.ssid
    {
        return Ok(Target {
            ssid: c.ssid.clone(),
            password: c.password.clone(),
        });
    }
    if ap.secure {
        Err("Password needed")
    } else {
        Ok(Target {
            ssid: ap.ssid.clone(),
            password: None,
        })
    }
}

#[embassy_executor::task]
async fn control_task(mut controller: WifiController<'static>, configured: Option<Target>) -> ! {
    let mut networks = scan(&mut controller).await;
    let mut target = configured.as_ref().map(|c| Target {
        ssid: c.ssid.clone(),
        password: c.password.clone(),
    });

    loop {
        if let Some(t) = &target
            && !controller.is_connected()
        {
            connect(&mut controller, t).await;
        }

        let wait = async {
            if controller.is_connected() {
                let _ = controller.wait_for_disconnect_async().await;
                false
            } else {
                Timer::after(RETRY).await;
                true
            }
        };
        match select(COMMANDS.receive(), wait).await {
            Either::First(WifiCommand::Scan) => {
                networks = scan(&mut controller).await;
            }
            Either::First(WifiCommand::Connect(ssid)) => {
                match pick(&networks, &ssid, &configured) {
                    Ok(t) => {
                        if controller.is_connected() {
                            let _ = controller.disconnect_async().await;
                        }
                        target = Some(t);
                    }
                    Err(reason) => publish(WifiEvent::Failed(short(reason))),
                }
            }
            Either::Second(false) => {
                info!("wifi: disconnected");
                publish(WifiEvent::Disconnected);
            }
            Either::Second(true) => {}
        }
    }
}

#[embassy_executor::task]
async fn address_task(stack: Stack<'static>) -> ! {
    loop {
        stack.wait_config_up().await;
        if let Some(config) = stack.config_v4() {
            let mut ip: String<16> = String::new();
            let _ = core::fmt::write(&mut ip, format_args!("{}", config.address.address()));
            info!("wifi: ip {ip}");
            publish(WifiEvent::Address(ip));
        }
        loop {
            match sntp::query(stack).await {
                Ok(unix) => {
                    let base = unix.saturating_sub(Instant::now().as_secs());
                    UNIX_AT_BOOT.store(base as u32, Ordering::Relaxed);
                    info!("wifi: time synced, unix {unix}");
                    publish(WifiEvent::TimeSynced(unix));
                }
                Err(e) => warn!("wifi: sntp failed: {e:?}"),
            }
            let period = if unix_time().is_some() {
                SNTP_PERIOD
            } else {
                RETRY
            };
            match select(stack.wait_config_down(), Timer::after(period)).await {
                Either::First(()) => break,
                Either::Second(()) => {}
            }
        }
    }
}
