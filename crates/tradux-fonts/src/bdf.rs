//! Adobe Glyph Bitmap Distribution Format (`.bdf`, version 2.1) decoder and encoder.
//!
//! Clean-room implementation based on the public Adobe BDF 2.1 specification:
//! - Adobe Technical Note #5005 (BDF 2.1): <https://adobe-type-tools.github.io/font-tech-notes/pdfs/5005.BDF_Spec.pdf>

#[cfg(feature = "bdf-encode")]
use std::io::Write;

#[cfg(feature = "bdf-encode")]
use tradux_core::Cost;
#[cfg(feature = "bdf-decode")]
use tradux_core::Decoder;
#[cfg(feature = "bdf-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "bdf-decode", feature = "bdf-encode"))]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "bdf-encode")]
use tradux_core::Lossiness;
#[cfg(any(feature = "bdf-decode", feature = "bdf-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "bdf-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "bdf-decode", feature = "bdf-encode"))]
use tradux_core::Result;

/// Static format descriptor for Adobe BDF (`bdf`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("bdf"),
    name: "Adobe BDF",
    medium: Medium::Font,
    extensions: &["bdf"],
    mime_types: &["application/x-font-bdf", "font/bdf"],
    lossless: false,
};

/// Decodes Adobe BDF 2.1 bitmap fonts (`.bdf`) into [`Media::Font`].
///
/// Synthesises a valid minimal TrueType SFNT payload from the parsed BDF metadata,
/// glyph metrics, and bitmap contours so the resulting [`tradux_core::Font`] can be
/// encoded into any SFNT-based format (`ttf`, `otf`, `woff`, `woff2`) as well as
/// back into `bdf`.
#[cfg(feature = "bdf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BdfDecoder;

#[cfg(feature = "bdf-decode")]
impl Decoder for BdfDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|err| Error::decode("bdf", format!("BDF input is not valid UTF-8: {err}")))?;
        let font = decode_bdf(text)?;
        Ok(Media::font(font))
    }
}

/// Encodes [`Media::Font`] into Adobe BDF 2.1 text format (`.bdf`).
///
/// Converting an outline font (TTF/OTF/WOFF/WOFF2) to BDF is inherently lossy:
/// vector outlines, hinting, kerning, and OpenType layout tables are not preserved.
#[cfg(feature = "bdf-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BdfEncoder;

#[cfg(feature = "bdf-encode")]
impl Encoder for BdfEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            Cost::LOSSY,
            vec!["BDF is a bitmap-only format; SFNT vector outlines and OpenType tables are lost"],
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let Media::Font { font, .. } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Font,
                actual: media.medium(),
            });
        };
        let bdf_text = encode_bdf(font)?;
        dst.write_all(bdf_text.as_bytes())?;
        Ok(())
    }
}

#[cfg(feature = "bdf-decode")]
const MAX_BDF_GLYPHS: usize = 65_534;
#[cfg(feature = "bdf-decode")]
const MAX_BDF_DIM: u16 = 256;

#[cfg(feature = "bdf-decode")]
#[derive(Debug)]
struct ParsedBdfGlyph {
    encoding: Option<u16>,
    dwidth_x: i16,
    bbx_w: u16,
    bbx_h: u16,
    bbx_xoff: i16,
    bbx_yoff: i16,
    bitmap_rows: Vec<Vec<u8>>,
}

#[cfg(feature = "bdf-decode")]
#[derive(Debug)]
struct ParsedBdfFont {
    font_name: Option<String>,
    family_prop: Option<String>,
    weight_prop: Option<String>,
    point_size: u16,
    fbb_w: u16,
    fbb_h: u16,
    fbb_yoff: i16,
    font_ascent: Option<i16>,
    font_descent: Option<i16>,
    glyphs: Vec<ParsedBdfGlyph>,
}

#[cfg(feature = "bdf-decode")]
fn parse_bdf_document(text: &str) -> Result<ParsedBdfFont> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines
        .next()
        .ok_or_else(|| Error::decode("bdf", "empty BDF input"))?;
    if !first.starts_with("STARTFONT") {
        return Err(Error::decode("bdf", "missing STARTFONT header"));
    }

    let mut parsed = ParsedBdfFont {
        font_name: None,
        family_prop: None,
        weight_prop: None,
        point_size: 16,
        fbb_w: 8,
        fbb_h: 16,
        fbb_yoff: -2,
        font_ascent: None,
        font_descent: None,
        glyphs: Vec::new(),
    };
    let mut in_properties = false;
    let mut saw_endfont = false;

    while let Some(line) = lines.next() {
        if line == "ENDFONT" {
            saw_endfont = true;
            break;
        }
        if line.starts_with("COMMENT") {
            continue;
        }
        if line.starts_with("STARTPROPERTIES") {
            in_properties = true;
            continue;
        }
        if line == "ENDPROPERTIES" {
            in_properties = false;
            continue;
        }
        if in_properties {
            if let Some(val) = line.strip_prefix("FAMILY_NAME ") {
                parsed.family_prop = Some(unquote_bdf(val));
            } else if let Some(val) = line.strip_prefix("WEIGHT_NAME ") {
                parsed.weight_prop = Some(unquote_bdf(val));
            } else if let Some(val) = line.strip_prefix("FONT_ASCENT ") {
                parsed.font_ascent = val.trim().parse::<i16>().ok();
            } else if let Some(val) = line.strip_prefix("FONT_DESCENT ") {
                parsed.font_descent = val.trim().parse::<i16>().ok();
            }
            continue;
        }

        if let Some(val) = line.strip_prefix("FONT ") {
            parsed.font_name = Some(val.trim().to_owned());
        } else if let Some(val) = line.strip_prefix("SIZE ") {
            if let Some(pt_str) = val.split_whitespace().next()
                && let Ok(pt) = pt_str.parse::<u16>()
                && pt > 0
            {
                parsed.point_size = pt.min(MAX_BDF_DIM);
            }
        } else if let Some(val) = line.strip_prefix("FONTBOUNDINGBOX ") {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if parts.len() == 4
                && let (Ok(w), Ok(h), Ok(yoff)) = (
                    parts[0].parse::<u16>(),
                    parts[1].parse::<u16>(),
                    parts[3].parse::<i16>(),
                )
            {
                parsed.fbb_w = w.clamp(1, MAX_BDF_DIM);
                parsed.fbb_h = h.clamp(1, MAX_BDF_DIM);
                parsed.fbb_yoff = yoff;
            }
        } else if line.starts_with("STARTCHAR") {
            if parsed.glyphs.len() >= MAX_BDF_GLYPHS {
                return Err(Error::decode("bdf", "BDF glyph count exceeds maximum"));
            }
            let glyph = parse_bdf_glyph(&mut lines, parsed.fbb_w, parsed.fbb_h, parsed.fbb_yoff)?;
            parsed.glyphs.push(glyph);
        }
    }

    if !saw_endfont {
        return Err(Error::decode("bdf", "missing ENDFONT terminator"));
    }
    Ok(parsed)
}

#[cfg(feature = "bdf-decode")]
fn bdf_glyph_to_sfnt_spec(
    glyph: &ParsedBdfGlyph,
    fbb_w: u16,
    scale: u16,
    scale_i16: i16,
) -> crate::sfnt::MinimalGlyphSpec {
    let mut rects = Vec::new();
    for (row_idx, row_bytes) in glyph.bitmap_rows.iter().enumerate() {
        let row_from_bottom = i32::from(glyph.bbx_h) - 1 - i32::try_from(row_idx).unwrap_or(0);
        let y0 = (i32::from(glyph.bbx_yoff) + row_from_bottom) * i32::from(scale);
        let y1 = y0 + i32::from(scale);
        let (Ok(y_min), Ok(y_max)) = (i16::try_from(y0), i16::try_from(y1)) else {
            continue;
        };

        let mut run_start: Option<u16> = None;
        for col in 0..glyph.bbx_w {
            let byte_idx = usize::from(col / 8);
            let bit_mask = 0x80u8 >> (col % 8);
            let is_set = row_bytes.get(byte_idx).is_some_and(|b| (b & bit_mask) != 0);
            match (run_start, is_set) {
                (None, true) => run_start = Some(col),
                (Some(start), false) => {
                    if let Some(rect) =
                        make_pixel_rect(start, col, glyph.bbx_xoff, scale, y_min, y_max)
                    {
                        rects.push(rect);
                    }
                    run_start = None;
                }
                _ => {}
            }
        }
        if let Some(start) = run_start
            && let Some(rect) =
                make_pixel_rect(start, glyph.bbx_w, glyph.bbx_xoff, scale, y_min, y_max)
        {
            rects.push(rect);
        }
    }

    let adv = u16::try_from(glyph.dwidth_x.max(0))
        .unwrap_or(fbb_w)
        .saturating_mul(scale);
    let lsb = glyph.bbx_xoff.saturating_mul(scale_i16);
    crate::sfnt::MinimalGlyphSpec {
        codepoint: glyph.encoding,
        advance_width: adv,
        lsb,
        rects,
    }
}

#[cfg(feature = "bdf-decode")]
fn decode_bdf(text: &str) -> Result<tradux_core::Font> {
    use crate::sfnt::MinimalGlyphSpec;
    use crate::sfnt::MinimalSfntSpec;
    use crate::sfnt::build_minimal_sfnt;

    let parsed = parse_bdf_document(text)?;

    let (xlfd_family, xlfd_weight) = parsed
        .font_name
        .as_deref()
        .map_or((None, None), parse_xlfd_family_weight);
    let family = parsed
        .family_prop
        .or(xlfd_family)
        .or(parsed.font_name)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "BDF".to_owned());
    let subfamily = parsed
        .weight_prop
        .or(xlfd_weight)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Regular".to_owned());

    let pixel_em = parsed.fbb_h.max(parsed.point_size).clamp(1, MAX_BDF_DIM);
    let scale = (1000u16 / pixel_em).max(1);
    let units_per_em = pixel_em.saturating_mul(scale).max(16);
    let scale_i16 = i16::try_from(scale).unwrap_or(64);
    let ascender = parsed
        .font_ascent
        .unwrap_or_else(|| {
            i16::try_from(parsed.fbb_h)
                .unwrap_or(16)
                .saturating_add(parsed.fbb_yoff)
        })
        .saturating_mul(scale_i16);
    let descender = parsed
        .font_descent
        .map_or(parsed.fbb_yoff.min(0), |d| -d.abs())
        .saturating_mul(scale_i16);

    let mut sfnt_glyphs = Vec::with_capacity(parsed.glyphs.len() + 1);
    sfnt_glyphs.push(MinimalGlyphSpec {
        codepoint: None,
        advance_width: parsed.fbb_w.saturating_mul(scale),
        lsb: 0,
        rects: Vec::new(),
    });
    for glyph in &parsed.glyphs {
        sfnt_glyphs.push(bdf_glyph_to_sfnt_spec(
            glyph,
            parsed.fbb_w,
            scale,
            scale_i16,
        ));
    }

    let glyph_count = u16::try_from(sfnt_glyphs.len()).unwrap_or(u16::MAX);
    let spec = MinimalSfntSpec {
        family: family.clone(),
        subfamily: subfamily.clone(),
        units_per_em,
        ascender,
        descender,
        glyphs: sfnt_glyphs,
    };
    let raw_sfnt = build_minimal_sfnt(&spec);

    let mut font = tradux_core::Font::new(raw_sfnt);
    font.family = Some(family);
    font.subfamily = Some(subfamily);
    font.units_per_em = Some(units_per_em);
    font.glyph_count = Some(glyph_count);
    Ok(font)
}

#[cfg(feature = "bdf-decode")]
fn make_pixel_rect(
    start_col: u16,
    end_col: u16,
    xoff: i16,
    scale: u16,
    y_min: i16,
    y_max: i16,
) -> Option<crate::sfnt::GlyphRect> {
    let x0 = (i32::from(xoff) + i32::from(start_col)) * i32::from(scale);
    let x1 = (i32::from(xoff) + i32::from(end_col)) * i32::from(scale);
    Some(crate::sfnt::GlyphRect {
        x_min: i16::try_from(x0).ok()?,
        y_min,
        x_max: i16::try_from(x1).ok()?,
        y_max,
    })
}

#[cfg(feature = "bdf-decode")]
fn parse_bdf_glyph<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    default_w: u16,
    default_h: u16,
    default_yoff: i16,
) -> Result<ParsedBdfGlyph> {
    let mut encoding: Option<u16> = None;
    let mut dwidth_x = i16::try_from(default_w).unwrap_or(8);
    let mut bbx_w = default_w;
    let mut bbx_h = default_h;
    let mut offset_x = 0i16;
    let mut offset_y = default_yoff;
    let mut bitmap_rows = Vec::new();
    let mut in_bitmap = false;

    for line in lines {
        if line == "ENDCHAR" {
            return Ok(ParsedBdfGlyph {
                encoding,
                dwidth_x,
                bbx_w,
                bbx_h,
                bbx_xoff: offset_x,
                bbx_yoff: offset_y,
                bitmap_rows,
            });
        }
        if in_bitmap {
            if bitmap_rows.len() < usize::from(bbx_h) {
                let row_bytes = decode_hex_row(line)?;
                bitmap_rows.push(row_bytes);
            }
            continue;
        }
        if line == "BITMAP" {
            in_bitmap = true;
            continue;
        }
        if let Some(val) = line.strip_prefix("ENCODING ") {
            let mut parts = val.split_whitespace();
            if let Some(first_code) = parts.next()
                && let Ok(code) = first_code.parse::<i32>()
            {
                if (0..0xFFFF).contains(&code) {
                    encoding = u16::try_from(code).ok();
                } else if code == -1
                    && let Some(alt_code) = parts.next()
                    && let Ok(alt) = alt_code.parse::<u16>()
                    && alt != 0xFFFF
                {
                    encoding = Some(alt);
                }
            }
        } else if let Some(val) = line.strip_prefix("DWIDTH ") {
            if let Some(dx_str) = val.split_whitespace().next()
                && let Ok(dx) = dx_str.parse::<i16>()
            {
                dwidth_x = dx;
            }
        } else if let Some(val) = line.strip_prefix("BBX ") {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if parts.len() == 4
                && let (Ok(w), Ok(h), Ok(xoff), Ok(yoff)) = (
                    parts[0].parse::<u16>(),
                    parts[1].parse::<u16>(),
                    parts[2].parse::<i16>(),
                    parts[3].parse::<i16>(),
                )
            {
                if w > MAX_BDF_DIM || h > MAX_BDF_DIM {
                    return Err(Error::decode("bdf", "glyph BBX exceeds maximum dimension"));
                }
                bbx_w = w;
                bbx_h = h;
                offset_x = xoff;
                offset_y = yoff;
            }
        }
    }

    Err(Error::decode("bdf", "unterminated STARTCHAR block"))
}

#[cfg(feature = "bdf-decode")]
fn decode_hex_row(hex: &str) -> Result<Vec<u8>> {
    let bytes = hex.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(Error::decode(
            "bdf",
            "BDF bitmap hex row has odd number of hex digits",
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])
            .ok_or_else(|| Error::decode("bdf", "invalid hex digit in BDF bitmap"))?;
        let lo = hex_nibble(pair[1])
            .ok_or_else(|| Error::decode("bdf", "invalid hex digit in BDF bitmap"))?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[cfg(feature = "bdf-decode")]
const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(feature = "bdf-decode")]
fn unquote_bdf(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.replace("\"\"", "\"")
    } else {
        trimmed.to_owned()
    }
}

#[cfg(feature = "bdf-decode")]
fn parse_xlfd_family_weight(font_name: &str) -> (Option<String>, Option<String>) {
    if !font_name.starts_with('-') {
        return (None, None);
    }
    let parts: Vec<&str> = font_name.split('-').collect();
    let family = parts
        .get(2)
        .copied()
        .filter(|s| !s.is_empty() && *s != "*")
        .map(str::to_owned);
    let weight = parts
        .get(3)
        .copied()
        .filter(|s| !s.is_empty() && *s != "*")
        .map(str::to_owned);
    (family, weight)
}

#[cfg(feature = "bdf-encode")]
fn collect_ascii_cmap(font_ref: &read_fonts::FontRef<'_>) -> Vec<(u16, u16)> {
    use read_fonts::TableProvider;
    use read_fonts::tables::cmap::CmapSubtable;

    let mut mappings = Vec::new();
    if let Ok(cmap) = font_ref.cmap() {
        for rec in cmap.encoding_records() {
            let Ok(subtable) = rec.subtable(cmap.offset_data()) else {
                continue;
            };
            if let CmapSubtable::Format4(f4) = subtable {
                for cp in 0x0020u16..=0x007Eu16 {
                    if let Some(gid) = f4.map_codepoint(u32::from(cp)) {
                        let gid_val = u16::try_from(gid.to_u32()).unwrap_or(0);
                        if gid_val > 0 {
                            mappings.push((cp, gid_val));
                        }
                    }
                }
                if !mappings.is_empty() {
                    break;
                }
            }
        }
    }
    mappings.sort_by_key(|(cp, _)| *cp);
    mappings.dedup_by_key(|(cp, _)| *cp);
    if mappings.is_empty() {
        mappings.push((0x0020, 0));
    }
    mappings
}

#[cfg(feature = "bdf-encode")]
fn read_glyph_bbox(
    font_ref: &read_fonts::FontRef<'_>,
    gid_u16: u16,
) -> Option<(i32, i32, i32, i32)> {
    use read_fonts::TableProvider;
    use read_fonts::types::Tag;

    let is_long = font_ref.head().ok()?.index_to_loc_format() != 0;
    let loc_bytes = font_ref
        .data_for_tag(Tag::from_be_bytes(0x6C6F_6361_u32.to_be_bytes()))?
        .as_bytes();
    let glyf_bytes = font_ref.data_for_tag(Tag::new(b"glyf"))?.as_bytes();
    let idx = usize::from(gid_u16);
    let (start, end) = if is_long {
        let off = idx.checked_mul(4)?;
        let s = usize::try_from(u32::from_be_bytes(
            loc_bytes.get(off..off + 4)?.try_into().ok()?,
        ))
        .ok()?;
        let e = usize::try_from(u32::from_be_bytes(
            loc_bytes.get(off + 4..off + 8)?.try_into().ok()?,
        ))
        .ok()?;
        (s, e)
    } else {
        let off = idx.checked_mul(2)?;
        let s = usize::from(u16::from_be_bytes(
            loc_bytes.get(off..off + 2)?.try_into().ok()?,
        )) * 2;
        let e = usize::from(u16::from_be_bytes(
            loc_bytes.get(off + 2..off + 4)?.try_into().ok()?,
        )) * 2;
        (s, e)
    };
    if end <= start || start + 10 > glyf_bytes.len() {
        return None;
    }
    let header = &glyf_bytes[start..start + 10];
    let xmin = i32::from(i16::from_be_bytes([header[2], header[3]]));
    let ymin = i32::from(i16::from_be_bytes([header[4], header[5]]));
    let xmax = i32::from(i16::from_be_bytes([header[6], header[7]]));
    let ymax = i32::from(i16::from_be_bytes([header[8], header[9]]));
    Some((xmin, ymin, xmax, ymax))
}

#[cfg(feature = "bdf-encode")]
fn write_bdf_glyph(
    out: &mut String,
    font_ref: &read_fonts::FontRef<'_>,
    cp: u16,
    gid_u16: u16,
    units_per_em: i32,
    pixel_size: i32,
) {
    use std::fmt::Write as _;

    use read_fonts::TableProvider;
    use read_fonts::types::GlyphId;

    let gid = GlyphId::from(gid_u16);
    let adv_units = font_ref
        .hmtx()
        .ok()
        .and_then(|h| h.advance(gid))
        .map_or(units_per_em / 2, i32::from);
    let dwidth = ((adv_units * pixel_size + units_per_em / 2) / units_per_em).clamp(1, 64);
    let swidth = (adv_units * 1000) / units_per_em;

    let mut glyph_box: Option<(i32, i32, i32, i32)> = None;
    if let Some((xmin, ymin, xmax, ymax)) = read_glyph_bbox(font_ref, gid_u16)
        && xmax > xmin
        && ymax > ymin
    {
        let bx0 = (xmin * pixel_size) / units_per_em;
        let by0 = (ymin * pixel_size) / units_per_em;
        let bx1 = ((xmax * pixel_size + units_per_em - 1) / units_per_em).max(bx0 + 1);
        let by1 = ((ymax * pixel_size + units_per_em - 1) / units_per_em).max(by0 + 1);
        glyph_box = Some((bx0, by0, (bx1 - bx0).clamp(1, 64), (by1 - by0).clamp(1, 64)));
    }

    let _ = writeln!(out, "STARTCHAR U+{cp:04X}");
    let _ = writeln!(out, "ENCODING {cp}");
    let _ = writeln!(out, "SWIDTH {swidth} 0");
    let _ = writeln!(out, "DWIDTH {dwidth} 0");

    if let Some((bx, by, bw, bh)) = glyph_box {
        let _ = writeln!(out, "BBX {bw} {bh} {bx} {by}");
        let _ = writeln!(out, "BITMAP");
        let row_bytes = usize::try_from((bw + 7) / 8).unwrap_or(1);
        let mut row = vec![0u8; row_bytes];
        for col in 0..usize::try_from(bw).unwrap_or(0) {
            row[col / 8] |= 0x80u8 >> (col % 8);
        }
        for _ in 0..bh {
            for b in &row {
                let _ = write!(out, "{b:02X}");
            }
            out.push('\n');
        }
    } else {
        let _ = writeln!(out, "BBX 0 0 0 0");
        let _ = writeln!(out, "BITMAP");
    }
    let _ = writeln!(out, "ENDCHAR");
}

#[cfg(feature = "bdf-encode")]
fn encode_bdf(font: &tradux_core::Font) -> Result<String> {
    use std::fmt::Write as _;

    use read_fonts::FontRef;
    use read_fonts::TableProvider;

    let font_ref = FontRef::new(&font.raw_sfnt)
        .map_err(|err| Error::encode("bdf", format!("invalid SFNT in Font.raw_sfnt: {err}")))?;

    let head = font_ref
        .head()
        .map_err(|err| Error::encode("bdf", format!("missing SFNT `head` table: {err}")))?;
    let units_per_em = i32::from(head.units_per_em().max(1));

    let (ascender, descender) = font_ref.hhea().map_or_else(
        |_| ((units_per_em * 4) / 5, -(units_per_em / 5)),
        |h| {
            (
                i32::from(h.ascender().to_i16()),
                i32::from(h.descender().to_i16()),
            )
        },
    );

    let pixel_size: i32 = 16;
    let px_ascent =
        ((ascender * pixel_size + units_per_em / 2) / units_per_em).clamp(1, pixel_size);
    let px_descent =
        ((-descender.min(0) * pixel_size + units_per_em / 2) / units_per_em).clamp(0, pixel_size);
    let cell_h = (px_ascent + px_descent).max(1);
    let cell_w = (pixel_size / 2).max(1);

    let family = font
        .family
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Tradux");
    let subfamily = font
        .subfamily
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Regular");

    let mappings = collect_ascii_cmap(&font_ref);

    let mut out = String::new();
    let _ = writeln!(out, "STARTFONT 2.1");
    let _ = writeln!(
        out,
        "FONT -Tradux-{}-{}-R-Normal--{pixel_size}-{}-75-75-C-{}-ISO10646-1",
        sanitize_xlfd(family),
        sanitize_xlfd(subfamily),
        pixel_size * 10,
        cell_w * 10,
    );
    let _ = writeln!(out, "SIZE {pixel_size} 75 75");
    let _ = writeln!(out, "FONTBOUNDINGBOX {cell_w} {cell_h} 0 {}", -px_descent);
    let _ = writeln!(out, "STARTPROPERTIES 4");
    let _ = writeln!(out, "FAMILY_NAME \"{}\"", escape_bdf(family));
    let _ = writeln!(out, "WEIGHT_NAME \"{}\"", escape_bdf(subfamily));
    let _ = writeln!(out, "FONT_ASCENT {px_ascent}");
    let _ = writeln!(out, "FONT_DESCENT {px_descent}");
    let _ = writeln!(out, "ENDPROPERTIES");
    let _ = writeln!(out, "CHARS {}", mappings.len());

    for (cp, gid_u16) in mappings {
        write_bdf_glyph(&mut out, &font_ref, cp, gid_u16, units_per_em, pixel_size);
    }

    let _ = writeln!(out, "ENDFONT");
    Ok(out)
}

#[cfg(feature = "bdf-encode")]
fn sanitize_xlfd(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if cleaned.is_empty() {
        "Tradux".to_owned()
    } else {
        cleaned
    }
}

#[cfg(feature = "bdf-encode")]
fn escape_bdf(s: &str) -> String {
    s.replace('"', "\"\"").replace(['\r', '\n'], " ")
}
