//! Round-trip result classification and lossy tolerance evaluation.

use std::fmt;
use std::str::FromStr;

use tradux_core::FormatId;
use tradux_core::Media;

/// Classification of an `A -> B -> A` round-trip result, ordered from strongest
/// to weakest guarantee.
///
/// See `docs/testing.md` for the full specification of each class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoundTripClass {
    /// Class 1 (strongest): round-tripped bytes are identical to the original
    /// input bytes.
    ByteIdentical,
    /// Class 2: decoded representation equals the original, and running the
    /// round trip a second time produces bytes identical to the first round
    /// trip (deterministic fixed point).
    FixedPoint,
    /// Class 3: decoded representation of the round-tripped output equals the
    /// decoded representation of the original input.
    RepresentationEqual,
    /// Class 4: lossy conversion within an explicit metric threshold (for
    /// example PSNR/SSIM for images or SNR for audio) with declared lossiness.
    LossyWithinTolerance,
    /// Class 5: information was lost, and an encoder or adapter explicitly
    /// declared lossiness explaining the difference.
    DeclaredLoss,
    /// Not a passing class: conversion errored or information was lost without
    /// being declared.
    Failed,
}

impl RoundTripClass {
    /// Numeric strength rank (lower is stronger: `1` = [`Self::ByteIdentical`],
    /// `5` = [`Self::DeclaredLoss`], `6` = [`Self::Failed`]).
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::ByteIdentical => 1,
            Self::FixedPoint => 2,
            Self::RepresentationEqual => 3,
            Self::LossyWithinTolerance => 4,
            Self::DeclaredLoss => 5,
            Self::Failed => 6,
        }
    }

    /// Returns `true` for classes 1 through 5 (everything except
    /// [`Self::Failed`]).
    #[must_use]
    pub const fn is_passing(self) -> bool {
        !matches!(self, Self::Failed)
    }

    /// Returns `true` if `self` is strictly weaker than `baseline`.
    ///
    /// Used to enforce the rule that a round-trip pair must never be silently
    /// downgraded to a weaker class.
    #[must_use]
    pub const fn is_downgrade_from(self, baseline: Self) -> bool {
        self.rank() > baseline.rank()
    }

    /// Stable machine- and human-readable label used in Markdown reports.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ByteIdentical => "byte-identical",
            Self::FixedPoint => "fixed-point",
            Self::RepresentationEqual => "representation-equal",
            Self::LossyWithinTolerance => "lossy-within-tolerance",
            Self::DeclaredLoss => "declared-loss",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for RoundTripClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Error returned when parsing an unknown [`RoundTripClass`] label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseClassError {
    /// Unrecognised input string.
    pub input: String,
}

impl fmt::Display for ParseClassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown round-trip class `{}`", self.input)
    }
}

impl std::error::Error for ParseClassError {}

impl FromStr for RoundTripClass {
    type Err = ParseClassError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "byte-identical" => Ok(Self::ByteIdentical),
            "fixed-point" => Ok(Self::FixedPoint),
            "representation-equal" => Ok(Self::RepresentationEqual),
            "lossy-within-tolerance" => Ok(Self::LossyWithinTolerance),
            "declared-loss" => Ok(Self::DeclaredLoss),
            "failed" => Ok(Self::Failed),
            other => Err(ParseClassError {
                input: other.to_owned(),
            }),
        }
    }
}

/// Result of a lossy quality metric check between the original and
/// round-tripped universal [`Media`] representations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToleranceOutcome {
    /// No tolerance metric applies to this pair.
    NotApplicable,
    /// Metric passed within the configured threshold (for example
    /// `"PSNR=42.1dB >= 38.0dB"`).
    WithinTolerance(String),
    /// Metric failed to meet the configured threshold.
    OutOfTolerance(String),
}

/// Pluggable evaluator for class 4 ([`RoundTripClass::LossyWithinTolerance`]).
pub trait ToleranceEvaluator: fmt::Debug {
    /// Compare `original` and `round_tripped` decoded representations for the
    /// given `(from, via)` format pair.
    fn evaluate(
        &self,
        from: &FormatId,
        via: &FormatId,
        original: &Media,
        round_tripped: &Media,
    ) -> ToleranceOutcome;
}

/// Default [`ToleranceEvaluator`] that marks every pair as
/// [`ToleranceOutcome::NotApplicable`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopToleranceEvaluator;

impl ToleranceEvaluator for NoopToleranceEvaluator {
    fn evaluate(
        &self,
        _from: &FormatId,
        _via: &FormatId,
        _original: &Media,
        _round_tripped: &Media,
    ) -> ToleranceOutcome {
        ToleranceOutcome::NotApplicable
    }
}
