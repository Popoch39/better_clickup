//! Loads the remote image of a cover already fitted to the pixels it is drawn on: a still,
//! cropped to fill the cover, or shrunk to stand whole in it when it is too tall to crop well.
//!
//! Fitting it once, here, off the UI thread, keeps a column of covers light to draw and to
//! keep: a screenshot of several megapixels becomes a texture the size of its card.

use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

use gpui_kit::{
    App, Asset, ImageCacheError, ImgResourceLoader, RenderImage, Resource, SharedString, SharedUri,
};
use image::RgbaImage;
use image::imageops::{self, FilterType};

use super::cover_store::{self, CoverStore};
use super::resample::{dimensions, first_frame, still};

/// How an image is fitted to the size it is drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Cropped to fill the size, or shrunk to its height when it is too tall to crop well: the
    /// cover of a card or of a sheet.
    Cover,
    /// Shrunk to stand whole within the size, never enlarged: the image viewed on its own.
    Whole,
}

/// Which image to load, and the size of the cover it is drawn in, in pixels of the image.
///
/// A cover is told from another by its `image`, its size and its `attempt`, not by its `uri`:
/// ClickUp signs the address of a file anew each time it gives it, so the same image comes at
/// many addresses, and must load once.
#[derive(Clone)]
pub struct CoverSource {
    /// What names the image for good, such as the id of its Attachment.
    pub image: SharedString,
    /// Where the image is read from now. It is not part of what tells a cover from another.
    pub uri: SharedUri,
    pub width: u32,
    pub height: u32,
    pub fit: Fit,
    /// Which try at loading the image this is: another attempt loads again an image that could
    /// not be read, from the address it has now.
    pub attempt: u8,
}

impl CoverSource {
    /// What tells this cover from another.
    fn identity(&self) -> (&str, u32, u32, Fit, u8) {
        (&self.image, self.width, self.height, self.fit, self.attempt)
    }

    /// What tells the fitted cover from another on disk: any attempt gives the same.
    pub(super) fn fitted(&self) -> (&str, u32, u32, Fit) {
        (&self.image, self.width, self.height, self.fit)
    }

    /// What tells the original image from another on disk: every size it is fitted to, and any
    /// attempt, gives the same.
    pub(super) fn original(&self) -> &str {
        &self.image
    }
}

impl PartialEq for CoverSource {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl Eq for CoverSource {}

impl Hash for CoverSource {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.identity().hash(state);
    }
}

/// The asset loader of covers: gpui fetches and decodes the image, then its first frame is
/// fitted to the cover. An animated image gives a still, so that a cover never draws by itself.
/// A cover fitted once is kept on disk, and read from there the next time.
///
/// The image downloaded is kept on disk too, and the covers of other sizes are fitted from it:
/// ClickUp signs the address of a file for one download only, so the cover of a sheet could not
/// download again the image the card of its Task already did.
pub enum CoverLoader {}

impl Asset for CoverLoader {
    type Source = CoverSource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let kept = CoverStore::file_of(&source, cx);
        let kept_original = CoverStore::original_of(&source, cx);
        // Asked directly rather than through the cache, so the full-size image is dropped once
        // it is fitted. Nothing is downloaded unless it is awaited.
        let download = <ImgResourceLoader as Asset>::load(Resource::Uri(source.uri), cx);
        // gpui runs this off the UI thread, files included.
        async move {
            if let Some(cover) = kept.as_deref().and_then(cover_store::read) {
                return Ok(cover);
            }
            let original = match kept_original.as_deref().and_then(cover_store::read) {
                Some(original) => original,
                None => {
                    let original = download.await?;
                    keep(kept_original.as_deref(), &original);
                    original
                }
            };
            let cover = match source.fit {
                Fit::Cover => cover_thumbnail(original, source.width, source.height),
                Fit::Whole => whole_within(original, source.width, source.height),
            };
            keep(kept.as_deref(), &cover);
            Ok(cover)
        }
    }
}

/// Keeps `image` in `file`, when there is a folder to keep it in. One that cannot be kept is
/// only downloaded again next time.
fn keep(file: Option<&Path>, image: &RenderImage) {
    if let Some(file) = file
        && let Err(error) = cover_store::write(file, image)
    {
        eprintln!("Could not keep the image {}: {error:#}", file.display());
    }
}

/// Whether an image `width` by `height` is too tall to crop well into a cover, which is about
/// twice as wide as it is high: from 3:4 up, it stands whole in the cover instead.
pub fn is_portrait(width: u32, height: u32) -> bool {
    u64::from(height) * 3 >= u64::from(width) * 4
}

/// The first frame of `image` fitted to a cover `width` by `height`: cropped around its
/// centre to the shape of the cover and shrunk to it, or shrunk to its height when it
/// [`is_portrait`]. `image` itself when it is a still that needs neither.
fn cover_thumbnail(image: Arc<RenderImage>, width: u32, height: u32) -> Arc<RenderImage> {
    let (image_width, image_height) = dimensions(&image);
    if width == 0 || height == 0 || image_width == 0 || image_height == 0 {
        return image;
    }
    let portrait = is_portrait(image_width, image_height);
    let fits = if portrait {
        image_height <= height
    } else {
        image_width <= width && image_height <= height
    };
    if fits && image.frame_count() == 1 {
        return image;
    }
    let Some(pixels) = first_frame(&image) else {
        return image;
    };
    let fitted = if portrait {
        shrunk_to_height(&pixels, height)
    } else {
        cropped_to_fill(&pixels, width, height)
    };
    still(fitted)
}

/// The first frame of `image` shrunk to stand whole within `width` by `height`, keeping its
/// shape. `image` itself when it is a still that fits already: it is never enlarged.
fn whole_within(image: Arc<RenderImage>, width: u32, height: u32) -> Arc<RenderImage> {
    let (image_width, image_height) = dimensions(&image);
    if width == 0 || height == 0 || image_width == 0 || image_height == 0 {
        return image;
    }
    let fits = image_width <= width && image_height <= height;
    if fits && image.frame_count() == 1 {
        return image;
    }
    let Some(pixels) = first_frame(&image) else {
        return image;
    };
    if fits {
        return still(pixels);
    }
    // The side that is the most too long sets the scale.
    let wider =
        u64::from(image_width) * u64::from(height) > u64::from(image_height) * u64::from(width);
    let (fitted_width, fitted_height) = if wider {
        (width, scaled(image_height, width, image_width))
    } else {
        (scaled(image_width, height, image_height), height)
    };
    still(imageops::resize(
        &pixels,
        fitted_width,
        fitted_height,
        FilterType::Lanczos3,
    ))
}

/// `pixels` shrunk to `height`, keeping their shape; as they are when no higher than that.
fn shrunk_to_height(pixels: &RgbaImage, height: u32) -> RgbaImage {
    if pixels.height() <= height {
        return pixels.clone();
    }
    let width = scaled(pixels.width(), height, pixels.height());
    imageops::resize(pixels, width, height, FilterType::Lanczos3)
}

/// `pixels` cropped around their centre to the shape of `width` by `height`, then shrunk to
/// that size; left at the size of the crop when it is smaller than that.
fn cropped_to_fill(pixels: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let crop_width = pixels.width().min(scaled(pixels.height(), width, height));
    let crop_height = pixels.height().min(scaled(pixels.width(), height, width));
    let cropped = imageops::crop_imm(
        pixels,
        (pixels.width() - crop_width) / 2,
        (pixels.height() - crop_height) / 2,
        crop_width,
        crop_height,
    );
    if crop_width <= width {
        return cropped.to_image();
    }
    imageops::resize(&*cropped, width, height, FilterType::Lanczos3)
}

/// `length` times `numerator` over `denominator`, at least one pixel.
fn scaled(length: u32, numerator: u32, denominator: u32) -> u32 {
    let scaled = u64::from(length) * u64::from(numerator) / u64::from(denominator.max(1));
    u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use image::Frame;

    use super::*;
    use crate::services::TestFolder;

    const COVER: (u32, u32) = (492, 256);

    fn pixels(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]))
    }

    fn fitted(width: u32, height: u32) -> (u32, u32) {
        dimensions(&cover_thumbnail(
            still(pixels(width, height)),
            COVER.0,
            COVER.1,
        ))
    }

    #[test]
    fn a_wide_image_is_cropped_and_shrunk_to_the_cover() {
        assert_eq!(fitted(1920, 1080), COVER);
    }

    #[test]
    fn a_square_image_is_cropped_to_the_cover() {
        assert_eq!(fitted(1000, 1000), COVER);
    }

    #[test]
    fn a_tall_image_is_shrunk_to_the_height_of_the_cover_and_stays_whole() {
        assert_eq!(fitted(750, 1500), (128, 256));
    }

    #[test]
    fn an_image_smaller_than_the_cover_is_cropped_to_its_shape_but_not_enlarged() {
        assert_eq!(fitted(480, 300), (480, 249));
    }

    #[test]
    fn a_still_that_fits_the_cover_is_kept_as_is() {
        let original = still(pixels(400, 200));
        let thumbnail = cover_thumbnail(Arc::clone(&original), COVER.0, COVER.1);
        assert!(Arc::ptr_eq(&original, &thumbnail));
    }

    #[test]
    fn an_animated_image_gives_a_still() {
        let frames = vec![Frame::new(pixels(40, 20)), Frame::new(pixels(40, 20))];
        let animated = Arc::new(RenderImage::new(frames));

        let thumbnail = cover_thumbnail(animated, COVER.0, COVER.1);

        assert_eq!(thumbnail.frame_count(), 1);
    }

    fn source(uri: &'static str, attempt: u8) -> CoverSource {
        CoverSource {
            image: "shot.png".into(),
            uri: uri.into(),
            width: COVER.0,
            height: COVER.1,
            fit: Fit::Cover,
            attempt,
        }
    }

    fn whole(width: u32, height: u32) -> (u32, u32) {
        dimensions(&whole_within(
            still(pixels(width, height)),
            COVER.0,
            COVER.1,
        ))
    }

    #[test]
    fn a_wide_image_viewed_whole_is_shrunk_to_the_width() {
        assert_eq!(whole(1968, 512), (492, 128));
    }

    #[test]
    fn a_tall_image_viewed_whole_is_shrunk_to_the_height() {
        assert_eq!(whole(474, 892), (136, 256));
    }

    #[test]
    fn an_image_viewed_whole_is_never_enlarged() {
        assert_eq!(whole(200, 100), (200, 100));
    }

    #[test]
    fn the_same_image_viewed_whole_is_not_its_cover() {
        let cover = source("https://attachments.example/shot.png", 0);
        let viewed = CoverSource {
            fit: Fit::Whole,
            ..cover.clone()
        };

        assert!(cover != viewed);
    }

    #[test]
    fn the_same_image_at_another_address_is_the_same_cover() {
        let signed = source("https://attachments.example/shot.png?authz_token=one", 0);
        let signed_anew = source("https://attachments.example/shot.png?authz_token=two", 0);

        assert!(signed == signed_anew);
    }

    #[test]
    fn another_attempt_at_an_image_loads_it_again() {
        let first = source("https://attachments.example/shot.png", 0);
        let second = source("https://attachments.example/shot.png", 1);

        assert!(first != second);
    }

    /// Loads the cover of `source` where covers are kept in `folder`, without a network: the
    /// tests answer no download.
    fn load_offline(source: CoverSource, folder: &Path) -> Result<(u32, u32), ImageCacheError> {
        let cx = TestAppContext::single();
        cx.update(|cx| CoverStore::install(folder.to_owned(), cx));
        cx.update(|cx| cx.fetch_asset::<CoverLoader>(&source));
        cx.run_until_parked();
        cx.update(|cx| cx.fetch_asset::<CoverLoader>(&source))
            .expect("the load ends")
            .map(|cover| dimensions(&cover))
    }

    /// Keeps a downloaded image `width` by `height` as the original of `source`.
    fn keep_original(source: &CoverSource, folder: &Path, width: u32, height: u32) {
        let cx = TestAppContext::single();
        cx.update(|cx| CoverStore::install(folder.to_owned(), cx));
        let file = cx
            .read(|cx| CoverStore::original_of(source, cx))
            .expect("the covers are kept");
        cover_store::write(&file, &still(pixels(width, height))).expect("the original is kept");
    }

    #[test]
    fn a_cover_of_another_size_is_fitted_from_the_image_downloaded_before() {
        let folder = TestFolder::new("covers-from-original");
        let card = source("https://attachments.example/shot.png?authz_token=used", 0);
        keep_original(&card, folder.path(), 1920, 1080);
        // ClickUp lets the address the card downloaded from serve only once.
        let sheet = CoverSource {
            width: 1540,
            height: 440,
            ..card
        };

        assert_eq!(load_offline(sheet, folder.path()).ok(), Some((1540, 440)));
    }

    #[test]
    fn a_cover_whose_image_was_never_downloaded_downloads_it() {
        let folder = TestFolder::new("covers-without-original");
        let card = source("https://attachments.example/shot.png", 0);

        assert!(load_offline(card, folder.path()).is_err());
    }

    #[test]
    fn an_image_is_portrait_from_three_by_four_up() {
        assert_eq!(
            [
                is_portrait(300, 400),
                is_portrait(400, 400),
                is_portrait(390, 844)
            ],
            [true, false, true]
        );
    }
}
