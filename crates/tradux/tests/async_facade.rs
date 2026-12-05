//! Async facade tests for `tradux`.

use std::io;

use tradux::AnonymizePolicy;
use tradux::ConversionOptions;
use tradux::DataValue;
use tradux::Decoder;
use tradux::Encoder;
use tradux::Error;
use tradux::FormatId;
use tradux::FormatInfo;
use tradux::Media;
use tradux::Medium;
use tradux::MetadataCategory;
use tradux::ReadSeek;
use tradux::Registry;
use tradux::Result;
use tradux::Tradux;

#[derive(Debug)]
struct EchoCodec {
    info: FormatInfo,
}

impl Decoder for EchoCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut text = String::new();
        src.read_to_string(&mut text)?;
        Ok(Media::data(DataValue::String(text)))
    }
}

impl Encoder for EchoCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        match media {
            Media::Data {
                value: DataValue::String(s),
                ..
            } => {
                dst.write_all(s.to_uppercase().as_bytes())?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn async_convert_streams_bytes() -> Result<()> {
    let mut registry = Registry::new();
    let lower = FormatInfo {
        id: FormatId::new("lower"),
        name: "Lowercase Text",
        medium: Medium::Data,
        extensions: &["low"],
        mime_types: &["text/x-lower"],
        lossless: true,
    };
    let upper = FormatInfo {
        id: FormatId::new("upper"),
        name: "Uppercase Text",
        medium: Medium::Data,
        extensions: &["up"],
        mime_types: &["text/x-upper"],
        lossless: true,
    };

    registry.register_decoder(EchoCodec { info: lower });
    registry.register_encoder(EchoCodec { info: upper });

    let tradux = Tradux::with_registry(registry);
    let src: &[u8] = b"hello tradux";
    let mut dst = Vec::new();

    let report = tradux.convert("lower", "upper", src, &mut dst).await?;
    assert_eq!(dst, b"HELLO TRADUX");
    assert_eq!(report.attempts, 1);
    assert_eq!(report.stripped_metadata_entries, 0);
    Ok(())
}

#[derive(Debug)]
struct TaggedCodec {
    info: FormatInfo,
}

impl Decoder for TaggedCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut text = String::new();
        src.read_to_string(&mut text)?;
        let mut media = Media::data(DataValue::String(text));
        media
            .metadata_mut()
            .insert_text("author", MetadataCategory::Pii, "alice");
        media
            .metadata_mut()
            .insert_bytes("icc", MetadataCategory::ColorProfile, vec![1, 2]);
        Ok(media)
    }
}

impl Encoder for TaggedCodec {
    fn format(&self) -> &FormatInfo {
        &self.info
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        match media {
            Media::Data {
                value: DataValue::String(text),
                metadata,
            } => {
                write!(dst, "{text}:{}", metadata.len())?;
                Ok(())
            }
            other => Err(Error::IncompatibleMedium {
                expected: Medium::Data,
                actual: other.medium(),
            }),
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn async_convert_with_options_anonymizes_metadata() -> Result<()> {
    let info = FormatInfo {
        id: FormatId::new("tagged"),
        name: "Tagged",
        medium: Medium::Data,
        extensions: &["tag"],
        mime_types: &["text/x-tagged"],
        lossless: true,
    };
    let mut registry = Registry::new();
    registry.register_decoder(TaggedCodec { info: info.clone() });
    registry.register_encoder(TaggedCodec { info });

    let tradux = Tradux::with_registry(registry);
    let options = ConversionOptions::new().with_anonymize(AnonymizePolicy::pii());
    let src: &[u8] = b"doc";
    let mut dst = Vec::new();

    let report = tradux
        .convert_with_options("tagged", "tagged", src, &mut dst, &options)
        .await?;
    assert_eq!(dst, b"doc:1");
    assert_eq!(report.stripped_metadata_entries, 1);
    Ok(())
}
