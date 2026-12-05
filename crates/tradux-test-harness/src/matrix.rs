//! Round-trip `A -> B -> A` matrix runner.

use std::io::Cursor;

use tradux_core::ConversionGraph;
use tradux_core::ConversionReport;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Result;

use crate::classification::NoopToleranceEvaluator;
use crate::classification::RoundTripClass;
use crate::classification::ToleranceEvaluator;
use crate::classification::ToleranceOutcome;

/// A single sample input file with recorded provenance for matrix testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    /// Human-readable sample identifier (unique within a format).
    pub name: String,
    /// Source format identifier `A`.
    pub format: FormatId,
    /// Raw input bytes.
    pub bytes: Vec<u8>,
    /// Recorded provenance and licence (for example `"self-generated, MIT OR Apache-2.0"`).
    pub provenance: String,
}

impl Sample {
    /// Construct a new sample.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        format: impl Into<FormatId>,
        bytes: impl Into<Vec<u8>>,
        provenance: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            format: format.into(),
            bytes: bytes.into(),
            provenance: provenance.into(),
        }
    }
}

/// Outcome of running a single `A -> B -> A` round trip on one [`Sample`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixEntry {
    /// Source (and final) format `A`.
    pub from: FormatId,
    /// Intermediate format `B`.
    pub via: FormatId,
    /// Sample identifier.
    pub sample: String,
    /// Assigned [`RoundTripClass`].
    pub class: RoundTripClass,
    /// Lossiness reasons declared by adapters/encoders along `A -> B -> A`.
    pub declared_loss_reasons: Vec<String>,
    /// Optional human-readable diagnostic or metric detail.
    pub detail: Option<String>,
}

/// Aggregated report produced by [`MatrixRunner::run_matrix`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MatrixReport {
    /// Deterministically sorted matrix entries.
    pub entries: Vec<MatrixEntry>,
}

impl MatrixReport {
    /// Returns `true` if every entry has a passing [`RoundTripClass`].
    #[must_use]
    pub fn all_passed(&self) -> bool {
        self.entries.iter().all(|entry| entry.class.is_passing())
    }

    /// Iterate over entries that failed.
    pub fn failures(&self) -> impl Iterator<Item = &MatrixEntry> {
        self.entries
            .iter()
            .filter(|entry| !entry.class.is_passing())
    }
}

/// Executes `A -> B -> A` round trips through a real [`ConversionGraph`].
#[derive(Debug)]
pub struct MatrixRunner<'a> {
    graph: &'a ConversionGraph,
    tolerance: Box<dyn ToleranceEvaluator + 'a>,
}

impl<'a> MatrixRunner<'a> {
    /// Construct a runner with the default no-op tolerance evaluator.
    #[must_use]
    pub fn new(graph: &'a ConversionGraph) -> Self {
        Self {
            graph,
            tolerance: Box::new(NoopToleranceEvaluator),
        }
    }

    /// Construct a runner with a custom [`ToleranceEvaluator`] for class 4
    /// lossy metric checks.
    #[must_use]
    pub fn with_tolerance<T>(graph: &'a ConversionGraph, tolerance: T) -> Self
    where
        T: ToleranceEvaluator + 'a,
    {
        Self {
            graph,
            tolerance: Box::new(tolerance),
        }
    }

    /// Execute `sample.format -> via -> sample.format` and classify the result.
    #[must_use]
    pub fn run_pair(&self, sample: &Sample, via: &FormatId) -> MatrixEntry {
        let from = &sample.format;

        let (forward_bytes, forward_report) = match self.convert_bytes(from, via, &sample.bytes) {
            Ok(result) => result,
            Err(err) => {
                return failed_entry(
                    from,
                    via,
                    &sample.name,
                    Vec::new(),
                    format!("A->B failed: {err}"),
                );
            }
        };

        let (back_bytes, back_report) = match self.convert_bytes(via, from, &forward_bytes) {
            Ok(result) => result,
            Err(err) => {
                return failed_entry(
                    from,
                    via,
                    &sample.name,
                    Vec::new(),
                    format!("B->A failed: {err}"),
                );
            }
        };

        let (any_lossy, declared_loss_reasons) =
            collect_lossiness(&forward_report.lossiness, &back_report.lossiness);

        if back_bytes == sample.bytes {
            return MatrixEntry {
                from: from.clone(),
                via: via.clone(),
                sample: sample.name.clone(),
                class: RoundTripClass::ByteIdentical,
                declared_loss_reasons,
                detail: None,
            };
        }

        self.classify_non_identical(sample, via, &back_bytes, any_lossy, declared_loss_reasons)
    }

    fn classify_non_identical(
        &self,
        sample: &Sample,
        via: &FormatId,
        back_bytes: &[u8],
        any_lossy: bool,
        declared_loss_reasons: Vec<String>,
    ) -> MatrixEntry {
        let from = &sample.format;
        let orig_media = match self.decode_with_format(from, &sample.bytes) {
            Ok(media) => media,
            Err(err) => {
                return failed_entry(
                    from,
                    via,
                    &sample.name,
                    declared_loss_reasons,
                    format!("decode original failed: {err}"),
                );
            }
        };

        let rt_media = match self.decode_with_format(from, back_bytes) {
            Ok(media) => media,
            Err(err) => {
                return failed_entry(
                    from,
                    via,
                    &sample.name,
                    declared_loss_reasons,
                    format!("decode round-tripped output failed: {err}"),
                );
            }
        };

        if orig_media == rt_media {
            let is_fixed_point = self
                .convert_bytes(from, via, back_bytes)
                .and_then(|(second_forward, _)| self.convert_bytes(via, from, &second_forward))
                .is_ok_and(|(second_back, _)| second_back == back_bytes);

            let class = if is_fixed_point {
                RoundTripClass::FixedPoint
            } else {
                RoundTripClass::RepresentationEqual
            };
            return MatrixEntry {
                from: from.clone(),
                via: via.clone(),
                sample: sample.name.clone(),
                class,
                declared_loss_reasons,
                detail: None,
            };
        }

        if !any_lossy {
            return failed_entry(
                from,
                via,
                &sample.name,
                declared_loss_reasons,
                "undeclared loss: decoded representation differs without declared lossiness"
                    .to_owned(),
            );
        }

        match self.tolerance.evaluate(from, via, &orig_media, &rt_media) {
            ToleranceOutcome::WithinTolerance(detail) => MatrixEntry {
                from: from.clone(),
                via: via.clone(),
                sample: sample.name.clone(),
                class: RoundTripClass::LossyWithinTolerance,
                declared_loss_reasons,
                detail: Some(detail),
            },
            ToleranceOutcome::OutOfTolerance(detail) => failed_entry(
                from,
                via,
                &sample.name,
                declared_loss_reasons,
                format!("lossy metric out of tolerance: {detail}"),
            ),
            ToleranceOutcome::NotApplicable => MatrixEntry {
                from: from.clone(),
                via: via.clone(),
                sample: sample.name.clone(),
                class: RoundTripClass::DeclaredLoss,
                declared_loss_reasons,
                detail: None,
            },
        }
    }

    /// Run `A -> B -> A` for every `(sample, target)` pair where a conversion
    /// path exists in both directions, returning a deterministically sorted
    /// [`MatrixReport`].
    #[must_use]
    pub fn run_matrix(&self, samples: &[Sample], targets: &[FormatId]) -> MatrixReport {
        let mut entries = Vec::new();
        for sample in samples {
            for target in targets {
                if self.graph.plan(&sample.format, target).is_err()
                    || self.graph.plan(target, &sample.format).is_err()
                {
                    continue;
                }
                entries.push(self.run_pair(sample, target));
            }
        }
        entries.sort_by(|a, b| {
            a.from
                .cmp(&b.from)
                .then_with(|| a.via.cmp(&b.via))
                .then_with(|| a.sample.cmp(&b.sample))
        });
        MatrixReport { entries }
    }

    fn convert_bytes(
        &self,
        from: &FormatId,
        to: &FormatId,
        input: &[u8],
    ) -> Result<(Vec<u8>, ConversionReport)> {
        let mut src = Cursor::new(input);
        let mut dst = Vec::new();
        let report = self.graph.convert(from, to, &mut src, &mut dst)?;
        Ok((dst, report))
    }

    fn decode_with_format(&self, format: &FormatId, bytes: &[u8]) -> Result<Media> {
        let mut candidates: Vec<_> = self
            .graph
            .registry()
            .decoders()
            .iter()
            .filter(|decoder| decoder.format().id == *format)
            .collect();
        candidates.sort_by_key(|decoder| decoder.cost());

        let mut last_err = None;
        for decoder in candidates {
            let mut cursor = Cursor::new(bytes);
            match decoder.decode(&mut cursor) {
                Ok(media) => return Ok(media),
                Err(err) => last_err = Some(err),
            }
        }

        Err(last_err.unwrap_or_else(|| Error::UnknownFormat(format.clone())))
    }
}

fn collect_lossiness(forward: &[Lossiness], back: &[Lossiness]) -> (bool, Vec<String>) {
    let mut any_lossy = false;
    let mut reasons = Vec::new();
    for item in forward.iter().chain(back.iter()) {
        if !item.is_lossless() {
            any_lossy = true;
        }
        for &reason in item.reasons() {
            let reason_str = reason.to_owned();
            if !reasons.contains(&reason_str) {
                reasons.push(reason_str);
            }
        }
    }
    (any_lossy, reasons)
}

fn failed_entry(
    from: &FormatId,
    via: &FormatId,
    sample: &str,
    declared_loss_reasons: Vec<String>,
    detail: String,
) -> MatrixEntry {
    MatrixEntry {
        from: from.clone(),
        via: via.clone(),
        sample: sample.to_owned(),
        class: RoundTripClass::Failed,
        declared_loss_reasons,
        detail: Some(detail),
    }
}
