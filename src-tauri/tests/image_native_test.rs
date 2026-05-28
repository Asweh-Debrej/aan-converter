//! End-to-end integration test for the native image converter. Runs without
//! any external binary, so it works in CI by default.

use std::path::PathBuf;

use aan_converter_lib::converters::image_native::{ImageNativeConverter, ImagePresetConfig};
use aan_converter_lib::converters::{Converter, JobKind, JobSpec, ProgressSink};
use image::{ImageBuffer, Rgb};
use tempfile::TempDir;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

fn make_png(dir: &std::path::Path, name: &str, size: u32) -> PathBuf {
    let path = dir.join(name);
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(size, size, |x, y| {
        Rgb([(x % 255) as u8, (y % 255) as u8, 128])
    });
    img.save(&path).expect("write input png");
    path
}

#[tokio::test]
async fn converts_png_to_webp_with_resize() {
    let dir = TempDir::new().unwrap();
    let input = make_png(dir.path(), "in.png", 600);
    let output = dir.path().join("out.webp");

    let cfg = ImagePresetConfig {
        format: Some("webp".into()),
        quality: 80,
        max_width: Some(200),
        max_height: Some(200),
        ..Default::default()
    };

    let spec = JobSpec {
        id: "test-1".into(),
        kind: JobKind::Image,
        input_path: input.clone(),
        output_path: output.clone(),
        preset_config: serde_json::to_value(&cfg).unwrap(),
        extra_inputs: vec![],
        output_is_dir: false,
    };

    let (tx, mut rx) = mpsc::channel(16);
    let sink = ProgressSink::new(tx, spec.id.clone());

    let conv = ImageNativeConverter::new();
    let result = conv
        .convert(spec, sink, CancellationToken::new())
        .await
        .expect("convert");

    assert!(output.exists(), "output should be written");
    assert!(result.bytes_out > 0);
    assert!(result.bytes_out < result.bytes_in, "webp should be smaller than source png");

    // We received at least one progress event with fraction == 1.0 at the end.
    let mut saw_done = false;
    while let Ok(p) = rx.try_recv() {
        if (p.fraction - 1.0).abs() < 1e-6 {
            saw_done = true;
        }
    }
    assert!(saw_done, "expected fraction=1.0 progress event");
}

#[tokio::test]
async fn rejects_missing_input() {
    let dir = TempDir::new().unwrap();
    let spec = JobSpec {
        id: "test-2".into(),
        kind: JobKind::Image,
        input_path: dir.path().join("nope.png"),
        output_path: dir.path().join("out.webp"),
        preset_config: serde_json::Value::Null,
        extra_inputs: vec![],
        output_is_dir: false,
    };
    let (tx, _rx) = mpsc::channel(4);
    let sink = ProgressSink::new(tx, spec.id.clone());
    let conv = ImageNativeConverter::new();
    let err = conv
        .convert(spec, sink, CancellationToken::new())
        .await
        .expect_err("should fail");
    assert!(matches!(err, aan_converter_lib::converters::ConversionError::InputMissing(_)));
}
