use firmware_ui::{Dirty, Network, UiApp, WifiStatus};
use heapless::String;

use crate::services::wifi::WifiEvent;

#[derive(Default)]
pub struct WifiLink {
    ssid: Option<String<32>>,
}

impl WifiLink {
    pub fn apply(&mut self, app: &mut UiApp, event: WifiEvent) -> Dirty {
        match event {
            WifiEvent::Scanning => {
                if self.ssid.is_some() && matches!(app.wifi_status(), WifiStatus::Connected { .. })
                {
                    Dirty::NONE
                } else {
                    app.set_wifi_status(WifiStatus::Scanning)
                }
            }
            WifiEvent::Networks(list) => {
                let list = *list;
                let mut dirty = app.set_networks(list.into_iter().map(|ap| Network {
                    ssid: ap.ssid,
                    rssi: ap.rssi,
                    secure: ap.secure,
                }));
                if *app.wifi_status() == WifiStatus::Scanning {
                    dirty.merge(app.set_wifi_status(WifiStatus::Idle));
                }
                dirty
            }
            WifiEvent::Connecting(ssid) => {
                self.ssid = None;
                app.set_wifi_status(WifiStatus::Connecting(ssid))
            }
            WifiEvent::Connected(ssid) => {
                self.ssid = Some(ssid.clone());
                app.set_wifi_status(WifiStatus::Connected {
                    ssid,
                    ip: String::new(),
                })
            }
            WifiEvent::Address(ip) => match &self.ssid {
                Some(ssid) => {
                    let ssid = ssid.clone();
                    let mut dirty = app.set_wifi_status(WifiStatus::Connected { ssid, ip });
                    dirty.merge(app.show_toast("Wi-Fi connected"));
                    dirty
                }
                None => Dirty::NONE,
            },
            WifiEvent::Disconnected => {
                self.ssid = None;
                let mut dirty = app.set_wifi_status(WifiStatus::Idle);
                dirty.merge(app.show_toast("Wi-Fi disconnected"));
                dirty
            }
            WifiEvent::Failed(reason) => {
                self.ssid = None;
                let mut dirty = app.set_wifi_status(WifiStatus::Failed(reason.clone()));
                dirty.merge(app.show_toast(&reason));
                dirty
            }
            WifiEvent::TimeSynced(_) => Dirty::NONE,
        }
    }
}
