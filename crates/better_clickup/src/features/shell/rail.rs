//! The rail down the left edge of the shell: the logo, the Home and the Spaces entries, the Inbox
//! entry with a dot while a Notification is unread, the Preferences entry, and the Authorized
//! User's avatar, which opens a menu to sign out. The entry of the page the main area shows is in
//! ink.

use std::time::Duration;

use clickup::AuthorizedUser;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    Anchor, App, Div, Entity, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::page::{Page, go_to};
use crate::components::{AppLogo, Avatar, HoverSurface};
use crate::features::toasts::once_sent;
use crate::session::Session;
use crate::theme::metrics::{RADIUS_CARD, RAIL_WIDTH};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// The side of a rail button, and of the icon in it.
const BUTTON_SIDE: f32 = 44.;
const ICON_SIZE: f32 = 20.;
const AVATAR_SIDE: f32 = 32.;
/// The unread dot of the Inbox entry, near its top right corner, ringed with the shell's ground.
const UNREAD_DOT_SIDE: f32 = 8.;
const UNREAD_DOT_INSET: f32 = 9.;
const UNREAD_DOT_RING: f32 = 2.;
const MENU_MIN_WIDTH: f32 = 180.;
/// The logo builds in as the rail ends sliding in with the rest of the shell.
const LOGO_BUILD_IN_DELAY: Duration = Duration::from_millis(140);

#[derive(IntoElement)]
pub(super) struct Rail {
    session: Entity<Session>,
    page: Entity<Page>,
    shown: Page,
    /// Whether a Notification of the Inbox is unread.
    unread: bool,
    username: SharedString,
    avatar: Avatar,
}

impl Rail {
    pub(super) fn new(
        session: &Entity<Session>,
        user: &AuthorizedUser,
        page: &Entity<Page>,
        unread: bool,
        cx: &App,
    ) -> Self {
        Self {
            session: session.clone(),
            page: page.clone(),
            shown: *page.read(cx),
            unread,
            username: user.username.clone().into(),
            avatar: Avatar::for_user(user, px(AVATAR_SIDE)),
        }
    }

    /// The entry of the page `to`, in ink while the main area shows it.
    fn page_entry(&self, to: Page) -> HoverSurface {
        page_entry(&self.session, &self.page, self.shown, to)
    }
}

impl RenderOnce for Rail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The dot fades in and out rather than popping.
        let unread = ease_control(
            "rail-inbox-unread",
            f32::from(u8::from(self.unread)),
            window,
            cx,
        );
        v_flex()
            .flex_none()
            .w(px(RAIL_WIDTH))
            .h_full()
            .items_center()
            .gap(px(6.))
            .pt(px(4.))
            .child(
                div()
                    .mb(px(14.))
                    .child(AppLogo::new().build_in("rail-logo", LOGO_BUILD_IN_DELAY)),
            )
            .child(self.page_entry(Page::Home))
            .child(self.page_entry(Page::Spaces))
            .child(self.page_entry(Page::Inbox).child(unread_dot(unread)))
            .child(div().flex_1())
            .child(self.page_entry(Page::Preferences))
            .child(account(self.session, self.username, self.avatar))
    }
}

/// A square button of the rail.
fn rail_button(id: &'static str) -> HoverSurface {
    HoverSurface::new(id, px(RADIUS_CARD))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BUTTON_SIDE))
}

/// The entry of the page `to`, in ink while it is the page `shown`, which goes to it. Going to
/// the Spaces opens the List an earlier launch kept, when the Session still has it to open.
fn page_entry(
    session: &Entity<Session>,
    page: &Entity<Page>,
    shown: Page,
    to: Page,
) -> HoverSurface {
    let (id, icon) = match to {
        Page::Home => ("rail-home", IconName::House),
        Page::Spaces => ("rail-spaces", IconName::LayoutGrid),
        Page::Inbox => ("rail-inbox", IconName::Inbox),
        Page::Preferences => ("rail-preferences", IconName::Settings),
    };
    let session = session.clone();
    let page = page.clone();
    rail_button(id)
        .ink(shown == to)
        .on_click(move |_, _, cx| {
            if to == Page::Spaces {
                session.update(cx, |session, cx| session.reopen_last_list(cx));
            }
            go_to(&page, to, cx);
        })
        .child(Icon::new(icon).size(px(ICON_SIZE)))
}

/// The accent dot of the Inbox entry, as visible as `shown`.
fn unread_dot(shown: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    let ring: Hsla = rgb(colors().background).into();
    div()
        .absolute()
        .top(px(UNREAD_DOT_INSET))
        .right(px(UNREAD_DOT_INSET))
        .size(px(UNREAD_DOT_SIDE + 2. * UNREAD_DOT_RING))
        .rounded_full()
        .border(px(UNREAD_DOT_RING))
        .border_color(ring.opacity(shown))
        .bg(accent.opacity(shown))
}

/// The Authorized User's avatar. Its menu names them and signs out, once the actions waiting for
/// their Undo toast are sent.
fn account(session: Entity<Session>, username: SharedString, avatar: Avatar) -> impl IntoElement {
    rail_button("rail-account")
        .mb(px(4.))
        .child(avatar)
        .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
            let session = session.clone();
            menu.min_w(px(MENU_MIN_WIDTH))
                .label(username.clone())
                .separator()
                .item(
                    PopupMenuItem::new("Sign out")
                        .icon(IconName::LogOut)
                        .on_click(move |_, _, cx| {
                            let session = session.clone();
                            once_sent(cx, move |cx| {
                                session.update(cx, |session, cx| session.sign_out(cx));
                            });
                        }),
                )
        })
}
