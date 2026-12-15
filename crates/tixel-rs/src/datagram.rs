use alloc::vec::Vec;

use bytes::{Bytes, BytesMut};
use tixel_rs_core::geometry::{Device, Geometry};
use tixel_rs_core::protocol::Tag;

use crate::commands::operation::Timing;
use crate::commands::{CheckAll, Decode, Request, ToAll, ToOne};
use crate::commands::{Command, Distribution, Operation};
use crate::error::{Error, PayloadError, SilencerAxis};
use crate::instruction::{Instruction, PATTERN_DIVIDER_HOLD};
use tixel_protocol::MOD_DIVIDER_HOLD;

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
        self.expand_with(geometry, |expansion| expansion.push(cmd).map(|_| ()))
    }

    pub(crate) fn encode_request<R: Request>(
        geometry: &Geometry,
        request: R,
    ) -> Result<(Self, impl Decode<Reply = R::Reply>), Error> {
        let mut frames = Self::default();
        let decoder = frames.expand_with(geometry, |expansion| request.expand(expansion))?;
        Ok((frames, decoder))
    }

    fn expand_with<D>(
        &mut self,
        geometry: &Geometry,
        expand: impl FnOnce(&mut Expansion<'_>) -> Result<D, Error>,
    ) -> Result<D, Error> {
        self.frames.clear();
        self.timings.clear();
        let encoded = expand(&mut Expansion {
            geometry,
            frames: self,
            device: None,
            next_frame: 0,
            fence: false,
        })
        .and_then(|decoder| {
            check_silencer(&self.timings, geometry.num_devices()).map(|()| decoder)
        });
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
                        kind: FrameKind::Normal,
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
                self.frames.push(FrameEntry {
                    dist,
                    datagrams,
                    kind: FrameKind::Normal,
                });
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
            kind: entry.kind,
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

#[doc(hidden)]
impl<'a> Request for &'a Frames {
    type Output = ();
    type Reply = ();

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<'a>, Error> {
        self.iter().for_each(|frame| expansion.push_frame(frame));
        Ok(CheckAll)
    }

    fn gather(_: Vec<()>) {}
}

#[doc(hidden)]
impl ToAll for &Frames {}

#[doc(hidden)]
impl ToOne for &Frames {}

#[doc(hidden)]
impl<'a> Request for Frame<'a> {
    type Output = ();
    type Reply = ();

    fn expand(
        self,
        expansion: &mut Expansion<'_>,
    ) -> Result<impl Decode<Reply = Self::Reply> + use<'a>, Error> {
        expansion.push_frame(self);
        Ok(CheckAll)
    }

    fn gather(_: Vec<()>) {}
}

#[doc(hidden)]
impl ToAll for Frame<'_> {}

#[derive(Clone, Debug)]
struct FrameEntry {
    dist: Distribution,
    datagrams: Vec<Datagram>,
    kind: FrameKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameKind {
    Normal,
    Fenced,
    Synchronize,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    dist: Distribution,
    datagrams: &'a [Datagram],
    kind: FrameKind,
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

    pub(crate) fn kind(&self) -> FrameKind {
        self.kind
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

pub struct Expansion<'g> {
    geometry: &'g Geometry,
    frames: &'g mut Frames,
    device: Option<usize>,
    next_frame: usize,
    fence: bool,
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
                fence: false,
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

    #[doc(hidden)]
    pub fn push_instruction<I: Instruction>(
        &mut self,
        instruction: &I,
        dist: Distribution,
    ) -> Result<(), Error> {
        if self.geometry.is_empty() {
            return Err(PayloadError::EmptyGeometry.into());
        }
        let mut payload = BytesMut::new();
        instruction.serialize(&mut payload);
        let datagram = Datagram {
            tag: I::tag(),
            payload: payload.freeze(),
        };
        let datagrams = match dist {
            Distribution::Broadcast => alloc::vec![datagram],
            Distribution::PerDevice => alloc::vec![datagram; self.geometry.num_devices()],
        };
        self.push_entry(FrameEntry {
            dist,
            datagrams,
            kind: FrameKind::Normal,
        });
        Ok(())
    }

    pub(crate) fn fence(&mut self) {
        self.fence = true;
    }

    pub(crate) fn push_frame(&mut self, frame: Frame<'_>) {
        self.push_entry(FrameEntry {
            dist: frame.dist,
            datagrams: frame.datagrams.to_vec(),
            kind: frame.kind,
        });
    }

    pub(crate) fn push_synchronize(&mut self) {
        self.push_entry(FrameEntry {
            dist: Distribution::Broadcast,
            datagrams: alloc::vec![Datagram {
                tag: Tag::ArrayRealign,
                payload: Bytes::new(),
            }],
            kind: FrameKind::Synchronize,
        });
    }

    fn push_entry(&mut self, mut entry: FrameEntry) {
        if core::mem::take(&mut self.fence) {
            entry.kind = FrameKind::Fenced;
        }
        self.frames.frames.push(entry);
        self.next_frame += 1;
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

#[cfg(test)]
mod tests {
    use core::num::NonZeroU16;
    use core::time::Duration;

    use crate::Tixel;
    use crate::commands::{FixedCompletionTime, FixedUpdateRate, Modulation, Pattern, SetSilencer};
    use crate::test_support::{foci_stm, freq_1k, geometry, line, tags};

    use super::*;

    fn completion(phase: Duration, intensity: Duration) -> SetSilencer {
        SetSilencer::new(FixedCompletionTime {
            phase,
            intensity,
            strict_mode: true,
        })
    }

    #[test]
    fn composite_sequence_preserves_order() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let data = vec![0x80u8; 100];
        let frames = Frames::encode(
            &geometry,
            (
                SetSilencer::default(),
                Pattern::new(&phases, &intensities),
                Modulation::new(freq_1k(), &data),
            ),
        )
        .unwrap();
        assert_eq!(
            tags(&frames),
            vec![
                Tag::ArrayConfigSilencer,
                Tag::ArrayWritePatternFused,
                Tag::ArrayWriteModulationBuf,
                Tag::ArrayConfigModulation,
                Tag::ArrayChangeModulationBank,
            ]
        );
    }

    #[test]
    fn empty_geometry_is_rejected() {
        assert!(matches!(
            Frames::encode(&Geometry::new(Vec::<Tixel>::new()), SetSilencer::default()),
            Err(Error::InvalidPayload(PayloadError::EmptyGeometry))
        ));
    }

    #[test]
    fn strict_silencer_is_checked_against_the_pattern_of_the_same_device() {
        let points = line(20);
        let fast = foci_stm(&points, 20);
        let silencer = completion(Duration::from_micros(750), Duration::from_micros(750));
        assert!(
            Frames::encode(
                &geometry(2),
                (
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 0).then_some(silencer)
                    }),
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 1).then(|| fast.clone())
                    }),
                ),
            )
            .is_ok()
        );
        assert!(matches!(
            Frames::encode(
                &geometry(2),
                (
                    silencer,
                    crate::commands::each(|dev: &crate::Device| {
                        (dev.idx() == 1).then(|| fast.clone())
                    }),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                divider: 20,
                ..
            }))
        ));
    }

    #[test]
    fn a_slower_pattern_on_another_device_does_not_hide_a_violation() {
        let points = line(20);
        let silencer = completion(Duration::from_micros(750), Duration::from_micros(750));
        assert!(matches!(
            Frames::encode(
                &geometry(2),
                (
                    silencer,
                    crate::commands::each(|dev: &crate::Device| {
                        Some(foci_stm(&points, if dev.idx() == 0 { 20 } else { 100 }))
                    }),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                divider: 20,
                ..
            }))
        ));
    }

    #[test]
    fn strict_silencer_rejects_a_pattern_that_steps_faster_than_the_phase_completion() {
        let points = line(20);
        assert!(matches!(
            Frames::encode(
                &geometry(1),
                (
                    completion(Duration::from_micros(750), Duration::from_micros(750)),
                    foci_stm(&points, 20),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                axis: SilencerAxis::Intensity,
                completion_steps: 30,
                divider: 20,
            }))
        ));
    }

    #[test]
    fn strict_silencer_reports_the_phase_axis_when_only_the_phase_completion_is_too_long() {
        let points = line(20);
        assert!(matches!(
            Frames::encode(
                &geometry(1),
                (
                    completion(Duration::from_millis(1), Duration::from_micros(500)),
                    foci_stm(&points, 25),
                ),
            ),
            Err(Error::InvalidPayload(PayloadError::SilencerConstraint {
                axis: SilencerAxis::Phase,
                completion_steps: 40,
                divider: 25,
            }))
        ));
    }

    #[test]
    fn strict_silencer_rejects_a_modulation_that_steps_faster_than_the_intensity_completion() {
        let data = vec![0x80u8; 4];
        let encoded = |intensity| {
            Frames::encode(
                &geometry(1),
                (
                    completion(Duration::from_micros(250), intensity),
                    Modulation::new(freq_1k(), &data),
                ),
            )
        };
        assert!(encoded(Duration::from_millis(1)).is_ok());
        assert!(matches!(
            encoded(Duration::from_millis(2)),
            Err(Error::InvalidPayload(
                PayloadError::SilencerModulationConstraint {
                    completion_steps: 80,
                    divider: 40,
                }
            ))
        ));
    }

    #[test]
    fn a_held_pattern_leaves_the_silencer_unconstrained() {
        let geometry = geometry(1);
        let phases = geometry.phase_buffer();
        let intensities = geometry.intensity_buffer();
        let b = Frames::encode(
            &geometry,
            (
                completion(Duration::from_millis(1), Duration::from_millis(1)),
                Pattern::new(&phases, &intensities),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn a_datagram_without_a_pattern_or_modulation_leaves_the_silencer_unconstrained() {
        let b = Frames::encode(
            &geometry(1),
            completion(Duration::from_millis(1), Duration::from_millis(1)),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn an_update_rate_silencer_is_never_constrained() {
        let points = line(20);
        let b = Frames::encode(
            &geometry(1),
            (
                SetSilencer::new(FixedUpdateRate {
                    phase: NonZeroU16::new(256).unwrap(),
                    intensity: NonZeroU16::new(256).unwrap(),
                }),
                foci_stm(&points, 20),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn opting_out_of_strict_mode_accepts_a_faster_pattern() {
        let points = line(20);
        let b = Frames::encode(
            &geometry(1),
            (
                SetSilencer::new(FixedCompletionTime {
                    phase: Duration::from_micros(750),
                    intensity: Duration::from_micros(750),
                    strict_mode: false,
                }),
                foci_stm(&points, 20),
            ),
        );
        assert!(b.is_ok());
    }

    #[test]
    fn each_sends_a_nop_to_the_devices_it_does_not_assign() {
        let geometry = geometry(3);
        let data = vec![0x80u8; 4];
        let frames = Frames::encode(
            &geometry,
            crate::commands::each(|dev: &crate::Device| {
                (dev.idx() == 1).then(|| Modulation::new(freq_1k(), &data))
            }),
        )
        .unwrap();
        for frame in &frames {
            assert_eq!(frame.distribution(), Distribution::PerDevice);
            assert_eq!(frame.datagrams()[0].tag, Tag::Echo);
            assert!(frame.datagrams()[0].payload().is_empty());
            assert_ne!(frame.datagrams()[1].tag, Tag::Echo);
            assert_eq!(frame.datagrams()[2].tag, Tag::Echo);
        }
        assert_eq!(frames.len(), 3);
    }
}
