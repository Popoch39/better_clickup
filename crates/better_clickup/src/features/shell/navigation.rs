//! The navigation of the shell: the rail and the sidebar, down the left of the window. A view of
//! its own, cached by the shell: what changes inside it, such as a row easing under the pointer,
//! draws it again and not the Board view, and what changes in the Board view reuses it. It
//! keeps the scroll of the sidebar, which glides to a row the Session reveals.

use gpui_kit::component::h_flex;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, StyleRefinement, Styled as _,
    Subscription, Window, div, px,
};

use super::page::Page;
use super::rail::Rail;
use super::sidebar::{Sidebar, SidebarScroll};
use crate::favorites::Favorites;
use crate::inbox::Inbox;
use crate::session::{Revealed, Session, SessionState};
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};
use crate::theme::motion::{Entrance, SHELL_ENTRANCE, enter};

/// The rail slides in from the edge of the window as the shell comes in, and the sidebar rises a
/// beat after it.
const RAIL_ENTRANCE: Entrance = Entrance::slide(-16., SHELL_ENTRANCE, 0);
const SIDEBAR_ENTRANCE: Entrance = Entrance::rise(14., SHELL_ENTRANCE, 60);

pub(super) struct Navigation {
    session: Entity<Session>,
    /// The page the main area shows, which the rail marks and changes.
    page: Entity<Page>,
    /// The Favorites, which the sidebar shows and changes.
    favorites: Entity<Favorites>,
    /// The scroll of the sidebar, kept here: the sidebar is built again on each render.
    sidebar_scroll: SidebarScroll,
    /// Whether a Notification of the Inbox is unread, which the rail marks.
    unread: bool,
    _subscriptions: [Subscription; 5],
}

impl Navigation {
    pub(super) fn new(
        session: Entity<Session>,
        page: Entity<Page>,
        cx: &mut Context<Self>,
    ) -> Self {
        // A cached view draws again only once it is notified: reading the Session is not enough.
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        let row_revealed = cx.subscribe(&session, |navigation, _, Revealed(row), cx| {
            navigation.sidebar_scroll.reveal(row.clone());
            cx.notify();
        });
        let page_changed = cx.observe(&page, |_, _, cx| cx.notify());
        let favorites = Favorites::global(cx);
        let favorites_changed = cx.observe(&favorites, |_, _, cx| cx.notify());
        let inbox = Inbox::global(cx);
        let inbox_changed = cx.observe(&inbox, Self::follow_inbox);
        let unread = inbox.read(cx).unread_count() > 0;
        Self {
            session,
            page,
            favorites,
            unread,
            sidebar_scroll: SidebarScroll::new(),
            _subscriptions: [
                session_changed,
                row_revealed,
                page_changed,
                favorites_changed,
                inbox_changed,
            ],
        }
    }

    /// Draws the rail again only when the Inbox turns from all read to unread, or back.
    fn follow_inbox(&mut self, inbox: Entity<Inbox>, cx: &mut Context<Self>) {
        let unread = inbox.read(cx).unread_count() > 0;
        if unread != self.unread {
            self.unread = unread;
            cx.notify();
        }
    }

    /// Where the navigation lies in the shell: as wide as the rail and the sidebar, as high as
    /// the window. A cached view is laid out from this style, not from its content.
    pub(super) fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w(px(RAIL_WIDTH + SIDEBAR_WIDTH))
            .h_full()
    }
}

impl Render for Navigation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sidebar_scroll.advance(window, cx);
        let SessionState::SignedIn { user, .. } = self.session.read(cx).state() else {
            // Only a Session has a shell; the root shows the sign-in screen meanwhile.
            return div().into_any_element();
        };
        // As the shell comes in, the rail slides in from the edge and the sidebar rises after it.
        let rail = div().flex_none().h_full().child(Rail::new(
            &self.session,
            user,
            &self.page,
            self.unread,
            cx,
        ));
        let sidebar = div().flex().flex_1().min_w_0().h_full().child(Sidebar::new(
            &self.session,
            &self.favorites,
            &self.sidebar_scroll,
        ));
        h_flex()
            .size_full()
            .py(px(SHELL_GAP))
            .child(enter(rail, "rail-entrance", RAIL_ENTRANCE))
            .child(enter(sidebar, "sidebar-entrance", SIDEBAR_ENTRANCE))
            .into_any_element()
    }
}
