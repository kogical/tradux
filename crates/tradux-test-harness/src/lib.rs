//! Round-trip `A -> B -> A` verification harness for
//! [Tradux](https://crates.io/crates/tradux).
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Runs every `(sample, intermediate_format)` pair through a real
//! [`tradux_core::ConversionGraph`], classifies each outcome from strongest
//! ([`RoundTripClass::ByteIdentical`]) to weakest
//! ([`RoundTripClass::DeclaredLoss`]), renders a deterministic Markdown report
//! for committing to the repository, and rejects any downgrade relative to a
//! committed baseline.

pub mod classification;
pub mod matrix;
pub mod report;

pub use classification::RoundTripClass;
pub use classification::ToleranceEvaluator;
pub use classification::ToleranceOutcome;
pub use matrix::MatrixEntry;
pub use matrix::MatrixReport;
pub use matrix::MatrixRunner;
pub use matrix::Sample;
pub use report::BaselineEntry;
pub use report::MatrixRegression;
pub use report::ReportParseError;
