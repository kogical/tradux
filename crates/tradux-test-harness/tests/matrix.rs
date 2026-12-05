//! End-to-end verification of `tradux-test-harness`: all five round-trip
//! classes, undeclared-loss detection, Markdown report round-tripping, and
//! baseline regression checks.

use std::io;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use tradux_core::ConversionGraph;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::ReadSeek;
use tradux_core::Registry;
use tradux_core::Result;
use tradux_test_harness::BaselineEntry;
use tradux_test_harness::MatrixRegression;
use tradux_test_harness::MatrixReport;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::RoundTripClass;
use tradux_test_harness::Sample;
use tradux_test_harness::ToleranceEvaluator;
use tradux_test_harness::ToleranceOutcome;

fn info(id: &'static str, lossless: bool) -> FormatInfo {
    FormatInfo {
        id: FormatId::new(id),
        name: id,
        medium: Medium::Data,
        extensions: &[],
        mime_types: &[],
        lossless,
    }
}

/// Lossless canonical codec: trims whitespace on decode and writes trimmed text
/// on encode. Canonical inputs are byte-identical; non-canonical inputs reach a
/// fixed point on the second round trip.
#[derive(Debug)]
struct CanonicalTextCodec {
    info: FormatInfo,
}

impl Decoder for CanonicalTextCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut s = String::new();
        src.read_to_string(&mut s)?;
        Ok(Media::data(DataValue::String(s.trim().to_owned())))
    }
}

impl Encoder for CanonicalTextCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        match media {
            Media::Data {
                value: DataValue::String(s),
                ..
            } => {
                dst.write_all(s.as_bytes())?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

/// Non-deterministic lossless codec: prefixes each encoded payload with an
/// incrementing counter stripped during decode, so representation is equal but
/// bytes never reach a fixed point.
#[derive(Debug)]
struct NonDeterministicCodec {
    info: FormatInfo,
    counter: AtomicUsize,
}

impl Decoder for NonDeterministicCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut s = String::new();
        src.read_to_string(&mut s)?;
        let body = s.split_once(':').map_or(s.as_str(), |(_, rest)| rest);
        Ok(Media::data(DataValue::String(body.to_owned())))
    }
}

impl Encoder for NonDeterministicCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        match media {
            Media::Data {
                value: DataValue::String(s),
                ..
            } => {
                write!(dst, "{n}:{s}")?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

/// Codec that lowercases strings when encoding (information loss). Can either
/// declare the loss honestly or omit the declaration to simulate a buggy codec.
#[derive(Debug)]
struct LossyCaseCodec {
    info: FormatInfo,
    declare_loss: bool,
}

impl Decoder for LossyCaseCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut s = String::new();
        src.read_to_string(&mut s)?;
        Ok(Media::data(DataValue::String(s)))
    }
}

impl Encoder for LossyCaseCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        if self.declare_loss {
            Lossiness::lossy(Cost::LOSSY, vec!["case folding"])
        } else {
            Lossiness::lossless()
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        match media {
            Media::Data {
                value: DataValue::String(s),
                ..
            } => {
                dst.write_all(s.to_lowercase().as_bytes())?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

#[derive(Debug)]
struct CaseInsensitiveTolerance {
    allow: bool,
}

impl ToleranceEvaluator for CaseInsensitiveTolerance {
    fn evaluate(
        &self,
        _from: &FormatId,
        _via: &FormatId,
        original: &Media,
        round_tripped: &Media,
    ) -> ToleranceOutcome {
        match (original, round_tripped) {
            (
                Media::Data {
                    value: DataValue::String(a),
                    ..
                },
                Media::Data {
                    value: DataValue::String(b),
                    ..
                },
            ) if a.eq_ignore_ascii_case(b) => {
                if self.allow {
                    ToleranceOutcome::WithinTolerance("case-insensitive match".to_owned())
                } else {
                    ToleranceOutcome::OutOfTolerance("case difference exceeded budget".to_owned())
                }
            }
            _ => ToleranceOutcome::NotApplicable,
        }
    }
}

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();

    for id in ["canon-a", "canon-b"] {
        let fmt = info(id, true);
        registry.register_decoder(CanonicalTextCodec { info: fmt.clone() });
        registry.register_encoder(CanonicalTextCodec { info: fmt });
    }

    let nondet = info("nondet", true);
    registry.register_decoder(NonDeterministicCodec {
        info: nondet.clone(),
        counter: AtomicUsize::new(0),
    });
    registry.register_encoder(NonDeterministicCodec {
        info: nondet,
        counter: AtomicUsize::new(0),
    });

    let lossy = info("lossy", false);
    registry.register_decoder(LossyCaseCodec {
        info: lossy.clone(),
        declare_loss: true,
    });
    registry.register_encoder(LossyCaseCodec {
        info: lossy,
        declare_loss: true,
    });

    let silent_loss = info("silent-loss", true);
    registry.register_decoder(LossyCaseCodec {
        info: silent_loss.clone(),
        declare_loss: false,
    });
    registry.register_encoder(LossyCaseCodec {
        info: silent_loss,
        declare_loss: false,
    });

    ConversionGraph::new(registry)
}

#[test]
fn classifies_all_five_classes_and_rejects_undeclared_loss() {
    let graph = build_graph();
    let runner = MatrixRunner::new(&graph);

    // Class 1: ByteIdentical
    let canonical_sample = Sample::new("canonical", "canon-a", b"Hello".to_vec(), "self-generated");
    let c1 = runner.run_pair(&canonical_sample, &FormatId::new("canon-b"));
    assert_eq!(c1.class, RoundTripClass::ByteIdentical);

    // Class 2: FixedPoint (extra whitespace trimmed on first pass, stable on second)
    let foreign_sample = Sample::new(
        "foreign",
        "canon-a",
        b"  Hello  \n".to_vec(),
        "self-generated",
    );
    let c2 = runner.run_pair(&foreign_sample, &FormatId::new("canon-b"));
    assert_eq!(c2.class, RoundTripClass::FixedPoint);

    // Class 3: RepresentationEqual (non-deterministic header counter)
    let nondet_sample = Sample::new("nondet", "nondet", b"99:Hello".to_vec(), "self-generated");
    let c3 = runner.run_pair(&nondet_sample, &FormatId::new("canon-b"));
    assert_eq!(c3.class, RoundTripClass::RepresentationEqual);

    // Class 5: DeclaredLoss (without tolerance evaluator)
    let c5 = runner.run_pair(&canonical_sample, &FormatId::new("lossy"));
    assert_eq!(c5.class, RoundTripClass::DeclaredLoss);
    assert_eq!(c5.declared_loss_reasons, vec!["case folding"]);

    // Class 4: LossyWithinTolerance (with passing tolerance evaluator)
    let tol_runner = MatrixRunner::with_tolerance(&graph, CaseInsensitiveTolerance { allow: true });
    let c4 = tol_runner.run_pair(&canonical_sample, &FormatId::new("lossy"));
    assert_eq!(c4.class, RoundTripClass::LossyWithinTolerance);
    assert_eq!(c4.detail.as_deref(), Some("case-insensitive match"));

    // Class 4 failure: OutOfTolerance -> Failed
    let strict_runner =
        MatrixRunner::with_tolerance(&graph, CaseInsensitiveTolerance { allow: false });
    let c4_fail = strict_runner.run_pair(&canonical_sample, &FormatId::new("lossy"));
    assert_eq!(c4_fail.class, RoundTripClass::Failed);

    // Undeclared loss MUST fail, even though the output is deterministic!
    let undeclared = runner.run_pair(&canonical_sample, &FormatId::new("silent-loss"));
    assert_eq!(undeclared.class, RoundTripClass::Failed);
    assert!(
        undeclared
            .detail
            .as_deref()
            .is_some_and(|msg| msg.contains("undeclared loss"))
    );
}

#[test]
fn markdown_report_round_trips_and_enforces_no_downgrades() {
    let graph = build_graph();
    let runner = MatrixRunner::new(&graph);

    let samples = vec![
        Sample::new("canonical", "canon-a", b"Hello".to_vec(), "self-generated"),
        Sample::new("foreign", "canon-a", b"  Hello ".to_vec(), "self-generated"),
    ];
    let targets = vec![FormatId::new("canon-b"), FormatId::new("lossy")];

    let report = runner.run_matrix(&samples, &targets);
    assert!(report.all_passed());
    assert_eq!(report.entries.len(), 4);

    let markdown = report.to_markdown();
    let baseline = MatrixReport::parse_markdown(&markdown).expect("valid markdown report");
    assert_eq!(baseline.len(), 4);
    assert!(report.check_against_baseline(&baseline).is_ok());

    // Upgrading a pair (baseline was weaker) is permitted.
    let weaker_baseline = vec![BaselineEntry {
        from: FormatId::new("canon-a"),
        via: FormatId::new("canon-b"),
        sample: "canonical".to_owned(),
        class: RoundTripClass::FixedPoint,
    }];
    assert!(report.check_against_baseline(&weaker_baseline).is_ok());

    // Downgrading a pair (baseline was stronger) is rejected.
    let stronger_baseline = vec![BaselineEntry {
        from: FormatId::new("canon-a"),
        via: FormatId::new("lossy"),
        sample: "canonical".to_owned(),
        class: RoundTripClass::RepresentationEqual,
    }];
    let Err(regressions) = report.check_against_baseline(&stronger_baseline) else {
        panic!("expected downgrade regression");
    };
    assert_eq!(
        regressions,
        vec![MatrixRegression::Downgraded {
            from: FormatId::new("canon-a"),
            via: FormatId::new("lossy"),
            sample: "canonical".to_owned(),
            baseline: RoundTripClass::RepresentationEqual,
            actual: RoundTripClass::DeclaredLoss,
        }]
    );

    // Missing baseline entry is rejected.
    let missing_baseline = vec![BaselineEntry {
        from: FormatId::new("canon-a"),
        via: FormatId::new("canon-b"),
        sample: "removed-sample".to_owned(),
        class: RoundTripClass::ByteIdentical,
    }];
    let Err(missing_regressions) = report.check_against_baseline(&missing_baseline) else {
        panic!("expected missing entry regression");
    };
    assert!(matches!(
        missing_regressions.as_slice(),
        [MatrixRegression::MissingFromReport { .. }]
    ));
}
