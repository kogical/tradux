//! Full `A -> B -> A` round-trip matrix test across all 14 bidirectional image
//! formats using `tradux-test-harness`.

#![cfg(feature = "all")]

use tradux_core::ConversionGraph;
use tradux_core::FormatId;
use tradux_core::Image;
use tradux_core::Media;
use tradux_core::Registry;
use tradux_test_harness::MatrixRunner;
use tradux_test_harness::Sample;
use tradux_test_harness::ToleranceEvaluator;
use tradux_test_harness::ToleranceOutcome;

const BIDIRECTIONAL_FORMATS: &[&str] = &[
    "bmp", "dds", "exr", "farbfeld", "gif", "icns", "ico", "jpeg", "png", "pnm", "qoi", "tga",
    "tiff", "webp",
];

/// PSNR-based tolerance evaluator for lossy image round-trips (JPEG, GIF).
#[derive(Debug)]
struct ImagePsnrEvaluator {
    min_psnr_db: f64,
}

impl ToleranceEvaluator for ImagePsnrEvaluator {
    fn evaluate(
        &self,
        _from: &FormatId,
        _via: &FormatId,
        original: &Media,
        round_tripped: &Media,
    ) -> ToleranceOutcome {
        let (
            Media::Image {
                image: orig_img, ..
            },
            Media::Image { image: rt_img, .. },
        ) = (original, round_tripped)
        else {
            return ToleranceOutcome::NotApplicable;
        };

        if orig_img.width != rt_img.width || orig_img.height != rt_img.height {
            return ToleranceOutcome::OutOfTolerance(format!(
                "dimensions changed: {}x{} -> {}x{}",
                orig_img.width, orig_img.height, rt_img.width, rt_img.height
            ));
        }

        let (Some(orig_rgba), Some(rt_rgba)) = (orig_img.to_rgba8(), rt_img.to_rgba8()) else {
            return ToleranceOutcome::NotApplicable;
        };

        // Compare RGB channels for PSNR (since JPEG drops alpha while GIF has 1-bit alpha).
        let mut mse = 0.0_f64;
        let mut count = 0_usize;
        for (a, b) in orig_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rt_rgba.as_chunks::<4>().0.iter())
        {
            for c in 0..3 {
                let diff = f64::from(a[c]) - f64::from(b[c]);
                mse += diff * diff;
                count += 1;
            }
        }
        if count == 0 {
            return ToleranceOutcome::NotApplicable;
        }
        #[expect(clippy::cast_precision_loss, reason = "small sample pixel count")]
        let mse = mse / (count as f64);
        if mse == 0.0 {
            return ToleranceOutcome::WithinTolerance("PSNR=inf (RGB exact)".to_owned());
        }
        let psnr = 10.0 * (255.0_f64 * 255.0_f64 / mse).log10();
        if psnr >= self.min_psnr_db {
            ToleranceOutcome::WithinTolerance(format!(
                "PSNR={psnr:.1}dB >= {:.1}dB",
                self.min_psnr_db
            ))
        } else {
            ToleranceOutcome::OutOfTolerance(format!(
                "PSNR={psnr:.1}dB < {:.1}dB",
                self.min_psnr_db
            ))
        }
    }
}

fn synthetic_16x16_rgba8() -> Image {
    let width = 16_u32;
    let height = 16_u32;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            #[expect(clippy::cast_possible_truncation, reason = "values in 0..=255")]
            let r = (x * 16) as u8;
            #[expect(clippy::cast_possible_truncation, reason = "values in 0..=255")]
            let g = (y * 16) as u8;
            #[expect(clippy::cast_possible_truncation, reason = "values in 0..=255")]
            let b = ((x + y) * 8) as u8;
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Image::from_rgba8(width, height, pixels)
}

#[test]
fn round_trip_matrix_all_bidirectional_formats() {
    let mut registry = Registry::new();
    tradux_images::register_all(&mut registry);
    let graph = ConversionGraph::new(registry);

    let base_media = Media::image(synthetic_16x16_rgba8());
    let mut samples = Vec::new();
    let mut targets = Vec::new();

    for &fmt in BIDIRECTIONAL_FORMATS {
        let id = FormatId::new(fmt);
        let encoder = graph
            .registry()
            .encoders()
            .iter()
            .find(|e| e.format().id == id)
            .expect("encoder registered");
        let mut bytes = Vec::new();
        encoder
            .encode(&base_media, &mut bytes)
            .unwrap_or_else(|err| panic!("failed to generate fixture for {fmt}: {err}"));
        samples.push(Sample::new(
            "gradient-16x16",
            id.clone(),
            bytes,
            "self-generated, MIT OR Apache-2.0",
        ));
        targets.push(id);
    }

    let runner = MatrixRunner::with_tolerance(&graph, ImagePsnrEvaluator { min_psnr_db: 20.0 });
    let report = runner.run_matrix(&samples, &targets);

    let failures: Vec<_> = report.failures().collect();
    assert!(
        failures.is_empty(),
        "matrix had {} failures:\n{:#?}",
        failures.len(),
        failures
    );
    assert_eq!(
        report.entries.len(),
        BIDIRECTIONAL_FORMATS.len() * BIDIRECTIONAL_FORMATS.len()
    );

    let baseline_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("matrix_baseline.md");
    if std::env::var_os("UPDATE_MATRIX_BASELINE").is_some() {
        std::fs::write(&baseline_path, report.to_markdown()).expect("write matrix baseline");
    } else {
        let baseline_md = std::fs::read_to_string(&baseline_path)
            .expect("read tests/matrix_baseline.md (set UPDATE_MATRIX_BASELINE=1 to generate)");
        let baseline = tradux_test_harness::MatrixReport::parse_markdown(&baseline_md)
            .expect("parse matrix baseline");
        report
            .check_against_baseline(&baseline)
            .unwrap_or_else(|regressions| {
                panic!("matrix regressions against baseline:\n{regressions:#?}");
            });
    }
}
