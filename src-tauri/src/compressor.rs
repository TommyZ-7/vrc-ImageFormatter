use image::DynamicImage;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{CompressionFormat, CompressionProfile};

/// 圧縮結果
pub struct CompressionResult {
    pub output_path: PathBuf,
    pub compressed_size: u64,
}

/// 画像をデコードする（キャッシュ用に分離）
pub fn load_image(source_path: &Path) -> Result<DynamicImage, String> {
    image::open(source_path).map_err(|e| format!("画像の読み込みに失敗: {}", e))
}

/// デコード済み画像から圧縮する（キャッシュ対応）
pub fn compress_image_from_decoded(
    img: &DynamicImage,
    source_path: &Path,
    profile: &CompressionProfile,
) -> Result<CompressionResult, String> {
    // リサイズ
    let img = if profile.resize_enabled {
        resize_image(img, profile.width, profile.height, profile.maintain_aspect)
    } else {
        img.clone()
    };

    // 出力パスを決定
    let output_path = determine_output_path(source_path, profile)?;

    // 出力ディレクトリを作成
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("出力ディレクトリの作成に失敗: {}", e))?;
    }

    // エンコード速度を 1-10 にクランプ
    let speed = profile.encode_speed.max(1).min(10);

    // フォーマットに応じてエンコード
    match profile.format {
        CompressionFormat::Jpeg => encode_jpeg(&img, &output_path, profile.quality, profile.lossless),
        CompressionFormat::Webp => encode_webp(&img, &output_path, profile.quality, profile.lossless),
        CompressionFormat::Avif => encode_avif(&img, &output_path, profile.quality, profile.lossless, speed),
        CompressionFormat::JpegXl => encode_jxl(&img, &output_path, profile.quality, profile.lossless, speed),
    }?;

    let compressed_size = fs::metadata(&output_path)
        .map_err(|e| format!("圧縮ファイルの情報取得に失敗: {}", e))?
        .len();

    Ok(CompressionResult {
        output_path,
        compressed_size,
    })
}

/// 画像を圧縮する（後方互換用）
pub fn compress_image(
    source_path: &Path,
    profile: &CompressionProfile,
) -> Result<CompressionResult, String> {
    let img = load_image(source_path)?;
    compress_image_from_decoded(&img, source_path, profile)
}

/// リサイズ
fn resize_image(img: &DynamicImage, width: u32, height: u32, maintain_aspect: bool) -> DynamicImage {
    if maintain_aspect {
        img.resize(width, height, image::imageops::FilterType::Lanczos3)
    } else {
        img.resize_exact(width, height, image::imageops::FilterType::Lanczos3)
    }
}

/// 出力パスを決定
fn determine_output_path(source_path: &Path, profile: &CompressionProfile) -> Result<PathBuf, String> {
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("ファイル名の取得に失敗")?;

    let extension = profile.format.to_string();

    let filename = if profile.suffix.is_empty() {
        format!("{}.{}", stem, extension)
    } else {
        format!("{}{}.{}", stem, profile.suffix, extension)
    };

    let output_dir = if let Some(ref dir) = profile.output_dir {
        PathBuf::from(dir)
    } else {
        // デフォルト: 元画像フォルダ内の "compressed" サブフォルダ
        source_path
            .parent()
            .ok_or("親ディレクトリの取得に失敗")?
            .join("compressed")
    };

    Ok(output_dir.join(filename))
}

/// JPEG エンコード
fn encode_jpeg(img: &DynamicImage, output_path: &Path, quality: u8, _lossless: bool) -> Result<(), String> {
    // JPEGはロスレスをサポートしないため、qualityのみ使用
    let rgb_img = img.to_rgb8();
    let mut output = fs::File::create(output_path)
        .map_err(|e| format!("出力ファイルの作成に失敗: {}", e))?;

    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, quality);
    encoder
        .encode(
            rgb_img.as_raw(),
            rgb_img.width(),
            rgb_img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| format!("JPEG エンコードに失敗: {}", e))?;

    Ok(())
}

/// WebP エンコード
fn encode_webp(img: &DynamicImage, output_path: &Path, quality: u8, lossless: bool) -> Result<(), String> {
    let rgba_img = img.to_rgba8();
    let (width, height) = (rgba_img.width(), rgba_img.height());

    let encoder = webp::Encoder::from_rgba(rgba_img.as_raw(), width, height);

    let webp_data = if lossless {
        encoder.encode_lossless()
    } else {
        encoder.encode(quality as f32)
    };

    fs::write(output_path, &*webp_data)
        .map_err(|e| format!("WebP ファイルの書き込みに失敗: {}", e))?;

    Ok(())
}

/// AVIF エンコード (speed: 1=最遅/高品質 〜 10=最速/低品質)
fn encode_avif(img: &DynamicImage, output_path: &Path, quality: u8, lossless: bool, speed: u8) -> Result<(), String> {
    let rgba_img = img.to_rgba8();
    let (width, height) = (rgba_img.width() as usize, rgba_img.height() as usize);

    let pixels: Vec<rgb::RGBA8> = rgba_img
        .pixels()
        .map(|p| rgb::RGBA8 {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        })
        .collect();

    let img_ref = imgref::Img::new(pixels.as_slice(), width, height);

    let quality_f = if lossless { 100.0 } else { quality as f32 };

    let encoded = ravif::Encoder::new()
        .with_quality(quality_f)
        .with_speed(speed)
        .encode_rgba(img_ref)
        .map_err(|e| format!("AVIF エンコードに失敗: {}", e))?;

    fs::write(output_path, encoded.avif_file)
        .map_err(|e| format!("AVIF ファイルの書き込みに失敗: {}", e))?;

    Ok(())
}

/// JPEG XL エンコード (speed: 1=最遅/高品質 〜 10=最速/低品質)
fn encode_jxl(img: &DynamicImage, output_path: &Path, quality: u8, lossless: bool, speed: u8) -> Result<(), String> {
    // jpegxl-rs 0.14.0 has a bug where `has_alpha(true)` causes an API usage error.
    // As a workaround, we drop the alpha channel and encode as RGB.
    let rgb_img = img.to_rgb8();
    let (width, height) = (rgb_img.width(), rgb_img.height());

    // speed 1-10 を JXL の EncoderSpeed に変換
    // JXL speed: 1(Tortoise/最遅) 〜 9(Lightning/最速)
    let jxl_speed = match speed {
        1..=2 => jpegxl_rs::encode::EncoderSpeed::Tortoise,
        3 => jpegxl_rs::encode::EncoderSpeed::Kitten,
        4 => jpegxl_rs::encode::EncoderSpeed::Squirrel,
        5..=6 => jpegxl_rs::encode::EncoderSpeed::Wombat,
        7 => jpegxl_rs::encode::EncoderSpeed::Hare,
        8 => jpegxl_rs::encode::EncoderSpeed::Cheetah,
        9 => jpegxl_rs::encode::EncoderSpeed::Falcon,
        _ => jpegxl_rs::encode::EncoderSpeed::Lightning,
    };

    let mut encoder = if lossless {
        jpegxl_rs::encoder_builder()
            .lossless(true)
            .uses_original_profile(true)
            .speed(jxl_speed)
            .build()
            .map_err(|e| format!("JPEG XL エンコーダーの初期化に失敗: {}", e))?
    } else {
        let distance = (1.0 - quality as f32 / 100.0) * 15.0;
        let mut enc = jpegxl_rs::encoder_builder()
            .speed(jxl_speed)
            .build()
            .map_err(|e| format!("JPEG XL エンコーダーの初期化に失敗: {}", e))?;
        enc.quality = distance;
        enc
    };

    let result: jpegxl_rs::encode::EncoderResult<u8> = encoder
        .encode(&rgb_img, width, height)
        .map_err(|e| format!("JPEG XL エンコードに失敗: {}", e))?;

    fs::write(output_path, result.data)
        .map_err(|e| format!("JPEG XL ファイルの書き込みに失敗: {}", e))?;

    Ok(())
}
