//! The images of a Task the viewer goes through, one at a time: those laid in its description,
//! those attached to it and not laid there, then those laid in its Comments, oldest first, as the
//! drawer and the sheet show them.

use clickup::{Attachment, Comment};
use gpui_kit::SharedString;

use crate::features::board::card_cover::Cover;
use crate::features::board::state::{Board, CommentsState};

/// One image of a gallery: its preview, the name of its file, and where it is laid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewedImage {
    cover: Cover,
    name: SharedString,
    /// Where the file itself is read from, to open it outside the application.
    file_url: SharedString,
    /// Where the image is laid when it is not only attached to the Task: "Comment by Ana".
    origin: Option<SharedString>,
}

impl ViewedImage {
    /// `image` as the viewer shows it, unless it is no image; `fresh` when its address was read
    /// since the board opened.
    fn new(image: &Attachment, fresh: bool, origin: Option<SharedString>) -> Option<Self> {
        Some(Self {
            cover: Cover::of(std::slice::from_ref(image), fresh)?,
            name: image.name.clone().into(),
            file_url: image.url.clone().into(),
            origin,
        })
    }

    pub fn cover(&self) -> &Cover {
        &self.cover
    }

    pub fn name(&self) -> &SharedString {
        &self.name
    }

    pub fn file_url(&self) -> &SharedString {
        &self.file_url
    }

    pub fn origin(&self) -> Option<&SharedString> {
        self.origin.as_ref()
    }
}

/// The images of a Task and the one the viewer shows. Never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gallery {
    images: Vec<ViewedImage>,
    current: usize,
}

impl Gallery {
    /// The images of a Task: those `described` in its description, then the others among its
    /// `attachments`, `fresh` when they were read since the board opened, then those laid in its
    /// `comments`, in order. An image of the description is read from the signed address of the
    /// Attachment of the same file, as the description shows it. None when it has no image. It
    /// shows the first.
    pub fn of_task(
        described: &[Attachment],
        attachments: &[Attachment],
        fresh: bool,
        comments: &[Comment],
    ) -> Option<Self> {
        let origin = SharedString::new_static(DESCRIPTION_ORIGIN);
        let in_description = described.iter().filter_map(|image| {
            let (file, fresh) =
                same_file(image, attachments).map_or((image, true), |file| (file, fresh));
            ViewedImage::new(file, fresh, Some(origin.clone()))
        });
        let attached = attachments
            .iter()
            .filter(|attachment| same_file(attachment, described).is_none())
            .filter_map(|attachment| ViewedImage::new(attachment, fresh, None));
        let in_comments = comments.iter().flat_map(|comment| {
            let origin = SharedString::from(format!("Comment by {}", comment.author.username));
            comment
                .images
                .iter()
                .filter_map(move |image| ViewedImage::new(image, true, Some(origin.clone())))
        });
        let images: Vec<ViewedImage> = in_description.chain(attached).chain(in_comments).collect();
        (!images.is_empty()).then_some(Self { images, current: 0 })
    }

    /// The same gallery, showing the image `image_id`; the first when it holds no such image.
    pub fn showing(mut self, image_id: &str) -> Self {
        self.current = self
            .images
            .iter()
            .position(|image| image.cover.image_id() == image_id)
            .unwrap_or(0);
        self
    }

    pub fn images(&self) -> &[ViewedImage] {
        &self.images
    }

    /// How many images the gallery holds.
    pub fn count(&self) -> usize {
        self.images.len()
    }

    /// The place of the image shown, from 0.
    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn current(&self) -> &ViewedImage {
        &self.images[self.current]
    }

    pub fn has_previous(&self) -> bool {
        self.current > 0
    }

    pub fn has_next(&self) -> bool {
        self.current + 1 < self.images.len()
    }

    /// Shows the image at `index`, and returns whether that changed the image shown.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.images.len() || index == self.current {
            return false;
        }
        self.current = index;
        true
    }

    /// The images either side of the one shown, which the viewer loads ahead.
    pub fn neighbours(&self) -> impl Iterator<Item = &ViewedImage> {
        let before = self.current.checked_sub(1);
        let after = Some(self.current + 1);
        [before, after]
            .into_iter()
            .flatten()
            .filter_map(|index| self.images.get(index))
    }
}

/// Where an image laid in the description of a Task is said to come from.
const DESCRIPTION_ORIGIN: &str = "In the description";

/// The file among `files` at the same place as `image`, whatever their signatures.
fn same_file<'a>(image: &Attachment, files: &'a [Attachment]) -> Option<&'a Attachment> {
    files.iter().find(|file| file.address() == image.address())
}

/// The gallery of the Task `task_id` of `board`, from its description, the Attachments read so
/// far and the Comments of the selected Task, which are those of the Task the drawer or the sheet
/// shows.
pub fn task_gallery(board: &Board, task_id: &str) -> Option<Gallery> {
    let described = board
        .task(task_id)
        .map(clickup::Task::description_images)
        .unwrap_or_default();
    let reads = board.attachments();
    let comments = match board.comments() {
        CommentsState::Loaded(comments) => comments.as_slice(),
        CommentsState::Loading | CommentsState::Failed(_) => &[],
    };
    Gallery::of_task(
        &described,
        reads.of(task_id).unwrap_or_default(),
        reads.is_fresh(task_id),
        comments,
    )
}

#[cfg(test)]
mod tests {
    use clickup::User;

    use super::*;

    fn attachment(id: &str, extension: &str) -> Attachment {
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.{extension}"),
            extension: Some(extension.to_owned()),
            url: format!("https://attachments.example/{id}.{extension}"),
            thumbnail_url: None,
        }
    }

    fn comment(author: &str, images: Vec<Attachment>) -> Comment {
        Comment {
            id: format!("comment-{author}"),
            author: User {
                id: author.to_owned(),
                username: author.to_owned(),
                initials: None,
                color: None,
                avatar_url: None,
            },
            date: None,
            text: String::new(),
            images,
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    fn ids(gallery: &Gallery) -> Vec<&str> {
        gallery
            .images()
            .iter()
            .map(|image| image.cover().image_id().as_ref())
            .collect()
    }

    fn three_shots() -> Gallery {
        let attachments = [attachment("a", "png"), attachment("b", "png")];
        let comments = [comment("ana", vec![attachment("c", "jpg")])];
        Gallery::of_task(&[], &attachments, true, &comments).expect("images give a gallery")
    }

    #[test]
    fn a_task_without_an_image_has_no_gallery() {
        let comments = [comment("ana", Vec::new())];

        assert_eq!(
            Gallery::of_task(&[], &[attachment("spec", "pdf")], true, &comments),
            None
        );
    }

    #[test]
    fn the_gallery_holds_the_images_attached_then_those_of_the_comments() {
        let attachments = [attachment("spec", "pdf"), attachment("shot", "png")];
        let comments = [
            comment("ana", vec![attachment("mock", "jpg")]),
            comment("ben", vec![attachment("photo", "webp")]),
        ];

        let gallery = Gallery::of_task(&[], &attachments, true, &comments).expect("a gallery");

        assert_eq!(ids(&gallery), ["shot", "mock", "photo"]);
    }

    #[test]
    fn the_images_of_the_description_come_first_and_each_file_once() {
        let attachments = [attachment("shot", "png"), attachment("laid", "png")];
        let described = [Attachment::linked("https://attachments.example/laid.png")];

        let gallery = Gallery::of_task(&described, &attachments, true, &[]).expect("a gallery");

        assert_eq!(ids(&gallery), ["laid", "shot"]);
    }

    #[test]
    fn an_image_of_the_description_is_read_from_its_signed_attachment() {
        let signed = Attachment {
            url: "https://attachments.example/laid.png?token=x".to_owned(),
            ..attachment("laid", "png")
        };
        let described = [Attachment::linked("https://attachments.example/laid.png")];

        let gallery = Gallery::of_task(&described, std::slice::from_ref(&signed), true, &[])
            .expect("a gallery");

        assert_eq!(gallery.current().file_url().as_ref(), signed.url);
    }

    #[test]
    fn an_image_of_a_comment_says_who_wrote_it() {
        let gallery = three_shots().showing("c");

        assert_eq!(
            gallery.current().origin().map(SharedString::as_ref),
            Some("Comment by ana")
        );
    }

    #[test]
    fn the_gallery_opens_on_the_image_clicked() {
        assert_eq!(three_shots().showing("b").current_index(), 1);
    }

    #[test]
    fn the_gallery_opens_on_its_first_image_when_the_one_clicked_is_gone() {
        assert_eq!(three_shots().showing("gone").current_index(), 0);
    }

    #[test]
    fn the_first_image_has_none_before_it_and_the_last_none_after_it() {
        let first = three_shots();
        let last = three_shots().showing("c");

        assert_eq!((first.has_previous(), first.has_next()), (false, true));
        assert_eq!((last.has_previous(), last.has_next()), (true, false));
    }

    #[test]
    fn selecting_an_image_past_the_end_changes_nothing() {
        let mut gallery = three_shots();

        assert!(!gallery.select(3));
        assert_eq!(gallery.current_index(), 0);
    }

    #[test]
    fn the_images_either_side_of_the_one_shown_load_ahead() {
        let gallery = three_shots().showing("b");

        let neighbours: Vec<&str> = gallery
            .neighbours()
            .map(|image| image.cover().image_id().as_ref())
            .collect();

        assert_eq!(neighbours, ["a", "c"]);
    }
}
