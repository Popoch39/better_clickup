//! The view of the Inbox page. A view of its own, cached by the shell: a row easing under the
//! pointer draws the page again, and not the navigation beside it.

use std::time::SystemTime;

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window,
    div, px, rgb,
};

use super::row::InboxRow;
use crate::components::{Button, ButtonKind, EmptyState};
use crate::inbox::Inbox;
use crate::session::Session;
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// The widest the card grows: a row reads best on one line, not stretched.
const PAGE_MAX_WIDTH: f32 = 760.;
const TITLE_SIZE: f32 = 18.;
const NEW_PILL_SIZE: f32 = 12.;
const MARK_ALL_HEIGHT: f32 = 30.;

pub struct InboxPage {
    session: Entity<Session>,
    inbox: Entity<Inbox>,
    _inbox_changed: Subscription,
}

impl InboxPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let inbox = Inbox::global(cx);
        // A cached view draws again only once it is notified: reading the Inbox is not enough.
        let inbox_changed = cx.observe(&inbox, |_, _, cx| cx.notify());
        Self {
            session,
            inbox,
            _inbox_changed: inbox_changed,
        }
    }

    /// Where the page lies in the main area: all of it. A cached view is laid out from this
    /// style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().size_full()
    }

    /// The Notifications, the newest first.
    fn rows(&self, cx: &Context<Self>) -> Div {
        let now = SystemTime::now();
        let rows = self
            .inbox
            .read(cx)
            .entries()
            .iter()
            .map(|entry| InboxRow::new(entry, &self.session, now));
        v_flex().gap(px(2.)).children(rows)
    }
}

impl Render for InboxPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inbox = self.inbox.read(cx);
        if inbox.entries().is_empty() {
            return div().size_full().child(EmptyState::new(
                IconName::Inbox,
                "Your Inbox is empty",
                "When someone mentions you in a Comment, it lands here.",
            ));
        }
        let card = v_flex()
            .max_w(px(PAGE_MAX_WIDTH))
            .gap(px(14.))
            .py(px(18.))
            .px(px(20.))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .text_color(rgb(colors().ink))
            .child(header(inbox.unread_count(), &self.inbox))
            .child(self.rows(cx));
        // A window shorter than the Inbox scrolls it.
        div().size_full().child(
            div()
                .id("inbox-page")
                .size_full()
                .overflow_y_scroll()
                .child(card),
        )
    }
}

/// "Inbox", how many Notifications are `unread` while some are, and "Mark all read".
fn header(unread: usize, inbox: &Entity<Inbox>) -> Div {
    let title = div()
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .child("Inbox");
    let inbox = inbox.clone();
    let mark_all = Button::new("inbox-mark-all-read", ButtonKind::Ghost, "Mark all read")
        .height(MARK_ALL_HEIGHT)
        .hug()
        .on_click(move |_, _, cx| inbox.update(cx, |inbox, cx| inbox.mark_all_read(cx)));
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(title)
        .children((unread > 0).then(|| new_pill(unread)))
        .child(div().flex_1())
        .children((unread > 0).then_some(mark_all))
}

/// "{n} new", on ink.
fn new_pill(unread: usize) -> Div {
    div()
        .flex_none()
        .px(px(9.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(colors().ink))
        .text_color(rgb(colors().on_ink))
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(NEW_PILL_SIZE))
        .child(format!("{unread} new"))
}
