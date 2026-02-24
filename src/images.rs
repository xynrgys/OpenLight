use image::imageops::FilterType;
use slint::{SharedPixelBuffer, Rgb8Pixel};
use std::path::Path;

pub fn load_and_resize_image(path: &Path, width: u32, height: u32) -> Option<SharedPixelBuffer<Rgb8Pixel>> {
    let img = image::open(path).ok()?;
    let resized = img.resize(width, height, FilterType::Lanczos3);
    let rgb = resized.to_rgb8();

    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(rgb.width(), rgb.height());
    buffer.make_mut_bytes().copy_from_slice(rgb.as_raw());

    Some(buffer)
}
