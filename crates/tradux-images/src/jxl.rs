//! JPEG XL (JXL) decoder (decode-only).
//!
//! Clean-room implementation based on ISO/IEC 18181-1 (JPEG XL Image Coding System):
//! <https://jpeg.org/jpegxl/>.

#[cfg(feature = "jxl-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "jxl-decode")]
use tradux_core::Decoder;
#[cfg(feature = "jxl-decode")]
use tradux_core::Error;
#[cfg(feature = "jxl-decode")]
use tradux_core::FormatId;
#[cfg(feature = "jxl-decode")]
use tradux_core::FormatInfo;
#[cfg(feature = "jxl-decode")]
use tradux_core::Image;
#[cfg(feature = "jxl-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "jxl-decode")]
use tradux_core::Media;
#[cfg(feature = "jxl-decode")]
use tradux_core::Medium;
#[cfg(feature = "jxl-decode")]
use tradux_core::PixelData;
#[cfg(feature = "jxl-decode")]
use tradux_core::ReadSeek;
#[cfg(feature = "jxl-decode")]
use tradux_core::Result;

#[cfg(feature = "jxl-decode")]
use crate::util;

/// Static format descriptor for JPEG XL.
#[cfg(feature = "jxl-decode")]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("jxl"),
    name: "JPEG XL",
    medium: Medium::Image,
    extensions: &["jxl"],
    mime_types: &["image/jxl"],
    lossless: true,
};

/// JPEG XL image decoder (decode-only, produces 32-bit float samples).
#[cfg(feature = "jxl-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct JxlDecoder;

#[cfg(feature = "jxl-decode")]
impl Decoder for JxlDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let jxl = jxl_oxide::JxlImage::builder()
            .read(src)
            .map_err(|err| Error::decode("jxl", err.to_string()))?;
        let header_channels = jxl
            .image_header()
            .metadata
            .ec_info
            .len()
            .saturating_add(3)
            .max(1);
        let bytes_per_pixel = header_channels.saturating_mul(4);
        util::check_decode_bytes(
            "jxl",
            jxl.width() as usize,
            jxl.height() as usize,
            bytes_per_pixel,
        )?;
        let render = jxl
            .render_frame(0)
            .map_err(|err| Error::decode("jxl", err.to_string()))?;
        let fb = render.image_all_channels();
        let width = u32::try_from(fb.width())
            .map_err(|_| Error::decode("jxl", "image width exceeds u32::MAX"))?;
        let height = u32::try_from(fb.height())
            .map_err(|_| Error::decode("jxl", "image height exceeds u32::MAX"))?;
        let channels = fb.channels();
        let buf = fb.buf();

        let (layout, pixels) = match channels {
            1 => (ChannelLayout::Gray, buf.to_vec()),
            2 => (ChannelLayout::GrayAlpha, buf.to_vec()),
            3 => (ChannelLayout::Rgb, buf.to_vec()),
            4 => (ChannelLayout::Rgba, buf.to_vec()),
            n if n > 4 => {
                let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
                for px in buf.chunks_exact(n) {
                    rgba.extend_from_slice(&px[..4]);
                }
                (ChannelLayout::Rgba, rgba)
            }
            _ => {
                return Err(Error::decode("jxl", "JXL frame has zero channels"));
            }
        };

        let image = Image::from_frame(
            ImageFrame::new(width, height, PixelData::F32(pixels)),
            layout,
        );
        Ok(Media::image(image))
    }
}
