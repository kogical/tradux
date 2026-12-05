//! Deterministic Markdown report rendering and baseline regression checks.

use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;

use tradux_core::FormatId;

use crate::classification::RoundTripClass;
use crate::matrix::MatrixReport;

/// Expected round-trip class for a `(from, via, sample)` triple loaded from a
/// committed Markdown matrix report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineEntry {
    /// Source (and final) format `A`.
    pub from: FormatId,
    /// Intermediate format `B`.
    pub via: FormatId,
    /// Sample identifier.
    pub sample: String,
    /// Recorded [`RoundTripClass`].
    pub class: RoundTripClass,
}

/// Regression detected when comparing a [`MatrixReport`] against a committed
/// baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatrixRegression {
    /// A pair failed (`RoundTripClass::Failed`).
    Failed {
        /// Source format `A`.
        from: FormatId,
        /// Intermediate format `B`.
        via: FormatId,
        /// Sample identifier.
        sample: String,
        /// Optional failure detail.
        detail: Option<String>,
    },
    /// A pair downgraded from a stronger baseline class to a weaker class.
    Downgraded {
        /// Source format `A`.
        from: FormatId,
        /// Intermediate format `B`.
        via: FormatId,
        /// Sample identifier.
        sample: String,
        /// Previously recorded class.
        baseline: RoundTripClass,
        /// Newly observed weaker class.
        actual: RoundTripClass,
    },
    /// A pair present in the committed baseline is missing from the new run.
    MissingFromReport {
        /// Source format `A`.
        from: FormatId,
        /// Intermediate format `B`.
        via: FormatId,
        /// Sample identifier.
        sample: String,
        /// Previously recorded class.
        baseline: RoundTripClass,
    },
}

impl fmt::Display for MatrixRegression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed {
                from,
                via,
                sample,
                detail,
            } => match detail {
                Some(msg) => write!(f, "{from} -> {via} -> {from} ({sample}): failed ({msg})"),
                None => write!(f, "{from} -> {via} -> {from} ({sample}): failed"),
            },
            Self::Downgraded {
                from,
                via,
                sample,
                baseline,
                actual,
            } => write!(
                f,
                "{from} -> {via} -> {from} ({sample}): downgraded from `{baseline}` to `{actual}`"
            ),
            Self::MissingFromReport {
                from,
                via,
                sample,
                baseline,
            } => write!(
                f,
                "{from} -> {via} -> {from} ({sample}): missing from report (baseline was `{baseline}`)"
            ),
        }
    }
}

/// Error returned when parsing a committed Markdown matrix report fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportParseError {
    /// 1-based line number where parsing failed.
    pub line: usize,
    /// Human-readable reason.
    pub message: String,
}

impl fmt::Display for ReportParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "matrix report line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ReportParseError {}

impl MatrixReport {
    /// Render this report as a deterministic GitHub-flavoured Markdown table
    /// suitable for committing to the repository.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut out = String::from(
            "| From | Via | Sample | Class | Notes |\n| --- | --- | --- | --- | --- |\n",
        );
        for entry in &self.entries {
            let notes = format_notes(&entry.declared_loss_reasons, entry.detail.as_deref());
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                escape_cell(entry.from.as_str()),
                escape_cell(entry.via.as_str()),
                escape_cell(&entry.sample),
                entry.class.label(),
                escape_cell(&notes),
            );
        }
        out
    }

    /// Parse a committed Markdown matrix report produced by
    /// [`Self::to_markdown`].
    ///
    /// # Errors
    ///
    /// Returns [`ReportParseError`] if a table row has fewer than four columns
    /// or contains an unrecognised [`RoundTripClass`] label.
    pub fn parse_markdown(input: &str) -> Result<Vec<BaselineEntry>, ReportParseError> {
        let mut entries = Vec::new();
        for (idx, raw_line) in input.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || !trimmed.starts_with('|') {
                continue;
            }
            let cells: Vec<&str> = trimmed
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            if cells.len() < 4 {
                return Err(ReportParseError {
                    line: line_no,
                    message: format!("expected at least 4 table columns, got {}", cells.len()),
                });
            }
            if is_header_or_separator(&cells) {
                continue;
            }
            let class = cells[3]
                .parse::<RoundTripClass>()
                .map_err(|err| ReportParseError {
                    line: line_no,
                    message: err.to_string(),
                })?;
            entries.push(BaselineEntry {
                from: FormatId::from(cells[0].to_owned()),
                via: FormatId::from(cells[1].to_owned()),
                sample: cells[2].to_owned(),
                class,
            });
        }
        Ok(entries)
    }

    /// Compare this report against a committed `baseline`, returning an error
    /// with every detected [`MatrixRegression`].
    ///
    /// - Any entry with [`RoundTripClass::Failed`] is a regression.
    /// - Any entry whose class is weaker than `baseline` is a regression.
    /// - Any entry present in `baseline` but absent from `self` is a
    ///   regression.
    /// - Upgrading a pair to a stronger class is allowed.
    ///
    /// # Errors
    ///
    /// Returns `Err(regressions)` containing one or more [`MatrixRegression`]
    /// entries when any failure, downgrade, or missing baseline pair is found.
    pub fn check_against_baseline(
        &self,
        baseline: &[BaselineEntry],
    ) -> Result<(), Vec<MatrixRegression>> {
        let mut regressions = Vec::new();

        let actual_map: BTreeMap<(&FormatId, &FormatId, &str), &crate::matrix::MatrixEntry> = self
            .entries
            .iter()
            .map(|entry| ((&entry.from, &entry.via, entry.sample.as_str()), entry))
            .collect();

        for entry in &self.entries {
            if !entry.class.is_passing() {
                regressions.push(MatrixRegression::Failed {
                    from: entry.from.clone(),
                    via: entry.via.clone(),
                    sample: entry.sample.clone(),
                    detail: entry.detail.clone(),
                });
            }
        }

        for base in baseline {
            let key = (&base.from, &base.via, base.sample.as_str());
            match actual_map.get(&key) {
                Some(actual) => {
                    if actual.class.is_passing() && actual.class.is_downgrade_from(base.class) {
                        regressions.push(MatrixRegression::Downgraded {
                            from: base.from.clone(),
                            via: base.via.clone(),
                            sample: base.sample.clone(),
                            baseline: base.class,
                            actual: actual.class,
                        });
                    }
                }
                None => {
                    regressions.push(MatrixRegression::MissingFromReport {
                        from: base.from.clone(),
                        via: base.via.clone(),
                        sample: base.sample.clone(),
                        baseline: base.class,
                    });
                }
            }
        }

        if regressions.is_empty() {
            Ok(())
        } else {
            Err(regressions)
        }
    }
}

fn is_header_or_separator(cells: &[&str]) -> bool {
    if cells[0].eq_ignore_ascii_case("from") && cells[1].eq_ignore_ascii_case("via") {
        return true;
    }
    cells
        .iter()
        .all(|cell| !cell.is_empty() && cell.chars().all(|ch| ch == '-' || ch == ':'))
}

fn format_notes(reasons: &[String], detail: Option<&str>) -> String {
    match (reasons.is_empty(), detail) {
        (true, None) => String::new(),
        (true, Some(detail)) => detail.to_owned(),
        (false, None) => reasons.join("; "),
        (false, Some(detail)) => format!("{}; {detail}", reasons.join("; ")),
    }
}

fn escape_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}
