//! Cross-medium [`ArchiveToDataAdapter`] emitting a structured manifest of
//! [`Media::Archive`] entries as [`Media::Data`].

use tradux_core::Adapter;
use tradux_core::ArchiveEntryKind;
use tradux_core::Cost;
use tradux_core::DataValue;
use tradux_core::Error;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "archive-to-data";

/// Cross-medium adapter converting [`Media::Archive`] into a structured
/// [`Media::Data`] manifest.
///
/// Emits a [`DataValue::Array`] of insertion-ordered [`DataValue::Map`]
/// records with keys `path`, `kind`, `size`, `mode`, `mtime` (and
/// `link_target` for symbolic links). Because the output is a flat array of
/// objects, downstream encoders such as JSON, YAML, and CSV all work directly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArchiveToDataAdapter;

impl ArchiveToDataAdapter {
    /// Construct a new [`ArchiveToDataAdapter`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Adapter for ArchiveToDataAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Archive
    }

    fn target_medium(&self) -> Medium {
        Medium::Data
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec![
                "cross-medium archive-to-data adaptation",
                "archive entry file payloads omitted; manifest metadata only",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Archive { archive, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Archive,
                actual: media.medium(),
            });
        };

        let entries: Vec<DataValue> = archive
            .entries
            .into_iter()
            .map(|entry| {
                let kind_str = match entry.kind {
                    ArchiveEntryKind::File => "file",
                    ArchiveEntryKind::Directory => "directory",
                    ArchiveEntryKind::Symlink => "symlink",
                    _ => "other",
                };
                let size = i128::try_from(entry.data.len()).unwrap_or(i128::MAX);
                let mut fields = vec![
                    (
                        DataValue::String("path".to_owned()),
                        DataValue::String(entry.path),
                    ),
                    (
                        DataValue::String("kind".to_owned()),
                        DataValue::String(kind_str.to_owned()),
                    ),
                    (DataValue::String("size".to_owned()), DataValue::Int(size)),
                    (
                        DataValue::String("mode".to_owned()),
                        entry
                            .mode
                            .map_or(DataValue::Null, |m| DataValue::Int(i128::from(m))),
                    ),
                    (
                        DataValue::String("mtime".to_owned()),
                        entry
                            .mtime
                            .map_or(DataValue::Null, |t| DataValue::Int(i128::from(t))),
                    ),
                ];
                if let Some(target) = entry.link_target {
                    fields.push((
                        DataValue::String("link_target".to_owned()),
                        DataValue::String(target),
                    ));
                }
                DataValue::Map(fields)
            })
            .collect();

        let mut out = Media::data(DataValue::Array(entries));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}
