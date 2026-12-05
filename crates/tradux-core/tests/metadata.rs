//! Tests for typed/categorised metadata, anonymisation policies, and
//! `ConversionOptions` integration in `ConversionGraph`.

use std::io;
use std::io::Cursor;

use tradux_core::AnonymizePolicy;
use tradux_core::ConversionGraph;
use tradux_core::ConversionOptions;
use tradux_core::DataValue;
use tradux_core::Decoder;
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Metadata;
use tradux_core::MetadataCategory;
use tradux_core::MetadataEntry;
use tradux_core::MetadataValue;
use tradux_core::ReadSeek;
use tradux_core::Registry;
use tradux_core::Result;

fn sample_metadata() -> Metadata {
    let mut meta = Metadata::new();
    meta.insert_text("exif.author", MetadataCategory::Pii, "Alice");
    meta.insert_text("exif.gps", MetadataCategory::Pii, "48.8566,2.3522");
    meta.insert_text("image.dpi", MetadataCategory::Sizing, "300");
    meta.insert_bytes("icc.profile", MetadataCategory::ColorProfile, vec![1, 2, 3]);
    meta.insert_text("exif.orientation", MetadataCategory::Orientation, "6");
    meta.insert_text("codec.version", MetadataCategory::Technical, "1.0");
    meta.insert_bytes("xmp.raw", MetadataCategory::Opaque, vec![0xDE, 0xAD]);
    meta
}

#[test]
fn metadata_stores_text_and_binary_entries() {
    let meta = sample_metadata();
    assert_eq!(meta.len(), 7);
    assert!(!meta.is_empty());
    assert_eq!(meta.get_text("exif.author"), Some("Alice"));
    assert_eq!(meta.get_bytes("exif.author"), None);
    assert_eq!(meta.get_bytes("icc.profile"), Some(&[1, 2, 3][..]));
    assert_eq!(meta.get_text("icc.profile"), None);
    assert_eq!(
        meta.get("xmp.raw"),
        Some(&MetadataEntry::bytes(
            MetadataCategory::Opaque,
            vec![0xDE, 0xAD]
        ))
    );
    assert_eq!(
        meta.get("exif.author").map(MetadataEntry::value),
        Some(&MetadataValue::Text("Alice".to_owned()))
    );
}

#[test]
fn policy_none_is_noop() {
    let mut meta = sample_metadata();
    let policy = AnonymizePolicy::none();
    assert!(policy.is_noop());
    assert_eq!(meta.anonymize(&policy), 0);
    assert_eq!(meta.len(), 7);
}

#[test]
fn policy_pii_strips_pii_and_opaque() {
    let mut meta = sample_metadata();
    let stripped = meta.anonymize(&AnonymizePolicy::pii());
    assert_eq!(stripped, 3);
    assert!(meta.get("exif.author").is_none());
    assert!(meta.get("exif.gps").is_none());
    assert!(meta.get("xmp.raw").is_none());
    assert!(meta.get("image.dpi").is_some());
    assert!(meta.get("icc.profile").is_some());
    assert!(meta.get("exif.orientation").is_some());
    assert!(meta.get("codec.version").is_some());
}

#[test]
fn policy_sizing_strips_only_sizing() {
    let mut meta = sample_metadata();
    let stripped = meta.anonymize(&AnonymizePolicy::sizing());
    assert_eq!(stripped, 1);
    assert!(meta.get("image.dpi").is_none());
    assert_eq!(meta.len(), 6);
}

#[test]
fn policy_all_keeps_rendering_critical_by_default() {
    let mut meta = sample_metadata();
    let stripped = meta.anonymize(&AnonymizePolicy::all());
    assert_eq!(stripped, 5);
    assert_eq!(meta.len(), 2);
    assert!(meta.get("icc.profile").is_some());
    assert!(meta.get("exif.orientation").is_some());
}

#[test]
fn policy_all_strict_strips_everything_unless_kept() {
    let mut meta = sample_metadata();
    let policy = AnonymizePolicy::all_strict().keep_key("icc.profile");
    let stripped = meta.anonymize(&policy);
    assert_eq!(stripped, 6);
    assert_eq!(meta.len(), 1);
    assert!(meta.get("icc.profile").is_some());
}

#[test]
fn policy_key_precedence_overrides_categories() {
    let mut meta = sample_metadata();
    let policy = AnonymizePolicy::pii()
        .keep_key("exif.author")
        .strip_key("codec.version");
    let stripped = meta.anonymize(&policy);
    // Stripped: exif.gps, xmp.raw, codec.version. Kept: exif.author, image.dpi, icc.profile, exif.orientation.
    assert_eq!(stripped, 3);
    assert_eq!(meta.get_text("exif.author"), Some("Alice"));
    assert!(meta.get("exif.gps").is_none());
    assert!(meta.get("codec.version").is_none());
}

#[derive(Debug)]
struct MetaCarrierCodec {
    info: FormatInfo,
}

impl Decoder for MetaCarrierCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut body = String::new();
        src.read_to_string(&mut body)?;
        let mut media = Media::data(DataValue::String(body));
        *media.metadata_mut() = sample_metadata();
        Ok(media)
    }
}

impl Encoder for MetaCarrierCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        match media {
            Media::Data {
                value: DataValue::String(text),
                metadata,
            } => {
                let keys: Vec<&str> = metadata.iter().map(|(k, _)| k).collect();
                write!(dst, "{text}|{}", keys.join(","))?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

#[test]
fn graph_convert_with_options_strips_metadata_before_encoding() -> Result<()> {
    let info = FormatInfo {
        id: FormatId::new("meta"),
        name: "Meta Carrier",
        medium: Medium::Data,
        extensions: &["meta"],
        mime_types: &["text/x-meta"],
        lossless: true,
    };
    let mut registry = Registry::new();
    registry.register_decoder(MetaCarrierCodec { info: info.clone() });
    registry.register_encoder(MetaCarrierCodec { info });
    let graph = ConversionGraph::new(registry);

    let mut src = Cursor::new(b"payload");
    let mut dst_default = Vec::new();
    let report_default = graph.convert(
        &FormatId::new("meta"),
        &FormatId::new("meta"),
        &mut src,
        &mut dst_default,
    )?;
    assert_eq!(report_default.stripped_metadata_entries, 0);
    assert!(String::from_utf8_lossy(&dst_default).contains("exif.author"));

    let options = ConversionOptions::new().with_anonymize(AnonymizePolicy::all());
    let mut src2 = Cursor::new(b"payload");
    let mut dst_anon = Vec::new();
    let report_anon = graph.convert_with_options(
        &FormatId::new("meta"),
        &FormatId::new("meta"),
        &mut src2,
        &mut dst_anon,
        &options,
    )?;
    assert_eq!(report_anon.stripped_metadata_entries, 5);
    assert_eq!(dst_anon, b"payload|exif.orientation,icc.profile");
    Ok(())
}
