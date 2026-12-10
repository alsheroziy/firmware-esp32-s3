use embassy_net::dns::DnsQueryType;
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{IpEndpoint, Stack};
use embassy_time::{Duration, with_timeout};

const SERVER: &str = "pool.ntp.org";
const PORT: u16 = 123;
const LOCAL_PORT: u16 = 50123;
const NTP_TO_UNIX: u64 = 2_208_988_800;
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum SntpError {
    Dns,
    Socket,
    Timeout,
    BadReply,
}

pub async fn query(stack: Stack<'static>) -> Result<u64, SntpError> {
    let addrs = stack
        .dns_query(SERVER, DnsQueryType::A)
        .await
        .map_err(|_| SntpError::Dns)?;
    let addr = *addrs.first().ok_or(SntpError::Dns)?;

    let mut rx_meta = [PacketMetadata::EMPTY; 2];
    let mut tx_meta = [PacketMetadata::EMPTY; 2];
    let mut rx_buf = [0u8; 128];
    let mut tx_buf = [0u8; 128];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx_buf, &mut tx_meta, &mut tx_buf);
    socket.bind(LOCAL_PORT).map_err(|_| SntpError::Socket)?;

    let mut request = [0u8; 48];
    request[0] = 0x1B;
    socket
        .send_to(&request, IpEndpoint::new(addr, PORT))
        .await
        .map_err(|_| SntpError::Socket)?;

    let mut reply = [0u8; 48];
    let (len, _) = with_timeout(TIMEOUT, socket.recv_from(&mut reply))
        .await
        .map_err(|_| SntpError::Timeout)?
        .map_err(|_| SntpError::Socket)?;
    if len < 48 || reply[0] & 0x07 != 4 {
        return Err(SntpError::BadReply);
    }
    let secs = u32::from_be_bytes([reply[40], reply[41], reply[42], reply[43]]) as u64;
    secs.checked_sub(NTP_TO_UNIX)
        .filter(|&t| t > 0)
        .ok_or(SntpError::BadReply)
}
