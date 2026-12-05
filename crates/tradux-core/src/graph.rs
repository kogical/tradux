//! Cost-weighted conversion graph with runtime re-routing on failure.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::BinaryHeap;
use std::io;
use std::io::SeekFrom;

use crate::codec::ReadSeek;
use crate::cost::Cost;
use crate::cost::Lossiness;
use crate::error::Error;
use crate::error::Result;
use crate::format::FormatId;
use crate::format::Medium;
use crate::metadata::AnonymizePolicy;
use crate::registry::Registry;

/// Internal identifier of a single directed edge in the conversion graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum EdgeId {
    Decode(usize),
    Adapt(usize),
    Encode(usize),
}

/// A single step in a planned conversion path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanStep {
    /// Decode input bytes from a format into its universal medium.
    Decode {
        /// Format being decoded.
        format: FormatId,
        /// Target universal medium.
        medium: Medium,
        /// Estimated step cost.
        cost: Cost,
    },
    /// Adapt a universal representation from one medium to another.
    Adapt {
        /// Adapter identifier.
        adapter: &'static str,
        /// Source medium.
        from: Medium,
        /// Target medium.
        to: Medium,
        /// Estimated step cost.
        cost: Cost,
    },
    /// Encode a universal representation into the target format.
    Encode {
        /// Source universal medium.
        medium: Medium,
        /// Target format.
        format: FormatId,
        /// Estimated step cost.
        cost: Cost,
    },
}

/// Ordered sequence of steps chosen by [`ConversionGraph::plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionPlan {
    /// Source format.
    pub from: FormatId,
    /// Target format.
    pub to: FormatId,
    /// Ordered steps (`Decode`, zero or more `Adapt`, `Encode`).
    pub steps: Vec<PlanStep>,
    /// Sum of estimated step costs.
    pub estimated_cost: Cost,
    edges: Vec<EdgeId>,
}

/// Per-conversion options controlling cross-cutting stages such as metadata
/// anonymisation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConversionOptions {
    anonymize: AnonymizePolicy,
}

impl ConversionOptions {
    /// Construct default conversion options (no metadata stripping).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            anonymize: AnonymizePolicy::none(),
        }
    }

    /// Configure the [`AnonymizePolicy`] applied to the universal
    /// [`crate::Media`] value immediately before encoding.
    #[must_use]
    pub fn with_anonymize(mut self, policy: AnonymizePolicy) -> Self {
        self.anonymize = policy;
        self
    }

    /// Borrow the configured [`AnonymizePolicy`].
    #[must_use]
    pub const fn anonymize(&self) -> &AnonymizePolicy {
        &self.anonymize
    }
}

/// Outcome of a completed conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionReport {
    /// Plan that succeeded.
    pub plan: ConversionPlan,
    /// Declared lossiness reported by each adapter and encoder on the concrete
    /// [`crate::Media`] value.
    pub lossiness: Vec<Lossiness>,
    /// Number of candidate paths attempted before succeeding (1 means the
    /// cheapest path worked on the first try).
    pub attempts: usize,
    /// Number of metadata entries stripped by [`ConversionOptions::anonymize`].
    pub stripped_metadata_entries: usize,
}

/// Weighted shortest-path planner and executor over a [`Registry`].
#[derive(Debug, Clone)]
pub struct ConversionGraph {
    registry: Registry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SearchNode {
    Start,
    Medium(Medium),
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeapState {
    cost: Cost,
    node: SearchNode,
}

impl Ord for HeapState {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .cmp(&self.cost)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for HeapState {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl ConversionGraph {
    /// Build a conversion graph backed by `registry`.
    #[must_use]
    pub const fn new(registry: Registry) -> Self {
        Self { registry }
    }

    /// Borrow the underlying [`Registry`].
    #[must_use]
    pub const fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Compute the cheapest conversion plan from `from` to `to`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownFormat`] if either format is not registered, or
    /// [`Error::NoPath`] if no path connects `from` to `to`.
    pub fn plan(&self, from: &FormatId, to: &FormatId) -> Result<ConversionPlan> {
        self.ensure_known(from)?;
        self.ensure_known(to)?;
        self.plan_excluding(from, to, &BTreeSet::new())
    }

    /// Convert bytes from `src` (in format `from`) to `dst` (in format `to`).
    ///
    /// If a decoder, adapter, or encoder fails at runtime, the failing edge is
    /// excluded and the graph re-routes to the next cheapest path.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownFormat`] if either format is unregistered,
    /// [`Error::NoPath`] if no path exists, [`Error::Io`] if seeking `src` or
    /// writing `dst` fails, or [`Error::AllPathsFailed`] if every candidate
    /// path fails at runtime.
    pub fn convert(
        &self,
        from: &FormatId,
        to: &FormatId,
        src: &mut dyn ReadSeek,
        dst: &mut dyn io::Write,
    ) -> Result<ConversionReport> {
        self.convert_with_options(from, to, src, dst, &ConversionOptions::new())
    }

    /// Convert bytes from `src` (in format `from`) to `dst` (in format `to`)
    /// using the supplied [`ConversionOptions`].
    ///
    /// If a decoder, adapter, or encoder fails at runtime, the failing edge is
    /// excluded and the graph re-routes to the next cheapest path.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownFormat`] if either format is unregistered,
    /// [`Error::NoPath`] if no path exists, [`Error::Io`] if seeking `src` or
    /// writing `dst` fails, or [`Error::AllPathsFailed`] if every candidate
    /// path fails at runtime.
    pub fn convert_with_options(
        &self,
        from: &FormatId,
        to: &FormatId,
        src: &mut dyn ReadSeek,
        dst: &mut dyn io::Write,
        options: &ConversionOptions,
    ) -> Result<ConversionReport> {
        self.ensure_known(from)?;
        self.ensure_known(to)?;

        let start_pos = src.stream_position()?;
        let mut excluded = BTreeSet::new();
        let mut attempts = 0_usize;
        let mut last_error: Option<Error> = None;

        loop {
            let plan = match self.plan_excluding(from, to, &excluded) {
                Ok(plan) => plan,
                Err(Error::NoPath { .. }) => {
                    if let Some(err) = last_error {
                        return Err(Error::AllPathsFailed {
                            from: from.clone(),
                            to: to.clone(),
                            last_error: Box::new(err),
                        });
                    }
                    return Err(Error::NoPath {
                        from: from.clone(),
                        to: to.clone(),
                    });
                }
                Err(err) => return Err(err),
            };

            attempts += 1;
            src.seek(SeekFrom::Start(start_pos))?;

            match self.execute_plan(&plan, src, options) {
                Ok(executed) => {
                    dst.write_all(&executed.bytes)?;
                    return Ok(ConversionReport {
                        plan,
                        lossiness: executed.lossiness,
                        attempts,
                        stripped_metadata_entries: executed.stripped_metadata_entries,
                    });
                }
                Err((failed_edge, err)) => {
                    excluded.insert(failed_edge);
                    last_error = Some(err);
                }
            }
        }
    }

    fn ensure_known(&self, id: &FormatId) -> Result<()> {
        if self.registry.format(id).is_none() {
            return Err(Error::UnknownFormat(id.clone()));
        }
        Ok(())
    }

    fn plan_excluding(
        &self,
        from: &FormatId,
        to: &FormatId,
        excluded: &BTreeSet<EdgeId>,
    ) -> Result<ConversionPlan> {
        let mut dist: BTreeMap<SearchNode, Cost> = BTreeMap::new();
        let mut prev: BTreeMap<SearchNode, (SearchNode, EdgeId)> = BTreeMap::new();
        let mut heap = BinaryHeap::new();

        dist.insert(SearchNode::Start, Cost::ZERO);
        heap.push(HeapState {
            cost: Cost::ZERO,
            node: SearchNode::Start,
        });

        while let Some(HeapState { cost, node }) = heap.pop() {
            if node == SearchNode::End {
                break;
            }
            if dist.get(&node).is_some_and(|&best| cost > best) {
                continue;
            }

            match node {
                SearchNode::Start => {
                    for (idx, decoder) in self.registry.decoders().iter().enumerate() {
                        let edge = EdgeId::Decode(idx);
                        if excluded.contains(&edge) || decoder.format().id != *from {
                            continue;
                        }
                        let next_node = SearchNode::Medium(decoder.format().medium);
                        let next_cost = cost.saturating_add(decoder.cost());
                        relax(
                            node, next_node, edge, next_cost, &mut dist, &mut prev, &mut heap,
                        );
                    }
                }
                SearchNode::Medium(medium) => {
                    for (idx, adapter) in self.registry.adapters().iter().enumerate() {
                        let edge = EdgeId::Adapt(idx);
                        if excluded.contains(&edge) || adapter.source_medium() != medium {
                            continue;
                        }
                        let next_node = SearchNode::Medium(adapter.target_medium());
                        let next_cost = cost.saturating_add(adapter.cost());
                        relax(
                            node, next_node, edge, next_cost, &mut dist, &mut prev, &mut heap,
                        );
                    }
                    for (idx, encoder) in self.registry.encoders().iter().enumerate() {
                        let edge = EdgeId::Encode(idx);
                        if excluded.contains(&edge)
                            || encoder.format().id != *to
                            || encoder.format().medium != medium
                        {
                            continue;
                        }
                        let next_cost = cost.saturating_add(encoder.base_cost());
                        relax(
                            node,
                            SearchNode::End,
                            edge,
                            next_cost,
                            &mut dist,
                            &mut prev,
                            &mut heap,
                        );
                    }
                }
                SearchNode::End => {}
            }
        }

        let Some(&estimated_cost) = dist.get(&SearchNode::End) else {
            return Err(Error::NoPath {
                from: from.clone(),
                to: to.clone(),
            });
        };

        let mut edges = Vec::new();
        let mut cursor = SearchNode::End;
        while let Some(&(parent, edge)) = prev.get(&cursor) {
            edges.push(edge);
            cursor = parent;
        }
        edges.reverse();

        let steps = edges.iter().map(|&edge| self.describe_edge(edge)).collect();

        Ok(ConversionPlan {
            from: from.clone(),
            to: to.clone(),
            steps,
            estimated_cost,
            edges,
        })
    }

    fn describe_edge(&self, edge: EdgeId) -> PlanStep {
        match edge {
            EdgeId::Decode(idx) => {
                let decoder = &self.registry.decoders()[idx];
                PlanStep::Decode {
                    format: decoder.format().id.clone(),
                    medium: decoder.format().medium,
                    cost: decoder.cost(),
                }
            }
            EdgeId::Adapt(idx) => {
                let adapter = &self.registry.adapters()[idx];
                PlanStep::Adapt {
                    adapter: adapter.id(),
                    from: adapter.source_medium(),
                    to: adapter.target_medium(),
                    cost: adapter.cost(),
                }
            }
            EdgeId::Encode(idx) => {
                let encoder = &self.registry.encoders()[idx];
                PlanStep::Encode {
                    medium: encoder.format().medium,
                    format: encoder.format().id.clone(),
                    cost: encoder.base_cost(),
                }
            }
        }
    }

    fn execute_plan(
        &self,
        plan: &ConversionPlan,
        src: &mut dyn ReadSeek,
        options: &ConversionOptions,
    ) -> std::result::Result<ExecutedPlan, (EdgeId, Error)> {
        let mut current_media = None;
        let mut lossiness = Vec::new();
        let mut output = Vec::new();
        let mut stripped_metadata_entries = 0_usize;

        for &edge in &plan.edges {
            match edge {
                EdgeId::Decode(idx) => {
                    let decoder = &self.registry.decoders()[idx];
                    let media = decoder.decode(src).map_err(|err| (edge, err))?;
                    current_media = Some(media);
                }
                EdgeId::Adapt(idx) => {
                    let adapter = &self.registry.adapters()[idx];
                    let Some(media) = current_media.take() else {
                        return Err((
                            edge,
                            Error::adapt(adapter.id(), "missing input media for adapter"),
                        ));
                    };
                    lossiness.push(adapter.lossiness(&media));
                    let next_media = adapter.adapt(media).map_err(|err| (edge, err))?;
                    current_media = Some(next_media);
                }
                EdgeId::Encode(idx) => {
                    let encoder = &self.registry.encoders()[idx];
                    let Some(media) = current_media.as_mut() else {
                        return Err((
                            edge,
                            Error::encode(
                                encoder.format().id.clone(),
                                "missing input media for encoder",
                            ),
                        ));
                    };
                    if !options.anonymize.is_noop() {
                        stripped_metadata_entries += media.anonymize(&options.anonymize);
                    }
                    lossiness.push(encoder.lossiness(media));
                    encoder
                        .encode(media, &mut output)
                        .map_err(|err| (edge, err))?;
                }
            }
        }

        Ok(ExecutedPlan {
            bytes: output,
            lossiness,
            stripped_metadata_entries,
        })
    }
}

struct ExecutedPlan {
    bytes: Vec<u8>,
    lossiness: Vec<Lossiness>,
    stripped_metadata_entries: usize,
}

fn relax(
    from: SearchNode,
    to: SearchNode,
    edge: EdgeId,
    cost: Cost,
    dist: &mut BTreeMap<SearchNode, Cost>,
    prev: &mut BTreeMap<SearchNode, (SearchNode, EdgeId)>,
    heap: &mut BinaryHeap<HeapState>,
) {
    if dist.get(&to).is_none_or(|&best| cost < best) {
        dist.insert(to, cost);
        prev.insert(to, (from, edge));
        heap.push(HeapState { cost, node: to });
    }
}
