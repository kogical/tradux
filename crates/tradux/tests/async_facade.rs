//! Async facade tests for `tradux`.

use std::io;

use tradux::DataValue;
use tradux::Decoder;
use tradux::Encoder;
use tradux::Error;
use tradux::FormatId;
use tradux::FormatInfo;
use tradux::Media;
use tradux::Medium;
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
    Ok(())
}
