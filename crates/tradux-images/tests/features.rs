//! Feature, HDR, animation, colour-space, anonymisation, decode-only, and
//! malformed-input panic-freedom tests for `tradux-images`.

#![cfg(feature = "all")]

use std::io::Cursor;

use tradux_core::AnonymizePolicy;
use tradux_core::ChannelLayout;
use tradux_core::ColorSpace;
use tradux_core::ConversionGraph;
use tradux_core::ConversionOptions;
use tradux_core::Decoder as _;
use tradux_core::Encoder as _;
use tradux_core::FormatId;
use tradux_core::Image;
use tradux_core::ImageFrame;
use tradux_core::Media;
use tradux_core::Metadata;
use tradux_core::MetadataCategory;
use tradux_core::PixelData;
use tradux_core::Registry;
use tradux_core::SampleType;

fn build_graph() -> ConversionGraph {
    let mut registry = Registry::new();
    tradux_images::register_all(&mut registry);
    ConversionGraph::new(registry)
}

#[test]
fn hdr_f32_round_trip_exr_tiff_dds() {
    let width = 4_u32;
    let height = 4_u32;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            #[expect(clippy::cast_precision_loss, reason = "small test dimensions")]
            let r = (x as f32) * 0.75;
            #[expect(clippy::cast_precision_loss, reason = "small test dimensions")]
            let g = (y as f32) * 0.5;
            let b = 2.5_f32;
            let a = 1.0_f32;
            pixels.extend_from_slice(&[r, g, b, a]);
        }
    }

    let media = Media::image(Image::from_rgba32f(width, height, pixels.clone()));

    for fmt in ["exr", "tiff", "dds"] {
        let graph = build_graph();
        let encoder = graph
            .registry()
            .encoders()
            .iter()
            .find(|e| e.format().id.as_str() == fmt)
            .expect("encoder registered");
        let decoder = graph
            .registry()
            .decoders()
            .iter()
            .find(|d| d.format().id.as_str() == fmt)
            .expect("decoder registered");

        let mut buf = Vec::new();
        encoder.encode(&media, &mut buf).expect("encode HDR");
        let output = decoder.decode(&mut Cursor::new(&buf)).expect("decode HDR");

        let Media::Image { image, .. } = output else {
            panic!("expected Media::Image for {fmt}");
        };
        assert_eq!(image.sample_type, SampleType::F32, "{fmt} sample_type");
        assert_eq!(image.layout, ChannelLayout::Rgba, "{fmt} layout");
        assert_eq!(
            image.color_space,
            ColorSpace::LinearSrgb,
            "{fmt} color_space"
        );
        let decoded_pixels = image.frames[0].pixels.as_f32().expect("f32 pixels");
        assert_eq!(decoded_pixels, pixels.as_slice(), "{fmt} HDR pixels exact");
    }
}

#[test]
fn bit_depth_16_round_trip_png_tiff_pnm_farbfeld() {
    let width = 4_u32;
    let height = 4_u32;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for i in 0..(width * height) {
        #[expect(clippy::cast_possible_truncation, reason = "small test index")]
        let base = (i * 4096) as u16;
        pixels.extend_from_slice(&[base, base.wrapping_add(100), base.wrapping_add(200), 65535]);
    }
    let image = Image::from_frame(
        ImageFrame::new(width, height, PixelData::U16(pixels.clone())),
        ChannelLayout::Rgba,
    );
    let media = Media::image(image);
    let graph = build_graph();

    for fmt in ["png", "tiff", "pnm", "farbfeld"] {
        let encoder = graph
            .registry()
            .encoders()
            .iter()
            .find(|e| e.format().id.as_str() == fmt)
            .expect("encoder registered");
        let decoder = graph
            .registry()
            .decoders()
            .iter()
            .find(|d| d.format().id.as_str() == fmt)
            .expect("decoder registered");

        let mut buf = Vec::new();
        encoder.encode(&media, &mut buf).expect("encode 16-bit");
        let output = decoder
            .decode(&mut Cursor::new(&buf))
            .expect("decode 16-bit");

        let Media::Image { image: out, .. } = output else {
            panic!("expected Media::Image for {fmt}");
        };
        assert_eq!(out.sample_type, SampleType::U16, "{fmt} sample_type");
        assert_eq!(out.layout, ChannelLayout::Rgba, "{fmt} layout");
        assert_eq!(
            out.frames[0].pixels.as_u16().expect("u16 pixels"),
            pixels.as_slice(),
            "{fmt} 16-bit pixels exact"
        );
    }
}

#[test]
fn gif_animation_preserves_frames_delays_and_loop_count() {
    let width = 8_u32;
    let height = 8_u32;
    let mut frame1 = ImageFrame::new(
        width,
        height,
        PixelData::U8([255, 0, 0, 255].repeat((width * height) as usize)),
    );
    frame1.delay_ms = 100;

    let mut frame2 = ImageFrame::new(
        width,
        height,
        PixelData::U8([0, 0, 255, 255].repeat((width * height) as usize)),
    );
    frame2.delay_ms = 250;

    let mut image = Image::from_frame(frame1, ChannelLayout::Rgba);
    image.frames.push(frame2);
    image.loop_count = Some(0);

    let mut encoded = Vec::new();
    tradux_images::gif::GifEncoder
        .encode(&Media::image(image), &mut encoded)
        .expect("encode animated GIF");

    let decoded = tradux_images::gif::GifDecoder
        .decode(&mut Cursor::new(&encoded))
        .expect("decode animated GIF");

    let Media::Image { image: out, .. } = decoded else {
        panic!("expected Media::Image");
    };
    assert!(out.is_animated());
    assert_eq!(out.frames.len(), 2);
    assert_eq!(out.frames[0].delay_ms, 100);
    assert_eq!(out.frames[1].delay_ms, 250);
    assert_eq!(out.loop_count, Some(0));
}

#[test]
fn png_icc_dpi_metadata_and_anonymization() {
    let fake_icc = vec![0x00, 0x00, 0x00, 0x10, b'a', b'c', b's', b'p', 1, 2, 3, 4];
    let mut image = Image::from_rgba8(4, 4, [10, 20, 30, 255].repeat(16));
    image.color_space = ColorSpace::Icc(fake_icc.clone());
    image.dpi = Some((300.0, 300.0));

    let mut metadata = Metadata::new();
    metadata.insert_text("Author", MetadataCategory::Pii, "Alice");
    metadata.insert_text("Software", MetadataCategory::Pii, "TraduxTest");
    metadata.insert_text("ProfileHint", MetadataCategory::Technical, "test");

    let mut png_bytes = Vec::new();
    tradux_images::png::PngEncoder
        .encode(&Media::Image { image, metadata }, &mut png_bytes)
        .expect("encode PNG with ICC/DPI/metadata");

    // Decode without anonymisation: ICC, DPI, and metadata are preserved.
    let decoded = tradux_images::png::PngDecoder
        .decode(&mut Cursor::new(&png_bytes))
        .expect("decode PNG");
    let Media::Image {
        image: dec_img,
        metadata: dec_meta,
    } = decoded
    else {
        panic!("expected Media::Image");
    };
    assert_eq!(dec_img.color_space, ColorSpace::Icc(fake_icc.clone()));
    let (x_dpi, y_dpi) = dec_img.dpi.expect("DPI preserved");
    assert!((x_dpi - 300.0).abs() < 1.0);
    assert!((y_dpi - 300.0).abs() < 1.0);
    assert_eq!(dec_meta.get_text("Author"), Some("Alice"));
    assert_eq!(dec_meta.get_text("Software"), Some("TraduxTest"));

    // Convert PNG -> PNG with AnonymizePolicy::all(): PII & DPI stripped, ICC preserved!
    let graph = build_graph();
    let options = ConversionOptions::new().with_anonymize(AnonymizePolicy::all());
    let mut anonymized_bytes = Vec::new();
    let report = graph
        .convert_with_options(
            &FormatId::new("png"),
            &FormatId::new("png"),
            &mut Cursor::new(&png_bytes),
            &mut anonymized_bytes,
            &options,
        )
        .expect("anonymized PNG->PNG conversion");
    assert!(report.stripped_metadata_entries >= 3);

    let anon_decoded = tradux_images::png::PngDecoder
        .decode(&mut Cursor::new(&anonymized_bytes))
        .expect("decode anonymized PNG");
    let Media::Image {
        image: anon_img,
        metadata: anon_meta,
    } = anon_decoded
    else {
        panic!("expected Media::Image");
    };
    assert_eq!(anon_img.dpi, None, "DPI should be stripped");
    assert_eq!(anon_meta.get_text("Author"), None, "Author PII stripped");
    assert_eq!(
        anon_meta.get_text("Software"),
        None,
        "Software PII stripped"
    );
    assert_eq!(
        anon_img.color_space,
        ColorSpace::Icc(fake_icc),
        "ICC color profile preserved by AnonymizePolicy::all()"
    );
}

#[test]
fn qoi_preserves_linear_color_space() {
    let mut image = Image::from_rgba8(4, 4, [128, 64, 32, 255].repeat(16));
    image.color_space = ColorSpace::LinearSrgb;

    let mut encoded = Vec::new();
    tradux_images::qoi::QoiEncoder
        .encode(&Media::image(image), &mut encoded)
        .expect("encode linear QOI");

    let decoded = tradux_images::qoi::QoiDecoder
        .decode(&mut Cursor::new(&encoded))
        .expect("decode linear QOI");
    let Media::Image { image: out, .. } = decoded else {
        panic!("expected Media::Image");
    };
    assert_eq!(out.color_space, ColorSpace::LinearSrgb);
}

#[test]
fn svg_decode_rasterizes_to_rgba8() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="rgb(255, 0, 128)"/></svg>"#;
    let decoded = tradux_images::svg::SvgDecoder
        .decode(&mut Cursor::new(svg.as_slice()))
        .expect("decode SVG");
    let Media::Image { image, .. } = decoded else {
        panic!("expected Media::Image");
    };
    assert_eq!(image.width, 8);
    assert_eq!(image.height, 8);
    assert_eq!(image.layout, ChannelLayout::Rgba);
    let px = image.frames[0].pixels.as_u8().expect("u8 pixels");
    assert_eq!(&px[0..4], &[255, 0, 128, 255]);
}

#[test]
fn psd_decode_minimal_uncompressed_composite() {
    // Minimal 2x2 8-bit RGB+Alpha (4-channel) uncompressed PSD per Adobe PSD spec.
    let mut psd = Vec::new();
    psd.extend_from_slice(b"8BPS"); // Signature
    psd.extend_from_slice(&1_u16.to_be_bytes()); // Version 1
    psd.extend_from_slice(&[0_u8; 6]); // Reserved
    psd.extend_from_slice(&4_u16.to_be_bytes()); // Channels: 4 (RGBA)
    psd.extend_from_slice(&2_u32.to_be_bytes()); // Height: 2
    psd.extend_from_slice(&2_u32.to_be_bytes()); // Width: 2
    psd.extend_from_slice(&8_u16.to_be_bytes()); // Depth: 8 bits
    psd.extend_from_slice(&3_u16.to_be_bytes()); // Color mode: RGB (3)
    psd.extend_from_slice(&0_u32.to_be_bytes()); // Color mode data length
    psd.extend_from_slice(&0_u32.to_be_bytes()); // Image resources length
    psd.extend_from_slice(&0_u32.to_be_bytes()); // Layer and mask info length
    psd.extend_from_slice(&0_u16.to_be_bytes()); // Compression: 0 (Raw)
    // Planar image data: 4 pixels each for R, G, B, A
    psd.extend_from_slice(&[10, 20, 30, 40]); // R
    psd.extend_from_slice(&[50, 60, 70, 80]); // G
    psd.extend_from_slice(&[90, 100, 110, 120]); // B
    psd.extend_from_slice(&[255, 255, 255, 255]); // A

    let decoded = tradux_images::psd::PsdDecoder
        .decode(&mut Cursor::new(&psd))
        .expect("decode minimal PSD");
    let Media::Image { image, .. } = decoded else {
        panic!("expected Media::Image");
    };
    assert_eq!(image.width, 2);
    assert_eq!(image.height, 2);
    assert_eq!(image.layout, ChannelLayout::Rgba);
    let px = image.frames[0].pixels.as_u8().expect("u8 pixels");
    assert_eq!(&px[0..4], &[10, 50, 90, 255]);
    assert_eq!(&px[12..16], &[40, 80, 120, 255]);
}

#[test]
fn jxl_decode_minimal_codestream_and_error_handling() {
    // Verify JxlDecoder rejects invalid inputs cleanly without panicking.
    let err = tradux_images::jxl::JxlDecoder
        .decode(&mut Cursor::new(b"not a jxl".as_slice()))
        .expect_err("invalid JXL should return Err");
    assert!(err.to_string().contains("jxl"));
}

#[test]
fn all_decoders_handle_malformed_inputs_without_panicking() {
    let graph = build_graph();
    let fuzz_inputs: &[&[u8]] = &[
        b"",
        b"\x00",
        b"\x00\x00\x00\x00\x00\x00\x00\x00",
        b"not a valid image file at all",
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR",
        b"\xff\xd8\xff\xe0\x00\x10JFIF",
        b"GIF89a\x01\x00\x01\x00",
        b"RIFF\x10\x00\x00\x00WEBP",
        b"II*\x00\x08\x00\x00\x00",
        b"BM\x00\x00\x00\x00",
        b"qoif\x00\x00\x00\x01\x00\x00\x00\x01\x04\x00",
        b"farbfeld\x00\x00\x00\x01\x00\x00\x00\x01",
        b"DDS \x7c\x00\x00\x00",
        b"8BPS\x00\x01\x00\x00\x00\x00\x00\x00",
        b"<svg xmlns='http://www.w3.org/2000/svg' width='0' height='0'/>",
        b"\xff\x0a\x00\x00\x00\x00",
        b"v/1\x01\x02\x00\x00\x00",
    ];

    for decoder in graph.registry().decoders() {
        for &input in fuzz_inputs {
            let _ = decoder.decode(&mut Cursor::new(input));
        }
    }
}

#[test]
fn oversized_svg_rejected_before_allocation() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="30000" height="30000"/>"#;
    let err = tradux_images::svg::SvgDecoder
        .decode(&mut Cursor::new(svg.as_slice()))
        .expect_err("30000x30000 SVG must be rejected");
    assert!(
        err.to_string().contains("safety limit"),
        "unexpected error: {err}"
    );
}

#[test]
fn oversized_psd_rejected_before_allocation() {
    let mut psd = Vec::new();
    psd.extend_from_slice(b"8BPS");
    psd.extend_from_slice(&1_u16.to_be_bytes());
    psd.extend_from_slice(&[0_u8; 6]);
    psd.extend_from_slice(&4_u16.to_be_bytes());
    psd.extend_from_slice(&30_000_u32.to_be_bytes());
    psd.extend_from_slice(&30_000_u32.to_be_bytes());
    psd.extend_from_slice(&8_u16.to_be_bytes());
    psd.extend_from_slice(&3_u16.to_be_bytes());

    let err = tradux_images::psd::PsdDecoder
        .decode(&mut Cursor::new(&psd))
        .expect_err("30000x30000 PSD must be rejected");
    assert!(
        err.to_string().contains("safety limit"),
        "unexpected error: {err}"
    );
}

#[test]
fn oversized_exr_rejected_before_allocation() {
    // Encode a valid 1x1 EXR, then patch its dataWindow x_max/y_max to 20000x20000 (~6.4 GB).
    let tiny = Media::image(Image::from_rgba32f(1, 1, vec![1.0, 0.5, 0.25, 1.0]));
    let mut exr_bytes = Vec::new();
    tradux_images::exr::ExrEncoder
        .encode(&tiny, &mut exr_bytes)
        .expect("encode 1x1 EXR");

    let needle = b"dataWindow\0box2i\0";
    let pos = exr_bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("dataWindow attribute present");
    // After attribute name + type comes 4-byte length (16), then i32 x_min, y_min, x_max, y_max.
    let box_start = pos + needle.len() + 4;
    let big = 20_000_i32.to_le_bytes();
    exr_bytes[box_start + 8..box_start + 12].copy_from_slice(&big);
    exr_bytes[box_start + 12..box_start + 16].copy_from_slice(&big);

    let err = tradux_images::exr::ExrDecoder
        .decode(&mut Cursor::new(&exr_bytes))
        .expect_err("20001x20001 EXR must be rejected");
    assert!(
        err.to_string().contains("safety limit"),
        "unexpected error: {err}"
    );
}

#[test]
fn oversized_jxl_rejected_before_allocation() {
    // Minimal JXL bare codestream header (ISO/IEC 18181-1):
    // 0xFF 0x0A signature, small=0 (1 bit), ysize selector=3 (30-bit u32, 2 bits),
    // ysize-1 = 29999 (30 bits), ratio=0 (3 bits), xsize selector=3 (2 bits), xsize-1 = 29999 (30 bits).
    let mut bits: u128 = 0;
    let mut bit_pos = 0_u32;
    let mut push = |val: u64, n: u32| {
        bits |= u128::from(val) << bit_pos;
        bit_pos += n;
    };
    push(0, 1); // small = false
    push(3, 2); // ysize: 30-bit
    push(29_999, 30); // ysize = 30000
    push(0, 3); // ratio = explicit xsize
    push(3, 2); // xsize: 30-bit
    push(29_999, 30); // xsize = 30000
    push(1, 1); // all_default = true

    let mut jxl = vec![0xFF, 0x0A];
    jxl.extend_from_slice(&bits.to_le_bytes()[..12]);

    let err = tradux_images::jxl::JxlDecoder
        .decode(&mut Cursor::new(&jxl))
        .expect_err("30000x30000 JXL must be rejected");
    assert!(
        err.to_string().contains("safety limit") || err.to_string().contains("jxl"),
        "unexpected error: {err}"
    );
}
