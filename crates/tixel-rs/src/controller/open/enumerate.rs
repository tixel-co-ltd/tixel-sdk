use std::format;
use std::net::Ipv6Addr;
use std::string::{String, ToString};
use std::time::Duration;
use std::vec::Vec;

use tixel_firmware_protocol::gateway::instruction::{
    AssignId, AssignIdResponse, Discover, DiscoverResponse, GatewayInstruction, ReadLinkStatus,
    ReadLinkStatusResponse, ResetId, ResetIdResponse, UnblockDownstream, UnblockDownstreamResponse,
};
use zerocopy::FromBytes;

use crate::command::ResponseError;
use crate::transport::{RECV_BUFFER_BYTES, Transport, TransportExt, build_frame, parse_frame};
use crate::udp::NetworkError;

pub(crate) struct Enumerator<'a, T> {
    transport: &'a T,
    pub(crate) config: EnumeratorConfig,
    pub(crate) msg_id: u16,
    discover_msg_ids: Vec<u16>,
    extra_discover_responses: usize,
}

pub(crate) struct EnumeratorConfig {
    pub(crate) retry: usize,
    pub(crate) reset_settle: Duration,
    pub(crate) reset_collect: Duration,
    pub(crate) discover_timeout: Duration,
    pub(crate) unicast_timeout: Duration,
    pub(crate) read_link_status_collect: Duration,
}

impl Default for EnumeratorConfig {
    fn default() -> Self {
        Self {
            retry: 3,
            reset_settle: Duration::from_millis(200),
            reset_collect: Duration::from_millis(500),
            discover_timeout: Duration::from_millis(200),
            unicast_timeout: Duration::from_millis(200),
            read_link_status_collect: Duration::from_millis(200),
        }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitEntry {
    pub unit_id: u8,
    pub addr: Ipv6Addr,
}

#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum DiscoveryError {
    #[error("power cycle required: {reason}")]
    RequirePowerCycle { reason: String },
    #[error("invalid response: {reason}")]
    InvalidResponse { reason: String },
    #[error("I/O error: {reason}")]
    Io { reason: String },
    #[error("retry: {reason}")]
    Retry { reason: String },
}

#[derive(Debug, PartialEq, Eq)]
enum CrossCheckResult {
    Consistent,
    ExtraneousResponses,
    Insufficient,
    Mismatch,
}

impl<'a, T: Transport> Enumerator<'a, T> {
    pub(crate) fn new(transport: &'a T, config: EnumeratorConfig) -> Self {
        Self {
            transport,
            config,
            msg_id: 0,
            discover_msg_ids: Vec::new(),
            extra_discover_responses: 0,
        }
    }

    pub(crate) async fn enumerate(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        let mut last_reason = String::new();
        for _ in 0..self.config.retry {
            match self.enumerate_once().await {
                Ok(tbl) => return Ok(tbl),
                Err(DiscoveryError::Retry { reason }) => {
                    tracing::warn!("device discovery failed; retrying: {reason}");
                    last_reason = reason;
                }
                Err(e) => return Err(e),
            }
        }
        Err(DiscoveryError::RequirePowerCycle {
            reason: format!("discovery retry limit reached ({last_reason})"),
        })
    }

    async fn enumerate_once(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        self.discover_msg_ids.clear();
        self.extra_discover_responses = 0;

        self.reset_id().await?;
        self.transport
            .sleep_until(self.transport.now() + self.config.reset_settle)
            .await;

        let assigned = self.assign_ids().await?;
        let observed = self.read_link_status().await?;

        if self.extra_discover_responses > 0 {
            return Err(DiscoveryError::Retry {
                reason: format!(
                    "{} extra discovery responses: a device answered out of turn so the device order may not follow the cabling",
                    self.extra_discover_responses
                ),
            });
        }

        match Self::cross_check(&assigned, &observed) {
            CrossCheckResult::Consistent => Ok(assigned),
            CrossCheckResult::ExtraneousResponses => Err(DiscoveryError::Retry {
                reason: "unexpected devices answered the discovery cross-check".to_string(),
            }),
            CrossCheckResult::Insufficient => Err(DiscoveryError::RequirePowerCycle {
                reason: "fewer devices answered than were discovered".to_string(),
            }),
            CrossCheckResult::Mismatch => Err(DiscoveryError::RequirePowerCycle {
                reason: "the devices disagree with the discovered order and addresses".to_string(),
            }),
        }
    }

    async fn reset_id(&mut self) -> Result<(), DiscoveryError> {
        self.send(self.transport.all_devices_dst(), ResetId).await?;
        let _ = self
            .collect_multicast_responses::<ResetIdResponse>(self.config.reset_collect)
            .await?;
        self.msg_id = self.msg_id.wrapping_add(1);
        Ok(())
    }

    async fn assign_ids(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        let mut assigned = Vec::<UnitEntry>::new();
        loop {
            let Some(unassigned) = self.discover().await? else {
                if assigned.is_empty() {
                    return Err(DiscoveryError::RequirePowerCycle {
                        reason: "no device responded to discovery. If a device is connected, check the host firewall".to_string(),
                    });
                }
                return Err(DiscoveryError::Retry {
                    reason: "device discovery stopped early (is the chain broken?)".to_string(),
                });
            };
            let unit_id = assigned.len() as u8;
            let addr = self.assign_id(unassigned, unit_id).await?;
            let output = self.unblock_downstream(addr, unit_id).await?;
            assigned.push(UnitEntry { unit_id, addr });
            if !output.downstream_link() {
                return Ok(assigned);
            }
        }
    }

    async fn discover(&mut self) -> Result<Option<Ipv6Addr>, DiscoveryError> {
        self.send(self.transport.all_devices_dst(), Discover)
            .await?;
        let current_msg_id = self.msg_id;
        self.discover_msg_ids.push(current_msg_id);
        self.msg_id = self.msg_id.wrapping_add(1);
        match self
            .wait_for_response::<DiscoverResponse>(current_msg_id, self.config.discover_timeout)
            .await?
        {
            Some((src, result)) => match result {
                Ok(_) => Ok(Some(src)),
                Err(e) => Err(DiscoveryError::InvalidResponse {
                    reason: format!("{e}"),
                }),
            },
            None => Ok(None),
        }
    }

    async fn assign_id(
        &mut self,
        unassigned: Ipv6Addr,
        unit_id: u8,
    ) -> Result<Ipv6Addr, DiscoveryError> {
        loop {
            let current = self.msg_id;
            self.send(self.transport.unicast_dst(unassigned), AssignId { unit_id })
                .await?;
            self.msg_id = self.msg_id.wrapping_add(1);
            if let Some((src, _)) = self
                .wait_for_response::<AssignIdResponse>(current, self.config.unicast_timeout)
                .await?
            {
                return Ok(src);
            }
            if let Some(found) = self
                .read_link_status()
                .await?
                .into_iter()
                .find(|entry| entry.unit_id == unit_id)
            {
                return Ok(found.addr);
            }
            tracing::warn!(
                device = unit_id,
                addr = %format!("{unassigned}%{}", self.transport.all_devices_dst().scope_id()),
                "no reply; retrying"
            );
        }
    }

    async fn unblock_downstream(
        &mut self,
        addr: Ipv6Addr,
        unit_id: u8,
    ) -> Result<UnblockDownstreamResponse, DiscoveryError> {
        let (_, response) = loop {
            let current = self.msg_id;
            self.send(self.transport.unicast_dst(addr), UnblockDownstream)
                .await?;
            self.msg_id = self.msg_id.wrapping_add(1);
            if let Some(frame) = self
                .wait_for_response(current, self.config.unicast_timeout)
                .await?
            {
                break frame;
            }
            tracing::debug!(tag = ?UnblockDownstream::tag(), "no reply");
            tracing::warn!(
                device = unit_id,
                addr = %format!("{addr}%{}", self.transport.all_devices_dst().scope_id()),
                "no reply; retrying"
            );
        };
        response.map_err(|e| DiscoveryError::InvalidResponse {
            reason: format!("{e}"),
        })
    }

    async fn read_link_status(&mut self) -> Result<Vec<UnitEntry>, DiscoveryError> {
        self.send(self.transport.all_devices_dst(), ReadLinkStatus)
            .await?;
        let responses = self
            .collect_multicast_responses::<ReadLinkStatusResponse>(
                self.config.read_link_status_collect,
            )
            .await?;
        self.msg_id = self.msg_id.wrapping_add(1);

        responses
            .into_iter()
            .map(|(addr, response)| {
                let out = response.map_err(|e| DiscoveryError::InvalidResponse {
                    reason: format!("{e}"),
                })?;
                Ok(UnitEntry {
                    unit_id: out.unit_id(),
                    addr,
                })
            })
            .collect()
    }

    fn cross_check(assigned: &[UnitEntry], observed: &[UnitEntry]) -> CrossCheckResult {
        let subset = |a: &[UnitEntry], b: &[UnitEntry]| a.iter().all(|entry| b.contains(entry));
        let a_in_o = subset(assigned, observed);
        let o_in_a = subset(observed, assigned);
        if a_in_o && o_in_a && observed.len() == assigned.len() {
            return CrossCheckResult::Consistent;
        }
        if a_in_o {
            return CrossCheckResult::ExtraneousResponses;
        }
        if o_in_a {
            return CrossCheckResult::Insufficient;
        }
        CrossCheckResult::Mismatch
    }

    async fn send<U: GatewayInstruction>(
        &mut self,
        dst: std::net::SocketAddrV6,
        payload: U,
    ) -> Result<(), DiscoveryError> {
        let frame = build_frame(self.msg_id, U::tag(), |buf| {
            buf.extend_from_slice(payload.as_bytes());
        });
        self.transport.send(dst, &frame).await.map_err(io_err)
    }

    async fn wait_for_response<U: FromBytes>(
        &mut self,
        expected_msg_id: u16,
        timeout: Duration,
    ) -> Result<Option<(Ipv6Addr, Result<U, ResponseError>)>, DiscoveryError> {
        let deadline = self.transport.now() + timeout;
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            let Some((len, src)) = self
                .transport
                .recv_until(&mut buf, deadline)
                .await
                .map_err(io_err)?
            else {
                return Ok(None);
            };
            let Some((header, value)) = parse_frame(&buf[..len]) else {
                continue;
            };
            if header.msg_id() == expected_msg_id {
                return Ok(Some((src, value)));
            }
            if self.discover_msg_ids.contains(&header.msg_id()) {
                self.extra_discover_responses += 1;
            }
        }
    }

    async fn collect_multicast_responses<U: FromBytes>(
        &mut self,
        window: Duration,
    ) -> Result<Vec<(Ipv6Addr, Result<U, ResponseError>)>, DiscoveryError> {
        let expected = self.msg_id;
        let deadline = self.transport.now() + window;
        let mut out = Vec::new();
        let mut buf = [0; RECV_BUFFER_BYTES];
        loop {
            let Some((len, src)) = self
                .transport
                .recv_until(&mut buf, deadline)
                .await
                .map_err(io_err)?
            else {
                return Ok(out);
            };
            let Some((header, value)) = parse_frame(&buf[..len]) else {
                continue;
            };
            if header.msg_id() == expected {
                out.push((src, value));
            } else if self.discover_msg_ids.contains(&header.msg_id()) {
                self.extra_discover_responses += 1;
            }
        }
    }
}

fn io_err(e: NetworkError) -> DiscoveryError {
    DiscoveryError::Io {
        reason: e.to_string(),
    }
}
