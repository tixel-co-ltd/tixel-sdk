use std::time::Duration;

use tixel_protocol::TixelHeader;
use zerocopy::{FromBytes, IntoBytes};

use crate::unit::{Delivery, Unit};

pub const WAVE_PERIOD: Duration = Duration::from_micros(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    All,
    Unit(usize),
}

pub struct Chain {
    units: Vec<Unit>,
    elapsed_waves: u64,
}

impl Chain {
    #[must_use]
    pub fn new(units: usize) -> Self {
        Self {
            units: (0..units)
                .map(|i| Unit::new(i as u32, i + 1 < units))
                .collect(),
            elapsed_waves: 0,
        }
    }

    #[must_use]
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    #[must_use]
    pub const fn elapsed_waves(&self) -> u64 {
        self.elapsed_waves
    }

    pub fn handle(&mut self, dst: Destination, datagram: &[u8]) -> Vec<(usize, Vec<u8>)> {
        let reachable = self
            .units
            .iter()
            .position(Unit::is_blocking_downstream)
            .map_or(self.units.len(), |blocking| blocking + 1);
        let (targets, broadcast) = match dst {
            Destination::All => (0..reachable, true),
            Destination::Unit(unit) if unit < reachable => (unit..unit + 1, false),
            Destination::Unit(_) => (0..0, false),
        };
        let delivery = Delivery {
            broadcast,
            elapsed_waves: self.elapsed_waves,
        };
        targets
            .filter_map(|unit| {
                let (mut header, payload) = TixelHeader::read_from_prefix(datagram).ok()?;
                let (error, body) = self.units[unit].respond(header.tag, payload, delivery)?;
                header.set_error(error);
                Some((unit, [header.as_bytes(), &body].concat()))
            })
            .collect()
    }

    pub fn tick(&mut self) {
        for unit in &mut self.units {
            unit.tick();
        }
        self.elapsed_waves += 1;
    }
}
