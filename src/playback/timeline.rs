//! Exact bar-to-sample indexing over tabslib playback order.
//!
//! Timeline construction is pure document arithmetic. It expands repeats via
//! tabslib, applies the tempo active at each source bar, and keeps fractional
//! sample positions until lookup so rounding cannot accumulate across bars.

use tabslib::Document;
use thiserror::Error;

/// Default tempo used when a document has no tempo map entry.
pub const DEFAULT_BPM: f64 = 120.0;

/// Errors raised while building a playback timeline.
#[derive(Debug, Error, PartialEq)]
pub enum TimelineError {
    /// A bar has an invalid zero-valued time-signature component.
    #[error("invalid time signature {0}/{1} at bar {2}")]
    InvalidMeter(u32, u32, usize),
    /// A tempo is missing, non-finite, or not positive.
    #[error("invalid tempo {0} at bar {1}")]
    InvalidTempo(String, usize),
    /// A decimal tempo could not be represented by the exact parser.
    #[error("tempo {0} is not a supported decimal value")]
    UnsupportedTempo(String),
}

/// One occurrence of a source bar in playback order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarOccurrence {
    /// Zero-based position in the expanded playback order.
    pub playback_index: usize,
    /// Zero-based source master-bar index.
    pub source_bar: usize,
    /// Inclusive start sample frame.
    pub sample_start: u64,
    /// Exclusive end sample frame.
    pub sample_end: u64,
}

/// O(1) bar-to-sample and logarithmic sample-to-bar playback index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    occurrences: Vec<BarOccurrence>,
    total_samples: u64,
    sample_rate: u32,
}

impl Timeline {
    /// Builds an index at `sample_rate` frames per second.
    pub fn build(doc: &Document, sample_rate: u32) -> Result<Self, TimelineError> {
        let mut position = Fraction::zero();
        let mut occurrences = Vec::new();
        for (playback_index, source_bar) in tabslib::inspect::playback_order(doc)
            .into_iter()
            .enumerate()
        {
            let master_bar = &doc.master_bars[source_bar];
            let tempo = tempo_at(doc, source_bar);
            let duration = bar_samples(master_bar.time, tempo, sample_rate, source_bar)?;
            let sample_start = position.floor_u64();
            position = position.plus(duration);
            let sample_end = position.floor_u64();
            occurrences.push(BarOccurrence {
                playback_index,
                source_bar,
                sample_start,
                sample_end,
            });
        }
        Ok(Self {
            occurrences,
            total_samples: position.floor_u64(),
            sample_rate,
        })
    }

    /// Returns the number of expanded playback-bar occurrences.
    #[must_use]
    pub fn len(&self) -> usize {
        self.occurrences.len()
    }

    /// Returns whether the timeline has no playback bars.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.occurrences.is_empty()
    }

    /// Returns the sample rate used to build the index.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the total rendered sample-frame count.
    #[must_use]
    pub fn total_samples(&self) -> u64 {
        self.total_samples
    }

    /// Returns the occurrence at an expanded playback index.
    #[must_use]
    pub fn occurrence(&self, playback_index: usize) -> Option<BarOccurrence> {
        self.occurrences.get(playback_index).copied()
    }

    /// Returns the source bar at an expanded playback index.
    #[must_use]
    pub fn sample_at_bar(&self, playback_index: usize) -> Option<u64> {
        self.occurrence(playback_index)
            .map(|occurrence| occurrence.sample_start)
    }

    /// Returns the first playback occurrence of a source bar.
    #[must_use]
    pub fn sample_at_source_bar(&self, source_bar: usize) -> Option<u64> {
        self.occurrences
            .iter()
            .find(|occurrence| occurrence.source_bar == source_bar)
            .map(|occurrence| occurrence.sample_start)
    }

    /// Returns the first-occurrence sample range covering source bars.
    #[must_use]
    pub fn sample_range_for_source_bars(
        &self,
        start_bar: usize,
        end_bar: usize,
    ) -> Option<(u64, u64)> {
        let (start_bar, end_bar) = if start_bar <= end_bar {
            (start_bar, end_bar)
        } else {
            (end_bar, start_bar)
        };
        let start = self
            .occurrences
            .iter()
            .find(|occurrence| occurrence.source_bar == start_bar)?;
        let end = self
            .occurrences
            .iter()
            .find(|occurrence| occurrence.source_bar == end_bar)?;
        Some((start.sample_start, end.sample_end))
    }

    /// Returns the expanded playback index containing `sample`.
    #[must_use]
    pub fn bar_at_sample(&self, sample: u64) -> Option<usize> {
        if sample >= self.total_samples || self.occurrences.is_empty() {
            return None;
        }
        let mut low = 0;
        let mut high = self.occurrences.len();
        while low < high {
            let middle = low.saturating_add(high.saturating_sub(low) / 2);
            if self.occurrences[middle].sample_start <= sample {
                low = middle.saturating_add(1);
            } else {
                high = middle;
            }
        }
        low.checked_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fraction {
    numerator: u128,
    denominator: u128,
}

impl Fraction {
    fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    fn new(numerator: u128, denominator: u128) -> Self {
        let divisor = gcd(numerator, denominator);
        Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        }
    }

    fn plus(self, other: Self) -> Self {
        Self::new(
            self.numerator
                .saturating_mul(other.denominator)
                .saturating_add(other.numerator.saturating_mul(self.denominator)),
            self.denominator.saturating_mul(other.denominator),
        )
    }

    fn floor_u64(self) -> u64 {
        let whole = self.numerator / self.denominator;
        u64::try_from(whole).unwrap_or(u64::MAX)
    }
}

fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

fn tempo_at(doc: &Document, source_bar: usize) -> f64 {
    doc.tempo_map
        .iter()
        .rfind(|change| change.at_bar <= source_bar)
        .map_or(DEFAULT_BPM, |change| change.bpm)
}

fn bar_samples(
    meter: (u32, u32),
    bpm: f64,
    sample_rate: u32,
    source_bar: usize,
) -> Result<Fraction, TimelineError> {
    if meter.0 == 0 || meter.1 == 0 {
        return Err(TimelineError::InvalidMeter(meter.0, meter.1, source_bar));
    }
    let bpm_text = bpm.to_string();
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TimelineError::InvalidTempo(bpm_text, source_bar));
    }
    let (bpm_numerator, bpm_denominator) = decimal_fraction(&bpm_text)?;
    let numerator = u128::from(meter.0)
        .saturating_mul(240)
        .saturating_mul(u128::from(sample_rate))
        .saturating_mul(bpm_denominator);
    let denominator = u128::from(meter.1).saturating_mul(bpm_numerator);
    Ok(Fraction::new(numerator, denominator))
}

fn decimal_fraction(value: &str) -> Result<(u128, u128), TimelineError> {
    let Some((whole, fraction)) = value.split_once('.') else {
        return value
            .parse::<u128>()
            .map(|numerator| (numerator, 1))
            .map_err(|_| TimelineError::UnsupportedTempo(value.to_string()));
    };
    let whole = whole
        .parse::<u128>()
        .map_err(|_| TimelineError::UnsupportedTempo(value.to_string()))?;
    let fractional = fraction
        .parse::<u128>()
        .map_err(|_| TimelineError::UnsupportedTempo(value.to_string()))?;
    let digits = u32::try_from(fraction.len())
        .map_err(|_| TimelineError::UnsupportedTempo(value.to_string()))?;
    let denominator = 10u128
        .checked_pow(digits)
        .ok_or_else(|| TimelineError::UnsupportedTempo(value.to_string()))?;
    let numerator = whole
        .checked_mul(denominator)
        .and_then(|value| value.checked_add(fractional))
        .ok_or_else(|| TimelineError::UnsupportedTempo(value.to_string()))?;
    Ok((numerator, denominator))
}

#[cfg(test)]
#[path = "timeline_test.rs"]
mod tests;
