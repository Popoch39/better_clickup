//! Reading the pixels of an image gpui decoded, and wrapping pixels back into one, for the
//! loaders that resample an image to the size it is drawn at.

use std::sync::Arc;

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};

/// The width and the height of the first frame of `image`, in pixels.
pub(super) fn dimensions(image: &RenderImage) -> (u32, u32) {
    let size = image.size(0);
    (size.width.0.max(0) as u32, size.height.0.max(0) as u32)
}

/// The pixels of the first frame of `image`. Their bytes are in BGRA order; resampling treats
/// every channel alike, so it keeps that order.
pub(super) fn first_frame(image: &RenderImage) -> Option<RgbaImage> {
    let (width, height) = dimensions(image);
    let bytes = image.as_bytes(0)?;
    RgbaImage::from_raw(width, height, bytes.to_vec())
}

/// A still image of `pixels`, in the byte order [`first_frame`] read them in.
pub(super) fn still(pixels: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}
