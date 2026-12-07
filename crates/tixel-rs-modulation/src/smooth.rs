#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use core::f64::consts::PI;
use core::num::NonZeroU16;

use tixel_rs_core::Freq;
use tixel_rs_core::params::MOD_BUFFER_SAMPLES;
use tixel_rs_core::value::SamplingConfig;

use crate::error::ModulationError;

pub const QUIET_SAMPLING: SamplingConfig = SamplingConfig::new(NonZeroU16::new(2).unwrap());
pub const QUIET_CUTOFF: Freq = Freq::from_hz(148.6);

const KAISER_BETA: f64 = 8.0;
const HALF_TAPS_PER_SAMPLES_PER_CUTOFF: f64 = 0.7356;

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut k = 1.0;
    while term > sum * 1e-16 {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

fn kaiser_sinc(cutoff: f64) -> Vec<f64> {
    let half = (HALF_TAPS_PER_SAMPLES_PER_CUTOFF / cutoff).round().max(1.0) as usize;
    let taps = 2 * half + 1;
    let kernel: Vec<f64> = (0..taps)
        .map(|n| {
            let t = n as f64 - half as f64;
            let r = t / half as f64;
            let window = bessel_i0(KAISER_BETA * (1.0 - r * r).sqrt()) / bessel_i0(KAISER_BETA);
            let sinc = if t == 0.0 {
                1.0
            } else {
                (2.0 * PI * cutoff * t).sin() / (2.0 * PI * cutoff * t)
            };
            2.0 * cutoff * sinc * window
        })
        .collect();
    let gain: f64 = kernel.iter().sum();
    kernel.into_iter().map(|h| h / gain).collect()
}

pub fn low_pass(
    samples: &mut Vec<u8>,
    from: SamplingConfig,
    to: SamplingConfig,
    cutoff: Freq,
) -> Result<(), ModulationError> {
    let (from_divide, to_divide) = (from.divide().get(), to.divide().get());
    if !from_divide.is_multiple_of(to_divide) {
        return Err(ModulationError::LowPassNotUpsampling {
            from: from_divide,
            to: to_divide,
        });
    }
    let factor = usize::from(from_divide / to_divide);
    let len = samples.len().saturating_mul(factor);
    if len > MOD_BUFFER_SAMPLES {
        return Err(ModulationError::UpsampledTooLong {
            len,
            max: MOD_BUFFER_SAMPLES,
        });
    }
    let fs = f64::from(to.freq().hz());
    let fc = f64::from(cutoff.hz());
    if !(fc > 0.0 && fc < fs / 2.0 && fc * len as f64 >= fs) {
        return Err(ModulationError::CutoffOutOfRange { hz: cutoff.hz() });
    }
    let kernel = kaiser_sinc(fc / fs);
    let center = kernel.len() / 2 % len;
    let mut folded = vec![0.0f64; len];
    for (k, h) in kernel.iter().enumerate() {
        folded[(center + len - k % len) % len] += h;
    }
    let held: Vec<u8> = samples
        .iter()
        .flat_map(|&v| core::iter::repeat_n(v, factor))
        .collect();
    *samples = (0..len)
        .map(|i| {
            let acc: f64 = folded
                .iter()
                .enumerate()
                .map(|(j, h)| h * f64::from(held[(i + j) % len]))
                .sum();
            acc.round().clamp(0.0, 255.0) as u8
        })
        .collect();
    Ok(())
}

pub fn quiet(
    samples: &mut Vec<u8>,
    from: SamplingConfig,
) -> Result<SamplingConfig, ModulationError> {
    low_pass(samples, from, QUIET_SAMPLING, QUIET_CUTOFF)?;
    Ok(QUIET_SAMPLING)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const AUTD3_SILENCER_FIR: [f64; 199] = [
        0.0000103, 0.0000071, 0.0000034, -0.0000008, -0.0000055, -0.0000108, -0.0000165,
        -0.0000227, -0.0000294, -0.0000366, -0.0000441, -0.0000520, -0.0000601, -0.0000684,
        -0.0000767, -0.0000850, -0.0000930, -0.0001007, -0.0001078, -0.0001142, -0.0001195,
        -0.0001236, -0.0001261, -0.0001268, -0.0001254, -0.0001215, -0.0001148, -0.0001048,
        -0.0000913, -0.0000737, -0.0000516, -0.0000247, 0.0000076, 0.0000458, 0.0000903, 0.0001416,
        0.0002002, 0.0002665, 0.0003411, 0.0004245, 0.0005170, 0.0006192, 0.0007315, 0.0008544,
        0.0009881, 0.0011331, 0.0012897, 0.0014582, 0.0016389, 0.0018320, 0.0020376, 0.0022559,
        0.0024869, 0.0027308, 0.0029873, 0.0032564, 0.0035381, 0.0038319, 0.0041377, 0.0044550,
        0.0047835, 0.0051226, 0.0054719, 0.0058306, 0.0061981, 0.0065736, 0.0069563, 0.0073453,
        0.0077398, 0.0081386, 0.0085408, 0.0089452, 0.0093508, 0.0097564, 0.0101608, 0.0105628,
        0.0109611, 0.0113544, 0.0117415, 0.0121212, 0.0124921, 0.0128529, 0.0132025, 0.0135397,
        0.0138631, 0.0141717, 0.0144644, 0.0147401, 0.0149977, 0.0152363, 0.0154550, 0.0156530,
        0.0158295, 0.0159839, 0.0161156, 0.0162240, 0.0163087, 0.0163695, 0.0164061, 0.0164183,
        0.0164061, 0.0163695, 0.0163087, 0.0162240, 0.0161156, 0.0159839, 0.0158295, 0.0156530,
        0.0154550, 0.0152363, 0.0149977, 0.0147401, 0.0144644, 0.0141717, 0.0138631, 0.0135397,
        0.0132025, 0.0128529, 0.0124921, 0.0121212, 0.0117415, 0.0113544, 0.0109611, 0.0105628,
        0.0101608, 0.0097564, 0.0093508, 0.0089452, 0.0085408, 0.0081386, 0.0077398, 0.0073453,
        0.0069563, 0.0065736, 0.0061981, 0.0058306, 0.0054719, 0.0051226, 0.0047835, 0.0044550,
        0.0041377, 0.0038319, 0.0035381, 0.0032564, 0.0029873, 0.0027308, 0.0024869, 0.0022559,
        0.0020376, 0.0018320, 0.0016389, 0.0014582, 0.0012897, 0.0011331, 0.0009881, 0.0008544,
        0.0007315, 0.0006192, 0.0005170, 0.0004245, 0.0003411, 0.0002665, 0.0002002, 0.0001416,
        0.0000903, 0.0000458, 0.0000076, -0.0000247, -0.0000516, -0.0000737, -0.0000913,
        -0.0001048, -0.0001148, -0.0001215, -0.0001254, -0.0001268, -0.0001261, -0.0001236,
        -0.0001195, -0.0001142, -0.0001078, -0.0001007, -0.0000930, -0.0000850, -0.0000767,
        -0.0000684, -0.0000601, -0.0000520, -0.0000441, -0.0000366, -0.0000294, -0.0000227,
        -0.0000165, -0.0000108, -0.0000055, -0.0000008, 0.0000034, 0.0000071, 0.0000103,
    ];

    fn config(divide: u16) -> SamplingConfig {
        SamplingConfig::new(NonZeroU16::new(divide).unwrap())
    }

    fn wrap_steps(samples: &[u8]) -> impl Iterator<Item = u8> + '_ {
        samples
            .iter()
            .zip(samples.iter().cycle().skip(1))
            .map(|(&a, &b)| a.abs_diff(b))
    }

    #[test]
    fn the_default_kernel_reproduces_the_autd3_silencer_fir() {
        let kernel = kaiser_sinc(f64::from(QUIET_CUTOFF.hz()) / 20_000.0);
        assert_eq!(kernel.len(), AUTD3_SILENCER_FIR.len());
        let gain: f64 = AUTD3_SILENCER_FIR.iter().sum();
        let peak = AUTD3_SILENCER_FIR[99];
        for (k, (a, b)) in kernel.iter().zip(AUTD3_SILENCER_FIR).enumerate() {
            assert!((a - b / gain).abs() < peak * 0.002, "tap {k}: {a} vs {b}");
        }
    }

    #[test]
    fn a_constant_stays_constant() {
        let mut buf = vec![173u8; 400];
        quiet(&mut buf, config(10)).unwrap();
        assert_eq!(buf.len(), 2000);
        assert!(buf.iter().all(|&v| v == 173));
    }

    #[test]
    fn the_default_upsamples_to_20_khz_and_smooths_across_the_loop_seam() {
        let mut buf: Vec<u8> = (0..160).map(|i| if i < 80 { 255 } else { 0 }).collect();
        assert_eq!(quiet(&mut buf, SamplingConfig::FREQ_4K), Ok(QUIET_SAMPLING));
        assert_eq!(buf.len(), 800);
        assert!(wrap_steps(&buf).all(|step| step <= 5));
        assert_eq!(buf[200], 255);
        assert_eq!(buf[600], 0);
    }

    #[test]
    fn a_tone_well_below_the_cutoff_passes() {
        let n = 400;
        let tone: Vec<u8> = (0..n)
            .map(|i| (127.5 + 100.0 * (2.0 * PI * i as f64 / n as f64).sin()).round() as u8)
            .collect();
        let mut buf = tone.clone();
        low_pass(&mut buf, config(2), config(2), Freq::from_hz(1000.0)).unwrap();
        assert!(buf.iter().zip(&tone).all(|(a, b)| a.abs_diff(*b) <= 1));
    }

    #[rstest]
    #[case::not_a_multiple(
        ModulationError::LowPassNotUpsampling { from: 3, to: 2 },
        vec![0; 10],
        3,
        2,
        100.0
    )]
    #[case::downsampling(
        ModulationError::LowPassNotUpsampling { from: 1, to: 2 },
        vec![0; 10],
        1,
        2,
        100.0
    )]
    #[case::too_long(
        ModulationError::UpsampledTooLong { len: 4100, max: MOD_BUFFER_SAMPLES },
        vec![0; 820],
        10,
        2,
        100.0
    )]
    #[case::nyquist(ModulationError::CutoffOutOfRange { hz: 10_000.0 }, vec![0; 100], 2, 2, 10_000.0)]
    #[case::zero(ModulationError::CutoffOutOfRange { hz: 0.0 }, vec![0; 100], 2, 2, 0.0)]
    #[case::below_one_cycle_per_table(
        ModulationError::CutoffOutOfRange { hz: 199.0 },
        vec![0; 100],
        2,
        2,
        199.0
    )]
    fn low_pass_rejects_invalid_arguments(
        #[case] expected: ModulationError,
        #[case] mut buf: Vec<u8>,
        #[case] from: u16,
        #[case] to: u16,
        #[case] cutoff: f32,
    ) {
        let before = buf.clone();
        assert_eq!(
            low_pass(&mut buf, config(from), config(to), Freq::from_hz(cutoff)),
            Err(expected)
        );
        assert_eq!(buf, before);
    }

    #[test]
    fn low_pass_rejects_a_nan_cutoff() {
        let mut buf = vec![0u8; 100];
        assert!(matches!(
            low_pass(&mut buf, config(2), config(2), Freq::from_hz(f32::NAN)),
            Err(ModulationError::CutoffOutOfRange { .. })
        ));
    }
}
