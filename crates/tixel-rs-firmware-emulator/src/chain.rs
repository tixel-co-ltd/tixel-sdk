use std::time::Duration;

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

    fn reachable(&self) -> usize {
        self.units
            .iter()
            .position(Unit::is_blocking_downstream)
            .map_or(self.units.len(), |blocking| blocking + 1)
    }

    pub fn handle(&mut self, dst: Destination, datagram: &[u8]) -> Vec<(usize, Vec<u8>)> {
        let reachable = self.reachable();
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
                self.units[unit]
                    .handle(datagram, delivery)
                    .map(|reply| (unit, reply))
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
