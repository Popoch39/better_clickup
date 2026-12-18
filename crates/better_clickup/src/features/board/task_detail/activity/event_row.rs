//! One thing that happened to a Task other than a Comment, as the Spatial activity shows it: a
//! small dot in the column of the avatars, a sentence in secondary text with who did it in
//! strong ink, and the time it happened on the right.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, relative, rgb,
};

use crate::components::status_dot;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The column of the avatars of the Comments, where the dot of an event stands.
const RAIL_WIDTH: f32 = 28.;
const DOT_SIDE: f32 = 8.;
const LINE_HEIGHT: f32 = 1.5;
/// Puts the dot in the middle of the first line of the sentence.
const DOT_TOP: f32 = SMALL_TEXT_SIZE * LINE_HEIGHT / 2. - DOT_SIDE / 2.;
/// The space between two words of the sentence, which wraps between them.
const WORD_GAP: f32 = 4.;
const STATUS_DOT_GAP: f32 = 5.;
/// Names a row of the activity other than a Comment to the tests that look for it.
pub const EVENT_SELECTOR: &str = "activity-event";

/// A Status named in the sentence, with the mark of its colour.
pub(super) struct StatusMark {
    pub(super) name: SharedString,
    pub(super) color: Hsla,
}

enum Event {
    /// `who` created the Task; none when ClickUp did not say who.
    Created {
        who: Option<SharedString>,
    },
    StatusChanged {
        from: StatusMark,
        to: StatusMark,
    },
}

#[derive(IntoElement)]
pub(super) struct EventRow {
    event: Event,
    /// "10:16 AM", unless the time cannot be placed on the local clock.
    time: Option<SharedString>,
    /// The space under the row.
    gap: f32,
}

impl EventRow {
    /// That `who` created the Task, at `time`, with `gap` under it.
    pub(super) fn created(who: Option<SharedString>, time: Option<SharedString>, gap: f32) -> Self {
        Self {
            event: Event::Created { who },
            time,
            gap,
        }
    }

    /// That the Task left the Status `from` for `to`, at `time`, with `gap` under it.
    pub(super) fn status_changed(
        from: StatusMark,
        to: StatusMark,
        time: Option<SharedString>,
        gap: f32,
    ) -> Self {
        Self {
            event: Event::StatusChanged { from, to },
            time,
            gap,
        }
    }
}

impl RenderOnce for EventRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let words = match self.event {
            Event::Created { who: Some(who) } => vec![strong(who), plain("created this task")],
            Event::Created { who: None } => vec![plain("This task was created")],
            Event::StatusChanged { from, to } => vec![
                plain("Status changed from"),
                status(from),
                plain("to"),
                status(to),
            ],
        };
        let time = self.time.map(|time| {
            div()
                .flex_none()
                .data_font()
                .text_color(rgb(colors().muted))
                .child(time)
        });
        h_flex()
            .items_start()
            .gap(px(10.))
            .pb(px(self.gap))
            .text_size(px(SMALL_TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT))
            .text_color(rgb(colors().text_secondary))
            .debug_selector(|| EVENT_SELECTOR.to_owned())
            .child(rail())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .children(words),
            )
            .children(time)
    }
}

/// The dot of the event, in the column of the avatars.
fn rail() -> Div {
    h_flex()
        .flex_none()
        .w(px(RAIL_WIDTH))
        .justify_center()
        .pt(px(DOT_TOP))
        .child(
            div()
                .size(px(DOT_SIDE))
                .rounded_full()
                .bg(rgb(colors().border_strong)),
        )
}

/// Words of the sentence, in secondary text.
fn plain(words: &'static str) -> AnyElement {
    div().mr(px(WORD_GAP)).child(words).into_any_element()
}

/// Who did it, in strong ink.
fn strong(who: SharedString) -> AnyElement {
    div()
        .mr(px(WORD_GAP))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors().ink))
        .child(who)
        .into_any_element()
}

/// A Status named in the sentence, after the mark of its colour.
fn status(mark: StatusMark) -> AnyElement {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(STATUS_DOT_GAP))
        .mr(px(WORD_GAP))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().ink))
        .child(status_dot(mark.color))
        .child(mark.name)
        .into_any_element()
}
