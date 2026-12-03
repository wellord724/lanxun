use crate::model::{AVATAR_SIDE, MAX_AVATAR_BYTES};
use crate::store::Result;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use std::path::Path;

pub fn from_file(path: &Path) -> Result<Vec<u8>> {
    if std::fs::metadata(path)?.len() > 24 * 1024 * 1024 {
        return Err("头像原图最大支持 24 MiB".into());
    }
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    reader.limits(limits(8192, 96 * 1024 * 1024));
    let image = reader.decode()?;
    let side = image.width().min(image.height());
    let square = image.crop_imm(
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    );
    encode(square.resize_exact(
        AVATAR_SIDE,
        AVATAR_SIDE,
        image::imageops::FilterType::Triangle,
    ))
}

pub fn from_peer(png: &[u8]) -> Result<Vec<u8>> {
    let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
    reader.limits(limits(AVATAR_SIDE, 1024 * 1024));
    encode(reader.decode()?)
}

fn limits(side: u32, bytes: u64) -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    limits.max_alloc = Some(bytes);
    limits
}

fn encode(image: DynamicImage) -> Result<Vec<u8>> {
    let mut buffer = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.into_rgba8()).write_to(&mut buffer, ImageFormat::Png)?;
    let png = buffer.into_inner();
    if png.len() > MAX_AVATAR_BYTES {
        return Err("头像数据超出大小限制".into());
    }
    Ok(png)
}
