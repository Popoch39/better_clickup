//! The view of the Preferences page: its title, then a panel per preference with the choices it
//! offers. A view of its own, cached by the shell: a choice easing under the pointer draws the
//! page again, and not the navigation beside it.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Context, Div, Entity, FontWeight, IntoElement, ParentElement as _, Render, StyleRefinement,
    Styled as _, Subscription, Window, div, px, relative, rgb,
};

use super::choice_card::ChoiceCard;
use super::opening_preview::opening_preview;
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::palette::{BORDER, INK, MUTED, SURFACE};
use crate::theme::typography::Typography as _;

/// The widest the page grows: the choices read best side by side, not stretched.
const PAGE_MAX_WIDTH: f32 = 760.;
const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const PANEL_TITLE_SIZE: f32 = 15.;
const PANEL_PADDING: f32 = 24.;
const CHOICE_GAP: f32 = 12.;

pub struct PreferencesView {
    preferences: Entity<Preferences>,
    _preferences_changed: Subscription,
}

impl PreferencesView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let preferences = Preferences::global(cx);
        // A cached view draws again only once it is notified: reading the Preferences is not
        // enough.
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        Self {
            preferences,
            _preferences_changed: preferences_changed,
        }
    }

    /// Where the page lies in the main area: all of it. A cached view is laid out from this
    /// style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().size_full()
    }
}

impl Render for PreferencesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opening = self.preferences.read(cx).task_opening();
        v_flex()
            .size_full()
            .gap(px(18.))
            .max_w(px(PAGE_MAX_WIDTH))
            .text_color(rgb(INK))
            .child(header())
            .child(task_opening_panel(opening, &self.preferences))
    }
}

/// The title of the page, and what the Preferences are.
fn header() -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child("Preferences");
    v_flex().gap(px(4.)).pt(px(4.)).child(title).child(
        div()
            .text_color(rgb(MUTED))
            .child("Kept on this computer, whichever account is signed in."),
    )
}

/// Where a Task opens: the drawer or the sheet, the one `chosen` ringed.
fn task_opening_panel(chosen: TaskOpening, preferences: &Entity<Preferences>) -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(PANEL_TITLE_SIZE))
        .child("Open a Task in");
    let hint = div()
        .text_color(rgb(MUTED))
        .child("Where a Task opens, from its card or from the Command palette.");
    let choices = h_flex().flex_wrap().gap(px(CHOICE_GAP)).children(
        TaskOpening::ALL
            .into_iter()
            .map(|opening| task_opening_choice(opening, chosen == opening, preferences)),
    );
    v_flex()
        .gap(px(18.))
        .p(px(PANEL_PADDING))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(RADIUS_PANEL))
        .child(v_flex().gap(px(4.)).child(title).child(hint))
        .child(choices)
}

/// The choice of `opening`, `chosen` or not, which a click makes the one.
fn task_opening_choice(
    opening: TaskOpening,
    chosen: bool,
    preferences: &Entity<Preferences>,
) -> ChoiceCard {
    let (id, title, hint) = match opening {
        TaskOpening::Drawer => (
            "task-opening-drawer",
            "Side drawer",
            "Slides in at the right, the board still in view.",
        ),
        TaskOpening::Sheet => (
            "task-opening-sheet",
            "Centered sheet",
            "Opens over the dimmed window, with room for the cover and the Comments.",
        ),
    };
    let preferences = preferences.clone();
    ChoiceCard::new(id, title, hint, opening_preview(opening))
        .chosen(chosen)
        .on_click(move |_, _, cx| {
            preferences.update(cx, |preferences, cx| {
                preferences.set_task_opening(opening, cx);
            });
        })
}
