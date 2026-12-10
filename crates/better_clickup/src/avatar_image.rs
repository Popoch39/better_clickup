//! Loads a remote avatar already shrunk to the pixels it is drawn on.
//!
//! gpui samples an image with a plain linear filter and no mipmaps, so a large picture drawn in
//! a small square skips most of its pixels and looks jagged. Resampling it once, here, to the
//! exact device size keeps it sharp.

use std::sync::Arc;

use gpui_kit::{App, Asset, ImageCacheError, ImgResourceLoader, RenderImage, Resource, SharedUri};
use image::imageops::{self, FilterType};
use image::{Frame, RgbaImage};

/// Which avatar to load, and the side of the square it is drawn in, in device pixels.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AvatarSource {
    pub uri: SharedUri,
    pub side: u32,
}

/// The asset loader of avatars: gpui fetches and decodes the image, then it is cropped to a
/// centered square and resampled to its side.
pub enum AvatarLoader {}

impl Asset for AvatarLoader {
    type Source = AvatarSource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        // Asked directly rather than through the cache, so the full-size image is dropped once
        // it is resampled.
        let original = <ImgResourceLoader as Asset>::load(Resource::Uri(source.uri), cx);
        async move { Ok(square_thumbnail(original.await?, source.side)) }
    }
}

/// `image` cropped to its centered square and resampled to `side` pixels, or `image` itself
/// when it is no larger than that already.
fn square_thumbnail(image: Arc<RenderImage>, side: u32) -> Arc<RenderImage> {
    let size = image.size(0);
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    if side == 0 || width.max(height) <= side {
        return image;
    }
    let pixels = image
        .as_bytes(0)
        .and_then(|bytes| RgbaImage::from_raw(width, height, bytes.to_vec()));
    let Some(pixels) = pixels else {
        return image;
    };
    // The bytes are in BGRA order; resampling treats every channel alike, so it keeps that order.
    let square = width.min(height);
    let cropped = imageops::crop_imm(
        &pixels,
        (width - square) / 2,
        (height - square) / 2,
        square,
        square,
    );
    let resampled = imageops::resize(&*cropped, side, side, FilterType::Lanczos3);
    Arc::new(RenderImage::new(vec![Frame::new(resampled)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_image(width: u32, height: u32) -> Arc<RenderImage> {
        let pixels = RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
    }

    fn dimensions(image: &RenderImage) -> (i32, i32) {
        let size = image.size(0);
        (size.width.0, size.height.0)
    }

    #[test]
    fn a_large_image_is_cropped_to_a_square_of_the_side() {
        let thumbnail = square_thumbnail(render_image(400, 200), 48);
        assert_eq!(dimensions(&thumbnail), (48, 48));
        assert_eq!(&thumbnail.as_bytes(0).unwrap()[..4], &[10, 20, 30, 255]);
    }

    #[test]
    fn an_image_no_larger_than_the_side_is_kept_as_is() {
        let original = render_image(32, 24);
        let thumbnail = square_thumbnail(Arc::clone(&original), 48);
        assert!(Arc::ptr_eq(&original, &thumbnail));
    }
}
