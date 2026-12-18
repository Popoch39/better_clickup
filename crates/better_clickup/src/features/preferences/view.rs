//! The view of the Preferences page: its title, a panel per preference with the choices it
//! offers, then the Updates panel. A view of its own, cached by the shell: a choice easing under the pointer draws the
//! page again, and not the navigation beside it.

use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    Subscription, Window, div, px, relative, rgb,
};

use super::choice_card::ChoiceCard;
use super::opening_preview::opening_preview;
use super::panel::panel;
use super::theme_preview::theme_preview;
use super::updates_panel::updates_panel;
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::Theme;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;
use crate::updates::UpdateCheck;

/// The widest the page grows: the choices read best side by side, not stretched.
const PAGE_MAX_WIDTH: f32 = 760.;
const TITLE_SIZE: f32 = 28.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
const CHOICE_GAP: f32 = 12.;

pub struct PreferencesView {
    preferences: Entity<Preferences>,
    update_check: Entity<UpdateCheck>,
    /// The version of this build, read once.
    version: SharedString,
    _preferences_changed: Subscription,
    _update_check_changed: Subscription,
}

impl PreferencesView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let preferences = Preferences::global(cx);
        // A cached view draws again only once it is notified: reading the Preferences is not
        // enough.
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let update_check = UpdateCheck::global(cx);
        let update_check_changed = cx.observe(&update_check, |_, _, cx| cx.notify());
        let version = update_check.read(cx).current().to_string().into();
        Self {
            preferences,
            update_check,
            version,
            _preferences_changed: preferences_changed,
            _update_check_changed: update_check_changed,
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
        let preferences = self.preferences.read(cx);
        let (theme, opening) = (preferences.theme(), preferences.task_opening());
        let notifications_on = preferences.notifications_on();
        let update_state = self.update_check.read(cx).state();
        let page = v_flex()
            .gap(px(18.))
            .max_w(px(PAGE_MAX_WIDTH))
            .text_color(rgb(colors().ink))
            .child(header())
            .child(theme_panel(theme, &self.preferences))
            .child(task_opening_panel(opening, &self.preferences))
            .child(notifications_panel(notifications_on, &self.preferences))
            .child(updates_panel(
                self.version.clone(),
                update_state,
                &self.update_check,
            ));
        // A window shorter than the page scrolls it, so that the Updates panel stays in reach.
        div()
            .id("preferences-page")
            .size_full()
            .overflow_y_scroll()
            .child(page)
    }
}

/// The title of the page, and what the Preferences are.
fn header() -> Div {
    let title = div()
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child("Preferences");
    v_flex().gap(px(4.)).pt(px(4.)).child(title).child(
        div()
            .text_color(rgb(colors().muted))
            .child("Kept on this computer, whichever account is signed in."),
    )
}

/// The Theme the interface draws in, one choice per Theme, the one `chosen` ringed.
fn theme_panel(chosen: Theme, preferences: &Entity<Preferences>) -> Div {
    let choices = h_flex()
        .flex_wrap()
        .items_stretch()
        .gap(px(CHOICE_GAP))
        .children(
            Theme::ALL
                .into_iter()
                .map(|theme| theme_choice(theme, chosen == theme, preferences)),
        );
    panel("Theme", "The colours the whole app draws in.").child(choices)
}

/// The choice of `theme`, `chosen` or not, which a click makes the one.
fn theme_choice(theme: Theme, chosen: bool, preferences: &Entity<Preferences>) -> ChoiceCard {
    let (id, title, hint) = match theme {
        Theme::Light => ("theme-light", "Light", "Bright and crisp."),
        Theme::Carbon => ("theme-carbon", "Carbon", "Cold graphite."),
        Theme::Obsidian => ("theme-obsidian", "Obsidian", "Near black glass."),
        Theme::Midnight => ("theme-midnight", "Midnight", "Night blue, coral."),
        Theme::Ember => ("theme-ember", "Ember", "Warm charcoal."),
        Theme::Spectral => ("theme-spectral", "Spectral", "Violet dusk, flat inks."),
    };
    let preferences = preferences.clone();
    ChoiceCard::new(id, title, hint, theme_preview(theme))
        .compact()
        .chosen(chosen)
        .on_click(move |_, _, cx| {
            preferences.update(cx, |preferences, cx| preferences.set_theme(theme, cx));
        })
}

/// Whether new Comments that concern the user are told on the desktop, with the switch that
/// turns them `on` or off.
fn notifications_panel(on: bool, preferences: &Entity<Preferences>) -> Div {
    let preferences = preferences.clone();
    let switch = Switch::new("notifications-switch")
        .checked(on)
        .color(rgb(colors().accent))
        .accessibility_label("Desktop notifications")
        .on_change(move |on, _, cx| {
            let on = *on;
            preferences.update(cx, |preferences, cx| {
                preferences.set_notifications_on(on, cx)
            });
        });
    let row = h_flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .text_color(rgb(colors().text_secondary))
                .child("Desktop notifications"),
        )
        .child(switch);
    panel(
        "Notifications",
        "A new Comment that Mentions you, from any Workspace. Off, nothing is told.",
    )
    .child(row)
}

/// Where a Task opens: the drawer or the sheet, the one `chosen` ringed.
fn task_opening_panel(chosen: TaskOpening, preferences: &Entity<Preferences>) -> Div {
    // The choices of a row are as high as one another, whatever the length of their hints.
    let choices = h_flex()
        .flex_wrap()
        .items_stretch()
        .gap(px(CHOICE_GAP))
        .children(
            TaskOpening::ALL
                .into_iter()
                .map(|opening| task_opening_choice(opening, chosen == opening, preferences)),
        );
    panel(
        "Open a Task in",
        "Where a Task opens, from its card or from the Command palette.",
    )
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
