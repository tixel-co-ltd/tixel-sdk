use std::time::Duration;

pub struct Stats {
    pub mean: f64,
    pub p50: f64,
    pub p99: f64,
    pub min: f64,
    pub max: f64,
}

impl Stats {
    pub fn new(mut samples: Vec<f64>) -> Option<Self> {
        samples.sort_unstable_by(f64::total_cmp);
        let (&min, &max) = (samples.first()?, samples.last()?);
        let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
        Some(Self {
            mean: samples.iter().sum::<f64>() / samples.len() as f64,
            p50: at(0.50),
            p99: at(0.99),
            min,
            max,
        })
    }
}

pub fn count_per_window(
    completions: impl Iterator<Item = Duration>,
    window: Duration,
    duration: Duration,
) -> Vec<usize> {
    let mut counts = vec![0; (duration.as_nanos() / window.as_nanos()) as usize];
    for at in completions {
        if let Some(count) = counts.get_mut((at.as_nanos() / window.as_nanos()) as usize) {
            *count += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_picked_from_the_sorted_samples() {
        let stats = Stats::new((0..=100).rev().map(f64::from).collect()).unwrap();
        assert_eq!(
            [stats.mean, stats.p50, stats.p99, stats.min, stats.max],
            [50.0, 50.0, 99.0, 0.0, 100.0]
        );
        assert!(Stats::new(Vec::new()).is_none());
    }

    #[test]
    fn stalled_windows_count_as_zero_and_late_completions_are_ignored() {
        let ms = Duration::from_millis;
        let counts = count_per_window([0, 99, 250, 300].map(ms).into_iter(), ms(100), ms(300));
        assert_eq!(counts, [2, 0, 1]);
    }
}
