use alloc::collections::VecDeque;
use alloc::vec::Vec;
use core::time::Duration;

use tixel_rs_core::protocol::{ARRAY_PIPELINE_WINDOW, ErrorKind, TixelHeader};

use crate::error::Error;
use crate::instruction::RxFrame;
use crate::transport::Transport;

use super::{Controller, Response};

pub(crate) const ROUND_TTL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitStats {
    pub sent: u64,
    pub acked: u64,
    pub device_errors: u64,
    pub timeouts: u64,
}

#[derive(Debug, Default)]
pub struct InflightFrames {
    frames: VecDeque<u16>,
}

impl InflightFrames {
    pub fn push(&mut self, msg_id: u16) {
        self.frames.push_back(msg_id);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub async fn collect_oldest<T: Transport>(
        &mut self,
        controller: &Controller<T>,
    ) -> Result<Option<Response>, Error> {
        match self.frames.pop_front() {
            Some(msg_id) => controller.collect(msg_id).await.map(Some),
            None => Ok(None),
        }
    }
}

struct Round<I> {
    msg_id: u16,
    outstanding: Vec<usize>,
    replies: Vec<(usize, RxFrame)>,
    windowed: bool,
    keep: bool,
    expires_at: Option<I>,
    wait: Duration,
}

pub(crate) enum Collected {
    Pending,
    Done(Vec<(usize, RxFrame)>),
    Lost,
}

pub(crate) struct Rounds<T: Transport> {
    rounds: Vec<Round<T::Instant>>,
    stats: Vec<UnitStats>,
}

impl<T: Transport> Rounds<T> {
    pub(crate) fn new(num_units: usize) -> Self {
        Self {
            rounds: Vec::new(),
            stats: alloc::vec![UnitStats::default(); num_units],
        }
    }

    pub(crate) fn stats(&self) -> Vec<UnitStats> {
        self.stats.clone()
    }

    fn in_window(&self) -> usize {
        self.rounds
            .iter()
            .filter(|r| r.windowed && !r.outstanding.is_empty())
            .count()
    }

    pub(crate) fn has_room(&self, exclusive: bool) -> bool {
        let in_window = self.in_window();
        if exclusive {
            in_window == 0
        } else {
            in_window < ARRAY_PIPELINE_WINDOW
        }
    }

    pub(crate) fn open(
        &mut self,
        msg_id: u16,
        units: Vec<usize>,
        windowed: bool,
        keep: bool,
        expires_at: Option<T::Instant>,
        wait: Duration,
    ) {
        if windowed {
            for &unit in &units {
                if let Some(stats) = self.stats.get_mut(unit) {
                    stats.sent += 1;
                }
            }
        }
        self.rounds.push(Round {
            msg_id,
            outstanding: units,
            replies: Vec::new(),
            windowed,
            keep,
            expires_at,
            wait,
        });
    }

    pub(crate) fn wait(&self, msg_id: u16) -> Option<Duration> {
        self.rounds
            .iter()
            .find(|r| r.msg_id == msg_id)
            .map(|r| r.wait)
    }

    pub(crate) fn hold(&mut self, msg_id: u16) {
        if let Some(round) = self
            .rounds
            .iter_mut()
            .find(|r| r.msg_id == msg_id && r.keep)
        {
            round.expires_at = None;
        }
    }

    pub(crate) fn abandon(&mut self, msg_id: u16) {
        self.rounds.retain(|r| r.msg_id != msg_id);
    }

    pub(crate) fn record(
        &mut self,
        unit: usize,
        header: &TixelHeader,
        frame: impl FnOnce() -> RxFrame,
    ) {
        if let Some(stats) = self.stats.get_mut(unit) {
            if header.error() == ErrorKind::NoError {
                stats.acked += 1;
            } else {
                stats.device_errors += 1;
            }
        }
        let msg_id = header.msg_id();
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.outstanding.contains(&unit))
        else {
            return;
        };
        let round = &mut self.rounds[index];
        round.outstanding.retain(|&u| u != unit);
        if round.keep {
            round.replies.push((unit, frame()));
        } else if round.outstanding.is_empty() {
            self.rounds.swap_remove(index);
        }
    }

    pub(crate) fn take(&mut self, msg_id: u16) -> Collected {
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.keep)
        else {
            return Collected::Lost;
        };
        if !self.rounds[index].outstanding.is_empty() {
            return Collected::Pending;
        }
        let mut replies = self.rounds.swap_remove(index).replies;
        replies.sort_by_key(|&(unit, _)| unit);
        Collected::Done(replies)
    }

    pub(crate) fn release(&mut self, msg_id: u16, expires_at: T::Instant) {
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.msg_id == msg_id && r.keep)
        else {
            return;
        };
        let round = &mut self.rounds[index];
        round.keep = false;
        round.replies.clear();
        round.expires_at.get_or_insert(expires_at);
        if round.outstanding.is_empty() {
            self.rounds.swap_remove(index);
        }
    }

    pub(crate) fn expire(&mut self, now: T::Instant) {
        let stats = &mut self.stats;
        self.rounds.retain(|round| {
            let expired = round
                .expires_at
                .is_some_and(|at| T::signed_nanos_between(at, now) >= 0);
            if expired && round.windowed {
                for &unit in &round.outstanding {
                    if let Some(stats) = stats.get_mut(unit) {
                        stats.timeouts += 1;
                    }
                }
            }
            !expired
        });
    }

    pub(crate) fn next_expiry(&self) -> Option<T::Instant> {
        self.rounds
            .iter()
            .filter_map(|r| r.expires_at)
            .reduce(|a, b| earlier::<T>(a, b))
    }
}

pub(crate) fn earlier<T: Transport>(a: T::Instant, b: T::Instant) -> T::Instant {
    if T::signed_nanos_between(a, b) >= 0 {
        a
    } else {
        b
    }
}
