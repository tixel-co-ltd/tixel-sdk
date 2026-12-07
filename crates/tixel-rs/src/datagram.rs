use alloc::vec::Vec;

use bytes::{Bytes, BytesMut};
use tixel_rs_core::geometry::{Device, Geometry};
use tixel_rs_core::protocol::Tag;

use crate::commands::operation::Timing;
use crate::commands::{Command, Distribution, Operation};
use crate::error::{Error, PayloadError, SilencerAxis};
use crate::instruction::PATTERN_DIVIDER_HOLD;
use tixel_protocol::MOD_DIVIDER_HOLD;

pub struct Each<F>(F);

#[must_use]
pub fn each<C, F>(assign: F) -> Each<F>
where
    C: Command,
    F: FnMut(&Device) -> Option<C>,
{
    Each(assign)
}

impl<C, F> Command for Each<F>
where
    C: Command,
    F: FnMut(&Device) -> Option<C>,
{
    fn expand(self, expansion: &mut Expansion<'_>) -> Result<(), Error> {
        expansion.push_each(self.0)
    }
}

pub struct Expansion<'g> {
    geometry: &'g Geometry,
    frames: &'g mut Frames,
    device: Option<usize>,
    next_frame: usize,
}

impl<'g> Expansion<'g> {
    #[must_use]
    pub fn geometry(&self) -> &'g Geometry {
        self.geometry
    }

    pub fn push<C: Command>(&mut self, cmd: C) -> Result<&mut Self, Error> {
        cmd.expand(self)?;
        Ok(self)
    }

    #[doc(hidden)]
    pub fn push_op<O: Operation>(&mut self, op: &O) -> Result<(), Error> {
        let index = self.next_frame;
        self.next_frame += 1;
        self.frames.encode_at(index, op, self.geometry, self.device)
    }

    #[doc(hidden)]
    pub fn push_each<C, F>(&mut self, mut assign: F) -> Result<(), Error>
    where
        C: Command,
        F: FnMut(&Device) -> Option<C>,
    {
        let start = self.next_frame;
        let mut end = start;
        for device in self.geometry {
            if self.device.is_some_and(|only| only != device.idx()) {
                continue;
            }
            let Some(cmd) = assign(device) else {
                continue;
            };
            let mut per_device = Expansion {
                geometry: self.geometry,
                frames: self.frames,
                device: Some(device.idx()),
                next_frame: start,
            };
            let pushed = per_device.push(cmd).map(|_| ());
            end = end.max(per_device.next_frame);
            if pushed.is_err() {
                self.next_frame = end;
                return pushed;
            }
        }
        self.next_frame = end;
        Ok(())
    }
}

fn check_silencer(timings: &[(Option<usize>, Timing)], num_devices: usize) -> Result<(), Error> {
    (0..num_devices).try_for_each(|device| {
        check_device_silencer(
            timings
                .iter()
                .filter(|(only, _)| only.is_none_or(|only| only == device))
                .map(|(_, timing)| timing),
        )
    })
}

fn check_device_silencer<'a>(timings: impl Iterator<Item = &'a Timing>) -> Result<(), Error> {
    let mut completion = None;
    let mut pattern = PATTERN_DIVIDER_HOLD;
    let mut modulation = MOD_DIVIDER_HOLD;
    for timing in timings {
        match timing {
            Timing::PatternDivider(divider) => pattern = *divider,
            Timing::ModulationDivider(divider) => modulation = *divider,
            Timing::SilencerCompletion {
                phase_steps,
                intensity_steps,
            } => completion = Some((*phase_steps, *intensity_steps)),
        }
    }
    let Some((phase_steps, intensity_steps)) = completion else {
        return Ok(());
    };
    if modulation != MOD_DIVIDER_HOLD && modulation < intensity_steps {
        return Err(PayloadError::SilencerModulationConstraint {
            completion_steps: intensity_steps,
            divider: modulation,
        }
        .into());
    }
    for (axis, steps) in [
        (SilencerAxis::Intensity, intensity_steps),
        (SilencerAxis::Phase, phase_steps),
    ] {
        if pattern != PATTERN_DIVIDER_HOLD && pattern < steps {
            return Err(PayloadError::SilencerConstraint {
                axis,
                completion_steps: steps,
                divider: pattern,
            }
            .into());
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datagram {
    pub tag: Tag,
    pub payload: Bytes,
}

impl Datagram {
    const NOP: Self = Self {
        tag: Tag::Echo,
        payload: Bytes::new(),
    };

    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    dist: Distribution,
    datagrams: &'a [Datagram],
}

impl<'a> Frame<'a> {
    #[must_use]
    pub fn distribution(&self) -> Distribution {
        self.dist
    }

    #[must_use]
    pub fn datagrams(&self) -> &'a [Datagram] {
        self.datagrams
    }

    #[must_use]
    pub fn datagram_for(&self, device: usize) -> &'a Datagram {
        match self.dist {
            Distribution::Broadcast => &self.datagrams[0],
            Distribution::PerDevice => &self.datagrams[device],
        }
    }
}

#[derive(Clone, Debug)]
struct FrameEntry {
    dist: Distribution,
    datagrams: Vec<Datagram>,
}

#[derive(Clone, Debug, Default)]
pub struct Frames {
    frames: Vec<FrameEntry>,
    timings: Vec<(Option<usize>, Timing)>,
}

impl Frames {
    pub fn encode(geometry: &Geometry, cmd: impl Command) -> Result<Self, Error> {
        let mut frames = Self::default();
        frames.encode_into(geometry, cmd)?;
        Ok(frames)
    }

    pub fn encode_into(&mut self, geometry: &Geometry, cmd: impl Command) -> Result<(), Error> {
        self.frames.clear();
        self.timings.clear();
        let encoded = Expansion {
            geometry,
            frames: self,
            device: None,
            next_frame: 0,
        }
        .push(cmd)
        .map(|_| ())
        .and_then(|()| check_silencer(&self.timings, geometry.num_devices()));
        if encoded.is_err() {
            self.frames.clear();
        }
        self.timings.clear();
        encoded
    }

    fn encode_at(
        &mut self,
        index: usize,
        op: &impl Operation,
        geometry: &Geometry,
        device: Option<usize>,
    ) -> Result<(), Error> {
        if geometry.is_empty() {
            return Err(PayloadError::EmptyGeometry.into());
        }
        let encode = |device: &Device| -> Result<Datagram, Error> {
            let mut buf = BytesMut::new();
            op.encode(device, &mut buf)?;
            Ok(Datagram {
                tag: op.tag(),
                payload: buf.freeze(),
            })
        };
        match device {
            Some(device) => {
                if index == self.frames.len() {
                    self.frames.push(FrameEntry {
                        dist: Distribution::PerDevice,
                        datagrams: alloc::vec![Datagram::NOP; geometry.num_devices()],
                    });
                }
                self.frames[index].datagrams[device] = encode(&geometry[device])?;
            }
            None => {
                let dist = op.distribution();
                let datagrams = match dist {
                    Distribution::Broadcast => alloc::vec![encode(&geometry[0])?],
                    Distribution::PerDevice => geometry
                        .iter()
                        .map(encode)
                        .collect::<Result<Vec<_>, Error>>()?,
                };
                self.frames.push(FrameEntry { dist, datagrams });
            }
        }
        self.timings
            .extend(op.timing().map(|timing| (device, timing)));
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    #[must_use]
    pub fn frame(&self, index: usize) -> Option<Frame<'_>> {
        self.frames.get(index).map(|entry| Frame {
            dist: entry.dist,
            datagrams: &entry.datagrams,
        })
    }

    #[must_use]
    pub fn iter(&self) -> FrameIter<'_> {
        FrameIter {
            frames: self,
            index: 0,
        }
    }
}

pub struct FrameIter<'a> {
    frames: &'a Frames,
    index: usize,
}

impl<'a> Iterator for FrameIter<'a> {
    type Item = Frame<'a>;

    fn next(&mut self) -> Option<Frame<'a>> {
        let frame = self.frames.frame(self.index)?;
        self.index += 1;
        Some(frame)
    }
}

impl<'a> IntoIterator for &'a Frames {
    type Item = Frame<'a>;
    type IntoIter = FrameIter<'a>;

    fn into_iter(self) -> FrameIter<'a> {
        self.iter()
    }
}
