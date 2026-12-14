use alloc::string::String;
use alloc::vec::Vec;
use std::time::Duration;

use tixel_rs_core::protocol::{Tag, TixelHeader};
use zerocopy::FromBytes;

use crate::transport::Transport;

use super::{
    Channel, Interface, RECV_BUFFER_BYTES, TokioUdpTransport, TransportOption, UdpError,
    build_frame,
};

const PROBE_TIMEOUT: Duration = Duration::from_millis(200);
const PROBE_MSG_ID: u16 = 0xFFFF;

struct LinkLocalInterface {
    name: String,
    scope_id: u32,
}

fn link_local_interfaces() -> Result<Vec<LinkLocalInterface>, UdpError> {
    Ok(link_local_interfaces_in(if_addrs::get_if_addrs()?))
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

fn interface_exists(name: &str) -> bool {
    if_addrs::get_if_addrs()
        .map(|list| list.iter().any(|i| i.name == name))
        .unwrap_or(false)
}

pub(crate) async fn resolve(option: &TransportOption) -> Result<TokioUdpTransport, UdpError> {
    let send_buffer_bytes = option.send_buffer_bytes;
    match &option.iface {
        Interface::Auto => autodetect(send_buffer_bytes).await,
        Interface::Loopback(port) => {
            Ok(TokioUdpTransport::open_loopback(*port, send_buffer_bytes)?)
        }
        Interface::Name(name) => {
            let iface = link_local_interfaces()?
                .into_iter()
                .find(|i| i.name == *name)
                .ok_or_else(|| match interface_exists(name) {
                    true => UdpError::NoLinkLocalAddress(name.clone()),
                    false => UdpError::InterfaceNotFound(name.clone()),
                })?;
            Ok(TokioUdpTransport::open(iface.scope_id, send_buffer_bytes)?)
        }
    }
}

async fn autodetect(
    send_buffer_bytes: Option<core::num::NonZeroUsize>,
) -> Result<TokioUdpTransport, UdpError> {
    let mut responded = Vec::new();
    for iface in link_local_interfaces()? {
        let Ok(transport) = TokioUdpTransport::open(iface.scope_id, send_buffer_bytes) else {
            continue;
        };
        let channel = Channel::new(transport);
        if probe(&channel).await.unwrap_or(false) {
            responded.push((iface.name, channel));
        }
    }
    match responded.len() {
        0 => Err(UdpError::NoDeviceFound),
        1 => Ok(responded.pop().expect("checked len").1.into_transport()),
        _ => Err(UdpError::AmbiguousInterface(
            responded
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        )),
    }
}

async fn probe(channel: &Channel<TokioUdpTransport>) -> Result<bool, UdpError> {
    let frame = build_frame(PROBE_MSG_ID, Tag::ReadFirmwareVersion, |_| {});
    channel.send(channel.all_nodes(), &frame).await?;
    let deadline = TokioUdpTransport::after(channel.transport().now(), PROBE_TIMEOUT);
    let mut buf = [0; RECV_BUFFER_BYTES];
    loop {
        while let Some((len, _)) = channel.try_recv(&mut buf)? {
            let Ok((header, _)) = TixelHeader::read_from_prefix(&buf[..len]) else {
                continue;
            };
            if header.tag() == Tag::ReadFirmwareVersion && header.msg_id() == PROBE_MSG_ID {
                return Ok(true);
            }
        }
        if !channel.readable_until(Some(deadline)).await? {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use core::net::Ipv6Addr;

    use super::*;

    fn iface(name: &str, index: u32, ip: Ipv6Addr) -> if_addrs::Interface {
        if_addrs::Interface {
            name: name.into(),
            addr: if_addrs::IfAddr::V6(if_addrs::Ifv6Addr {
                ip,
                netmask: Ipv6Addr::UNSPECIFIED,
                prefixlen: 64,
                broadcast: None,
            }),
            index: Some(index),
            oper_status: if_addrs::IfOperStatus::Up,
            is_p2p: false,
            mac_addr: None,
            #[cfg(windows)]
            adapter_name: String::new(),
        }
    }

    #[test]
    fn an_interface_with_two_link_local_addresses_is_probed_once() {
        let found = link_local_interfaces_in(vec![
            iface("eth0", 2, Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
            iface("eth0", 2, Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 2)),
            iface("eth1", 3, Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 3)),
        ]);

        let found: Vec<_> = found
            .iter()
            .map(|i| (i.name.as_str(), i.scope_id))
            .collect();
        assert_eq!(found, [("eth0", 2), ("eth1", 3)]);
    }
}
