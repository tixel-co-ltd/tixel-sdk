use std::string::String;
use std::time::Duration;
use std::vec::Vec;

use tixel_firmware_protocol::gateway::{Tag, TixelHeader};
use zerocopy::FromBytes;

use crate::{
    Transport,
    transport::{RECV_BUFFER_BYTES, TransportExt, build_frame},
};

use super::{Interface, NetworkError, TokioUdpTransport, TransportOption};

const PROBE_TIMEOUT: Duration = Duration::from_millis(200);
const PROBE_MSG_ID: u16 = 0xFFFF;

struct LinkLocalInterface {
    name: String,
    scope_id: u32,
}

fn link_local_interfaces_in(ifaces: Vec<if_addrs::Interface>) -> Vec<LinkLocalInterface> {
    let mut out: Vec<LinkLocalInterface> = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() {
            continue;
        }
        let if_addrs::IfAddr::V6(v6) = &iface.addr else {
            continue;
        };
        if !v6.is_link_local() {
            continue;
        }
        let Some(scope_id) = iface.index else {
            continue;
        };
        if out.iter().any(|i| i.scope_id == scope_id) {
            continue;
        }
        out.push(LinkLocalInterface {
            name: iface.name,
            scope_id,
        });
    }
    out
}

pub async fn resolve(
    iface: &Interface,
    option: &TransportOption,
) -> Result<(String, TokioUdpTransport), NetworkError> {
    let send_buffer_bytes = option.send_buffer_bytes;
    match iface {
        Interface::Auto => autodetect(send_buffer_bytes).await,
        Interface::Loopback(port) => {
            let name = format!("{}:{}", "loopback", port);
            Ok((
                name,
                TokioUdpTransport::open_loopback(*port, send_buffer_bytes)?,
            ))
        }
        Interface::Name(name) => {
            let iface = link_local_interfaces_in(if_addrs::get_if_addrs()?)
                .into_iter()
                .find(|i| i.name == *name)
                .ok_or_else(|| {
                    match if_addrs::get_if_addrs()
                        .map(|list| list.iter().any(|i| i.name == *name))
                        .unwrap_or(false)
                    {
                        true => NetworkError::NoLinkLocalAddress(name.clone()),
                        false => NetworkError::InterfaceNotFound(name.clone()),
                    }
                })?;
            Ok((
                iface.name,
                TokioUdpTransport::open(iface.scope_id, send_buffer_bytes)?,
            ))
        }
    }
}

async fn autodetect(
    send_buffer_bytes: Option<std::num::NonZeroUsize>,
) -> Result<(String, TokioUdpTransport), NetworkError> {
    let mut responded = Vec::new();
    for iface in link_local_interfaces_in(if_addrs::get_if_addrs()?) {
        let Ok(transport) = TokioUdpTransport::open(iface.scope_id, send_buffer_bytes) else {
            continue;
        };
        if probe(&transport).await.unwrap_or(false) {
            tracing::debug!("Interface {} responded to probe", iface.name);
            responded.push((iface.name, transport));
        }
    }
    match responded.len() {
        0 => Err(NetworkError::NoDeviceFound),
        1 => Ok(responded.pop().expect("checked len")),
        _ => Err(NetworkError::AmbiguousInterface(
            responded
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        )),
    }
}

async fn probe(transport: &TokioUdpTransport) -> Result<bool, NetworkError> {
    let frame = build_frame(PROBE_MSG_ID, Tag::ReadFirmwareVersion, |_| {});
    transport.send(transport.all_devices_dst(), &frame).await?;
    let deadline = transport.now() + PROBE_TIMEOUT;
    let mut buf = [0; RECV_BUFFER_BYTES];
    loop {
        let Some((len, _)) = transport.recv_until(&mut buf, deadline).await? else {
            return Ok(false);
        };
        let Ok((header, _)) = TixelHeader::read_from_prefix(&buf[..len]) else {
            continue;
        };
        if header.tag() == Tag::ReadFirmwareVersion && header.msg_id() == PROBE_MSG_ID {
            return Ok(true);
        }
    }
}
