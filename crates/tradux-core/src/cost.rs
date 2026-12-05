//! Conversion cost and declared lossiness types.

use std::fmt;

/// Non-negative weight used by the conversion graph to rank candidate paths.
///
/// Lower values are preferred. Lossless direct steps have small costs; lossy
/// encoders and cross-medium adapters carry significantly higher costs so the
/// shortest-path search avoids unnecessary information loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Cost(u64);

impl Cost {
    /// Zero cost (identity / free operation).
    pub const ZERO: Self = Self(0);
    /// Default cost for a lossless decode or encode step.
    pub const LOSSLESS: Self = Self(10);
    /// Baseline penalty added for a lossy step (for example JPEG quantisation or dropping alpha).
    pub const LOSSY: Self = Self(1_000);
    /// Baseline cost for a cross-medium adapter (for example rasterising a document).
    pub const CROSS_MEDIUM: Self = Self(10_000);

    /// Construct a custom cost.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Raw numeric cost value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Saturating addition of two costs.
    #[must_use]
    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Declared information loss for a single encoding or adaptation step.
///
/// Encoders report this before encoding so the graph can price paths and the
/// test harness can verify that any observed loss was explicitly declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lossiness {
    /// Cost contribution of this step.
    cost: Cost,
    /// Human-readable descriptions of what information will be lost (empty if lossless).
    reasons: Vec<&'static str>,
}

impl Lossiness {
    /// Declare a completely lossless step with the default [`Cost::LOSSLESS`] weight.
    #[must_use]
    pub const fn lossless() -> Self {
        Self {
            cost: Cost::LOSSLESS,
            reasons: Vec::new(),
        }
    }

    /// Declare a lossy step with a custom cost and one or more reasons.
    #[must_use]
    pub fn lossy(cost: Cost, reasons: impl Into<Vec<&'static str>>) -> Self {
        Self {
            cost,
            reasons: reasons.into(),
        }
    }

    /// Whether this step is lossless (no declared losses).
    #[must_use]
    pub fn is_lossless(&self) -> bool {
        self.reasons.is_empty() && self.cost < Cost::LOSSY
    }

    /// Graph cost of this step.
    #[must_use]
    pub const fn cost(&self) -> Cost {
        self.cost
    }

    /// Declared reasons for information loss.
    #[must_use]
    pub fn reasons(&self) -> &[&'static str] {
        &self.reasons
    }
}

impl Default for Lossiness {
    fn default() -> Self {
        Self::lossless()
    }
}
