//! DDS (`DirectDraw` Surface) decoder and encoder for uncompressed RGBA/RGB/BGRA/F32 textures.
//!
//! Clean-room implementation based on the Microsoft DDS file format specification:
//! <https://learn.microsoft.com/en-us/windows/win32/direct3ddds/dx-graphics-dds-pguide>.

#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
use tradux_core::Result;

#[cfg(feature = "dds-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "dds-decode")]
use tradux_core::ColorSpace;
#[cfg(feature = "dds-decode")]
use tradux_core::Decoder;
#[cfg(feature = "dds-decode")]
use tradux_core::Image;
#[cfg(feature = "dds-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "dds-decode")]
use tradux_core::PixelData;
#[cfg(feature = "dds-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "dds-encode")]
use std::io;
#[cfg(feature = "dds-encode")]
use tradux_core::Encoder;
#[cfg(feature = "dds-encode")]
use tradux_core::Lossiness;
#[cfg(feature = "dds-encode")]
use tradux_core::SampleType;

#[cfg(feature = "dds-encode")]
use crate::util;

/// Static format descriptor for DDS.
#[cfg(any(feature = "dds-decode", feature = "dds-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("dds"),
    name: "DDS",
    medium: Medium::Image,
    extensions: &["dds"],
    mime_types: &["image/vnd-ms.dds", "image/x-dds"],
    lossless: true,
};

/// DDS texture decoder (supports uncompressed RGBA8, BGRA8, BGRX8, RGB8, and RGBA32F).
#[cfg(feature = "dds-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct DdsDecoder;

#[cfg(feature = "dds-decode")]
impl Decoder for DdsDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let dds = ddsfile::Dds::read(src).map_err(|err| Error::decode("dds", err.to_string()))?;
        let width = dds.get_width();
        let height = dds.get_height();
        let pixel_count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| Error::decode("dds", "image dimensions overflow usize"))?;
        let raw = dds
            .get_data(0)
            .map_err(|err| Error::decode("dds", err.to_string()))?;

        if let Some(dxgi) = dds.get_dxgi_format() {
            return decode_dxgi(dxgi, width, height, pixel_count, raw);
        }
        if let Some(d3d) = dds.get_d3d_format() {
            return decode_d3d(d3d, width, height, pixel_count, raw);
        }

        Err(Error::decode(
            "dds",
            "unsupported or unrecognised DDS pixel format",
        ))
    }
}

#[cfg(feature = "dds-decode")]
fn decode_dxgi(
    dxgi: ddsfile::DxgiFormat,
    width: u32,
    height: u32,
    pixel_count: usize,
    raw: &[u8],
) -> Result<Media> {
    match dxgi {
        ddsfile::DxgiFormat::R8G8B8A8_UNorm | ddsfile::DxgiFormat::R8G8B8A8_UNorm_sRGB => {
            let needed = pixel_count
                .checked_mul(4)
                .ok_or_else(|| Error::decode("dds", "RGBA8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated RGBA8 DDS payload"));
            }
            let image = Image::from_rgba8(width, height, raw[..needed].to_vec());
            Ok(Media::image(image))
        }
        ddsfile::DxgiFormat::B8G8R8A8_UNorm | ddsfile::DxgiFormat::B8G8R8A8_UNorm_sRGB => {
            let needed = pixel_count
                .checked_mul(4)
                .ok_or_else(|| Error::decode("dds", "BGRA8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated BGRA8 DDS payload"));
            }
            let mut rgba = Vec::with_capacity(needed);
            for px in raw[..needed].as_chunks::<4>().0 {
                rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
            let image = Image::from_rgba8(width, height, rgba);
            Ok(Media::image(image))
        }
        ddsfile::DxgiFormat::B8G8R8X8_UNorm | ddsfile::DxgiFormat::B8G8R8X8_UNorm_sRGB => {
            let needed = pixel_count
                .checked_mul(4)
                .ok_or_else(|| Error::decode("dds", "BGRX8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated BGRX8 DDS payload"));
            }
            let mut rgb = Vec::with_capacity(pixel_count * 3);
            for px in raw[..needed].as_chunks::<4>().0 {
                rgb.extend_from_slice(&[px[2], px[1], px[0]]);
            }
            let image = Image::from_rgb8(width, height, rgb);
            Ok(Media::image(image))
        }
        ddsfile::DxgiFormat::R32G32B32A32_Float => {
            let needed = pixel_count
                .checked_mul(16)
                .ok_or_else(|| Error::decode("dds", "RGBA32F byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated RGBA32F DDS payload"));
            }
            let mut floats = Vec::with_capacity(pixel_count * 4);
            for &chunk in raw[..needed].as_chunks::<4>().0 {
                floats.push(f32::from_le_bytes(chunk));
            }
            let mut image = Image::from_frame(
                ImageFrame::new(width, height, PixelData::F32(floats)),
                ChannelLayout::Rgba,
            );
            image.color_space = ColorSpace::LinearSrgb;
            Ok(Media::image(image))
        }
        other => Err(Error::decode(
            "dds",
            format!("unsupported DXGI format: {other:?}"),
        )),
    }
}

#[cfg(feature = "dds-decode")]
fn decode_d3d(
    d3d: ddsfile::D3DFormat,
    width: u32,
    height: u32,
    pixel_count: usize,
    raw: &[u8],
) -> Result<Media> {
    match d3d {
        ddsfile::D3DFormat::A8B8G8R8 => {
            let needed = pixel_count
                .checked_mul(4)
                .ok_or_else(|| Error::decode("dds", "A8B8G8R8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated A8B8G8R8 DDS payload"));
            }
            let image = Image::from_rgba8(width, height, raw[..needed].to_vec());
            Ok(Media::image(image))
        }
        ddsfile::D3DFormat::A8R8G8B8 => {
            let needed = pixel_count
                .checked_mul(4)
                .ok_or_else(|| Error::decode("dds", "A8R8G8B8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated A8R8G8B8 DDS payload"));
            }
            let mut rgba = Vec::with_capacity(needed);
            for px in raw[..needed].as_chunks::<4>().0 {
                rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
            let image = Image::from_rgba8(width, height, rgba);
            Ok(Media::image(image))
        }
        ddsfile::D3DFormat::R8G8B8 => {
            let needed = pixel_count
                .checked_mul(3)
                .ok_or_else(|| Error::decode("dds", "R8G8B8 byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated R8G8B8 DDS payload"));
            }
            let mut rgb = Vec::with_capacity(needed);
            for px in raw[..needed].as_chunks::<3>().0 {
                rgb.extend_from_slice(&[px[2], px[1], px[0]]);
            }
            let image = Image::from_rgb8(width, height, rgb);
            Ok(Media::image(image))
        }
        ddsfile::D3DFormat::A32B32G32R32F => {
            let needed = pixel_count
                .checked_mul(16)
                .ok_or_else(|| Error::decode("dds", "A32B32G32R32F byte size overflows usize"))?;
            if raw.len() < needed {
                return Err(Error::decode("dds", "truncated A32B32G32R32F DDS payload"));
            }
            let mut floats = Vec::with_capacity(pixel_count * 4);
            for &chunk in raw[..needed].as_chunks::<4>().0 {
                floats.push(f32::from_le_bytes(chunk));
            }
            let image = Image::from_rgba32f(width, height, floats);
            Ok(Media::image(image))
        }
        other => Err(Error::decode(
            "dds",
            format!("unsupported D3D format: {other:?}"),
        )),
    }
}

/// DDS texture encoder (writes uncompressed DXGI `R8G8B8A8_UNorm` or `R32G32B32A32_Float`).
#[cfg(feature = "dds-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct DdsEncoder;

#[cfg(feature = "dds-encode")]
impl Encoder for DdsEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: true,
                u16_samples: false,
                f32_samples: true,
                gray: false,
                gray_alpha: false,
                rgb: false,
                rgba: true,
                animation: false,
                srgb: true,
                linear_srgb: true,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "dds")?;

        let (dxgi_format, payload) = if image.sample_type == SampleType::F32 {
            let floats = frame.to_rgba32f(image.layout);
            let mut bytes = Vec::with_capacity(floats.len() * 4);
            for f in floats {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
            (ddsfile::DxgiFormat::R32G32B32A32_Float, bytes)
        } else {
            let rgba = frame.to_rgba8(image.layout);
            (ddsfile::DxgiFormat::R8G8B8A8_UNorm, rgba)
        };

        let mut dds = ddsfile::Dds::new_dxgi(ddsfile::NewDxgiParams {
            height: frame.height,
            width: frame.width,
            depth: None,
            format: dxgi_format,
            mipmap_levels: Some(1),
            array_layers: None,
            caps2: None,
            is_cubemap: false,
            resource_dimension: ddsfile::D3D10ResourceDimension::Texture2D,
            alpha_mode: ddsfile::AlphaMode::Straight,
        })
        .map_err(|err| Error::encode("dds", err.to_string()))?;

        dds.data = payload;
        dds.write(&mut dst)
            .map_err(|err| Error::encode("dds", err.to_string()))?;
        Ok(())
    }
}
