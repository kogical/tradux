//! Adobe Photoshop PSD decoder (decode-only, flattened composite).
//!
//! Clean-room implementation based on the Adobe Photoshop File Formats
//! Specification:
//! <https://www.adobe.com/devnet-apps/photoshop/fileformatashtml/>.

#[cfg(feature = "psd-decode")]
use tradux_core::Decoder;
#[cfg(feature = "psd-decode")]
use tradux_core::Error;
#[cfg(feature = "psd-decode")]
use tradux_core::FormatId;
#[cfg(feature = "psd-decode")]
use tradux_core::FormatInfo;
#[cfg(feature = "psd-decode")]
use tradux_core::Image;
#[cfg(feature = "psd-decode")]
use tradux_core::Media;
#[cfg(feature = "psd-decode")]
use tradux_core::Medium;
#[cfg(feature = "psd-decode")]
use tradux_core::ReadSeek;
#[cfg(feature = "psd-decode")]
use tradux_core::Result;

/// Static format descriptor for Adobe Photoshop PSD.
#[cfg(feature = "psd-decode")]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("psd"),
    name: "PSD",
    medium: Medium::Image,
    extensions: &["psd"],
    mime_types: &["image/vnd.adobe.photoshop"],
    lossless: true,
};

/// Adobe Photoshop PSD decoder (decode-only; extracts flattened RGBA8 composite).
#[cfg(feature = "psd-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PsdDecoder;

#[cfg(feature = "psd-decode")]
impl Decoder for PsdDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let psd =
            psd::Psd::from_bytes(&bytes).map_err(|err| Error::decode("psd", err.to_string()))?;
        let width = psd.width();
        let height = psd.height();
        let rgba = psd.rgba();
        let image = Image::from_rgba8(width, height, rgba);
        Ok(Media::image(image))
    }
}
