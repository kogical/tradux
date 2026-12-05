//! SVG (Scalable Vector Graphics) rasterising decoder (decode-only).
//!
//! Clean-room implementation based on the W3C SVG 1.1 / SVG 2 specifications:
//! <https://www.w3.org/TR/SVG2/>.

#[cfg(feature = "svg-decode")]
use tradux_core::Cost;
#[cfg(feature = "svg-decode")]
use tradux_core::Decoder;
#[cfg(feature = "svg-decode")]
use tradux_core::Error;
#[cfg(feature = "svg-decode")]
use tradux_core::FormatId;
#[cfg(feature = "svg-decode")]
use tradux_core::FormatInfo;
#[cfg(feature = "svg-decode")]
use tradux_core::Image;
#[cfg(feature = "svg-decode")]
use tradux_core::Media;
#[cfg(feature = "svg-decode")]
use tradux_core::Medium;
#[cfg(feature = "svg-decode")]
use tradux_core::ReadSeek;
#[cfg(feature = "svg-decode")]
use tradux_core::Result;

#[cfg(feature = "svg-decode")]
use crate::util;

/// Static format descriptor for SVG.
#[cfg(feature = "svg-decode")]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("svg"),
    name: "SVG",
    medium: Medium::Image,
    extensions: &["svg", "svgz"],
    mime_types: &["image/svg+xml"],
    lossless: false,
};

/// SVG vector-to-raster decoder (decode-only, rasterises via `resvg` + `tiny-skia`).
#[cfg(feature = "svg-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct SvgDecoder;

#[cfg(feature = "svg-decode")]
impl Decoder for SvgDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn cost(&self) -> Cost {
        Cost::LOSSY
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let options = usvg::Options::default();
        let tree = usvg::Tree::from_data(&bytes, &options)
            .map_err(|err| Error::decode("svg", err.to_string()))?;

        let size = tree.size().to_int_size();
        let width = size.width();
        let height = size.height();
        util::check_decode_bytes("svg", width as usize, height as usize, 4)?;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| Error::decode("svg", "SVG dimensions are zero or too large"))?;

        resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());

        // Convert premultiplied RGBA from tiny-skia to straight RGBA8.
        let src_data = pixmap.data();
        let mut straight = Vec::with_capacity(src_data.len());
        for px in src_data.as_chunks::<4>().0 {
            let a = px[3];
            if a == 0 {
                straight.extend_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                straight.extend_from_slice(px);
            } else {
                let unpremul = |c: u8| -> u8 {
                    let val = (u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a);
                    u8::try_from(val.min(255)).unwrap_or(255)
                };
                straight.extend_from_slice(&[unpremul(px[0]), unpremul(px[1]), unpremul(px[2]), a]);
            }
        }

        let image = Image::from_rgba8(width, height, straight);
        Ok(Media::image(image))
    }
}
