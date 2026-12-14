use alloc::vec::Vec;
use bytes::BytesMut;
use tixel_protocol::{
    ChangePatternBankRequest, ConfigPatternRequest, PATTERN_DATA_SIZE, PATTERN_DIVIDER_HOLD,
    PATTERN_FUSED_LANE_SIZE, PATTERN_MAX_SAMPLES, WritePatternComponentRequest,
    WritePatternFusedRequest, WritePatternPackedRequest, pack_emission,
};
use tixel_rs_core::geometry::{Device, Tixel};
use tixel_rs_core::protocol::Tag;
use tixel_rs_core::value::{
    LoopBehavior, PatternBank, PatternIntensity, Phase, SamplingConfig, TransitionMode,
};
use zerocopy::IntoBytes;

use super::{
    Distribution, Operation, Timing, checked_device_row, checked_intensity_row, sealed,
    write_wire_ordered,
};
use crate::error::{Error, PayloadError};

#[derive(Clone, Copy, Debug)]
pub struct WritePatternPhase<'a> {
    pub bank: PatternBank,
    pub index: u16,
    pub phases: &'a [Vec<Phase>],
}

impl sealed::Sealed for WritePatternPhase<'_> {}

impl Operation for WritePatternPhase<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePatternPhase
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        let phases = checked_device_row(self.phases, device)?;
        encode_component_header(self.bank, self.index, out)?;
        write_wire_ordered(phases, out, |p| p.0);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternIntensity<'a> {
    pub bank: PatternBank,
    pub index: u16,
    pub intensities: PatternIntensity<'a>,
}

impl sealed::Sealed for WritePatternIntensity<'_> {}

impl Operation for WritePatternIntensity<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePatternIntensity
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        let intensities = checked_intensity_row(self.intensities, device)?;
        encode_component_header(self.bank, self.index, out)?;
        write_wire_ordered(&intensities, out, |i| i.0);
        Ok(())
    }
}

fn encode_component_header(bank: PatternBank, index: u16, out: &mut BytesMut) -> Result<(), Error> {
    check_index(index)?;
    out.extend_from_slice(
        WritePatternComponentRequest {
            bank,
            reserved: 0,
            index: index.into(),
        }
        .as_bytes(),
    );
    Ok(())
}

fn check_index(index: u16) -> Result<(), Error> {
    if index >= PATTERN_MAX_SAMPLES {
        return Err(PayloadError::PatternIndexOutOfRange { index }.into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct WritePatternPacked<'a> {
    pub bank: PatternBank,
    pub index: u16,
    pub phases: &'a [Vec<Phase>],
    pub intensities: PatternIntensity<'a>,
}

impl sealed::Sealed for WritePatternPacked<'_> {}

impl Operation for WritePatternPacked<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePatternPacked
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        check_index(self.index)?;
        let phases = checked_device_row(self.phases, device)?;
        let intensities = checked_intensity_row(self.intensities, device)?;
        out.extend_from_slice(
            WritePatternPackedRequest {
                bank: self.bank,
                reserved: 0,
                index: self.index.into(),
            }
            .as_bytes(),
        );
        let start = out.len();
        out.resize(start + Tixel::NUM_TRANSDUCERS, 0);
        let buf = &mut out[start..];
        for (idx, (&phase, intensity)) in phases.iter().zip(intensities).enumerate() {
            buf[Tixel::wire_index(idx)] = pack_emission(phase, intensity);
        }
        Ok(())
    }
}

const _: () = assert!(Tixel::TRANSDUCERS_PER_LANE == PATTERN_DATA_SIZE);

const _: () = assert!(Tixel::LANES * PATTERN_FUSED_LANE_SIZE == 2 * Tixel::NUM_TRANSDUCERS);

#[derive(Clone, Copy, Debug)]
pub struct WritePatternFused<'a> {
    pub bank: PatternBank,
    pub transition_mode: TransitionMode,
    pub phases: &'a [Vec<Phase>],
    pub intensities: PatternIntensity<'a>,
}

impl sealed::Sealed for WritePatternFused<'_> {}

impl Operation for WritePatternFused<'_> {
    fn tag(&self) -> Tag {
        Tag::ArrayWritePatternFused
    }

    fn distribution(&self) -> Distribution {
        Distribution::PerDevice
    }

    fn encode(&self, device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        let phases = checked_device_row(self.phases, device)?;
        let intensities = checked_intensity_row(self.intensities, device)?;
        out.extend_from_slice(
            WritePatternFusedRequest {
                bank: self.bank,
                transition_mode: self.transition_mode.to_wire(),
            }
            .as_bytes(),
        );
        let start = out.len();
        out.resize(start + 2 * Tixel::NUM_TRANSDUCERS, 0);
        let buf = &mut out[start..];
        for (idx, (phase, intensity)) in phases.iter().zip(intensities).enumerate() {
            let wire = Tixel::wire_index(idx);
            let at = wire / PATTERN_DATA_SIZE * PATTERN_FUSED_LANE_SIZE + wire % PATTERN_DATA_SIZE;
            buf[at] = phase.0;
            buf[at + PATTERN_DATA_SIZE] = intensity.0;
        }
        Ok(())
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        Some(Timing::PatternDivider(PATTERN_DIVIDER_HOLD))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConfigPattern {
    pub bank: PatternBank,
    pub config: SamplingConfig,
    pub size: usize,
    pub loop_behavior: LoopBehavior,
}

impl sealed::Sealed for ConfigPattern {}

impl Operation for ConfigPattern {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigPattern
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        encode_config_pattern(
            self.bank,
            self.config.divide().get(),
            self.size,
            self.loop_behavior,
            out,
        )
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        Some(Timing::PatternDivider(self.config.divide().get()))
    }
}

pub(crate) struct HoldPattern {
    pub(crate) bank: PatternBank,
}

impl sealed::Sealed for HoldPattern {}

impl Operation for HoldPattern {
    fn tag(&self) -> Tag {
        Tag::ArrayConfigPattern
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        encode_config_pattern(
            self.bank,
            PATTERN_DIVIDER_HOLD,
            1,
            LoopBehavior::Infinite,
            out,
        )
    }

    #[allow(private_interfaces)]
    fn timing(&self) -> Option<Timing> {
        Some(Timing::PatternDivider(PATTERN_DIVIDER_HOLD))
    }
}

fn encode_config_pattern(
    bank: PatternBank,
    divider: u16,
    size: usize,
    loop_behavior: LoopBehavior,
    out: &mut BytesMut,
) -> Result<(), Error> {
    if size == 0 || size > usize::from(PATTERN_MAX_SAMPLES) {
        return Err(PayloadError::PatternSizeOutOfRange { size }.into());
    }
    out.extend_from_slice(
        ConfigPatternRequest {
            bank,
            reserved: 0,
            divider: divider.into(),
            size: (size as u16).into(),
            rep: loop_behavior.to_wire().into(),
        }
        .as_bytes(),
    );
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct ActivatePatternBank {
    pub bank: PatternBank,
    pub transition_mode: TransitionMode,
}

impl sealed::Sealed for ActivatePatternBank {}

impl Operation for ActivatePatternBank {
    fn tag(&self) -> Tag {
        Tag::ArrayChangePatternBank
    }

    fn encode(&self, _device: &Device, out: &mut BytesMut) -> Result<(), Error> {
        out.extend_from_slice(
            ChangePatternBankRequest {
                bank: self.bank,
                transition_mode: self.transition_mode.to_wire(),
            }
            .as_bytes(),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU16;

    use tixel_protocol::PATTERN_DIVIDER_SILENCED_MIN;
    use tixel_rs_core::geometry::Geometry;
    use tixel_rs_core::value::Intensity;

    use crate::test_support::geometry;

    use super::*;

    #[test]
    fn write_pattern_packed_puts_the_phase_and_the_level_in_one_byte() {
        let geometry = Geometry::new(vec![Tixel::default()]);
        let device = geometry.iter().next().expect("one device");
        let phases = vec![
            (0..device.num_transducers())
                .map(|idx| Phase((4 * idx) as u8))
                .collect::<Vec<_>>(),
        ];
        let intensities = geometry.intensity_buffer();
        let mut out = BytesMut::new();

        WritePatternPacked {
            bank: PatternBank::B1,
            index: 7,
            phases: &phases,
            intensities: (&intensities).into(),
        }
        .encode(device, &mut out)
        .expect("the sample encodes");

        assert_eq!(out.len(), 4 + Tixel::NUM_TRANSDUCERS);
        assert_eq!(&out[..4], &[1, 0, 7, 0]);
        for idx in 0..device.num_transducers() {
            assert_eq!(
                out[4 + Tixel::wire_index(idx)],
                (4 * idx) as u8 | 0x03,
                "{idx}"
            );
        }
    }

    fn encode_config_pattern(divider: u16) -> Result<BytesMut, Error> {
        let geometry = Geometry::new(vec![Tixel::default()]);
        let device = geometry.iter().next().expect("one device");
        let mut out = BytesMut::new();
        ConfigPattern {
            bank: PatternBank::B0,
            config: SamplingConfig::new(NonZeroU16::new(divider).expect("a nonzero divider")),
            size: 1,
            loop_behavior: LoopBehavior::Infinite,
        }
        .encode(device, &mut out)?;
        Ok(out)
    }

    #[test]
    fn config_pattern_encodes_the_divider_at_the_silenced_minimum() {
        let out = encode_config_pattern(PATTERN_DIVIDER_SILENCED_MIN)
            .expect("the silenced minimum is accepted");
        assert_eq!(&out[2..4], PATTERN_DIVIDER_SILENCED_MIN.to_le_bytes());
    }

    #[test]
    fn config_pattern_accepts_every_divider_below_the_silenced_minimum() {
        for divider in 1..PATTERN_DIVIDER_SILENCED_MIN {
            let out = encode_config_pattern(divider).expect("an unsilenced divider is accepted");
            assert_eq!(&out[2..4], divider.to_le_bytes());
        }
    }

    #[test]
    fn hold_pattern_encodes_the_hold_divider() {
        let geometry = Geometry::new(vec![Tixel::default()]);
        let mut out = BytesMut::new();
        HoldPattern {
            bank: PatternBank::B1,
        }
        .encode(&geometry[0], &mut out)
        .expect("hold is accepted");
        assert_eq!(out[0], 1);
        assert_eq!(&out[2..4], PATTERN_DIVIDER_HOLD.to_le_bytes());
    }

    #[test]
    fn config_pattern_encodes_the_largest_divider_as_an_ordinary_one() {
        let out = encode_config_pattern(u16::MAX).expect("the largest divider is accepted");
        assert_eq!(&out[2..4], u16::MAX.to_le_bytes());
    }

    #[test]
    fn config_pattern_encodes_the_loop_behavior_as_the_rep_field() {
        let geometry = Geometry::new(vec![Tixel::default()]);
        let device = geometry.iter().next().expect("one device");
        for (loop_behavior, rep) in [
            (LoopBehavior::Infinite, 0u16),
            (LoopBehavior::ONCE, 1),
            (LoopBehavior::Finite(NonZeroU16::new(7).unwrap()), 7),
            (LoopBehavior::Finite(NonZeroU16::MAX), 0xFFFF),
        ] {
            let mut out = BytesMut::new();
            ConfigPattern {
                bank: PatternBank::B0,
                config: SamplingConfig::new(
                    NonZeroU16::new(PATTERN_DIVIDER_SILENCED_MIN).expect("a nonzero divider"),
                ),
                size: 1,
                loop_behavior,
            }
            .encode(device, &mut out)
            .expect("the loop behavior is accepted");
            assert_eq!(&out[6..8], rep.to_le_bytes());
        }
    }

    #[test]
    fn write_pattern_fused_puts_each_lane_phases_before_its_intensities() {
        let geometry = geometry(1);
        let phases = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Phase(Tixel::wire_index(idx) as u8))
                .collect::<Vec<_>>(),
        ];
        let intensities = vec![
            (0..Tixel::NUM_TRANSDUCERS)
                .map(|idx| Intensity(!(Tixel::wire_index(idx) as u8)))
                .collect::<Vec<_>>(),
        ];
        let op = WritePatternFused {
            bank: PatternBank::B0,
            transition_mode: TransitionMode::SyncIdx,
            phases: &phases,
            intensities: (&intensities).into(),
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();

        assert_eq!(buf.len(), 2 + 2 * Tixel::NUM_TRANSDUCERS);
        assert_eq!(&buf[..2], &[0, TransitionMode::SyncIdx.to_wire()]);
        for (lane, body) in buf[2..].chunks(2 * PATTERN_DATA_SIZE).enumerate() {
            let (phases, intensities) = body.split_at(PATTERN_DATA_SIZE);
            for offset in 0..PATTERN_DATA_SIZE {
                let wire = (lane * PATTERN_DATA_SIZE + offset) as u8;
                assert_eq!(phases[offset], wire);
                assert_eq!(intensities[offset], !wire);
            }
        }
    }

    #[test]
    fn write_pattern_phase_encodes_the_header_and_the_wire_order() {
        let geometry = geometry(1);
        let mut phases = geometry.phase_buffer();
        phases[0][1] = Phase(0x41);
        let op = WritePatternPhase {
            bank: PatternBank::B1,
            index: 3,
            phases: &phases,
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf.len(), 4 + Tixel::NUM_TRANSDUCERS);
        assert_eq!(&buf[..4], &[1, 0, 3, 0]);
        let wire = 4 + Tixel::wire_index(1);
        assert_eq!(buf[wire], 0x41);
        assert!(
            buf[4..]
                .iter()
                .enumerate()
                .all(|(i, b)| i + 4 == wire || *b == 0x00)
        );
    }

    #[test]
    fn write_pattern_intensity_carries_the_raw_eight_bit_intensity() {
        let geometry = geometry(1);
        let mut intensities = geometry.intensity_buffer();
        intensities[0][1] = Intensity(0xA5);
        let op = WritePatternIntensity {
            bank: PatternBank::B0,
            index: 0,
            intensities: (&intensities).into(),
        };
        let mut buf = BytesMut::new();
        op.encode(&geometry[0], &mut buf).unwrap();
        assert_eq!(buf[4 + Tixel::wire_index(1)], 0xA5);
    }
}
