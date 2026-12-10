//! The rail down the left edge of the shell: the logo, the Spaces entry, and the Authorized User's
//! avatar, which opens a menu to sign out.

use clickup::AuthorizedUser;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    Anchor, App, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::components::{AppLogo, Avatar, HoverSurface};
use crate::format::initials;
use crate::session::Session;
use crate::theme::metrics::{RADIUS_CARD, RAIL_WIDTH};
use crate::theme::palette::TEXT_SECONDARY;

/// The side of a rail button, and of the icon in it.
const BUTTON_SIDE: f32 = 44.;
const ICON_SIZE: f32 = 20.;
const AVATAR_SIDE: f32 = 32.;
const MENU_MIN_WIDTH: f32 = 180.;

#[derive(IntoElement)]
pub(super) struct Rail {
    session: Entity<Session>,
    username: SharedString,
    avatar: Avatar,
}

impl Rail {
    pub(super) fn new(session: &Entity<Session>, user: &AuthorizedUser) -> Self {
        let user_initials = user
            .initials
            .clone()
            .map(SharedString::from)
            .unwrap_or_else(|| initials(&user.username));
        Self {
            session: session.clone(),
            username: user.username.clone().into(),
            avatar: Avatar::new(user_initials, px(AVATAR_SIDE))
                .color(user.color.as_deref())
                .picture(user.avatar_url.as_deref()),
        }
    }
}

impl RenderOnce for Rail {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex()
            .flex_none()
            .w(px(RAIL_WIDTH))
            .h_full()
            .items_center()
            .gap(px(6.))
            .pt(px(4.))
            .child(div().mb(px(14.)).child(AppLogo))
            .child(spaces_entry())
            .child(div().flex_1())
            .child(account(self.session, self.username, self.avatar))
    }
}

/// A square button of the rail.
fn rail_button(id: &'static str) -> HoverSurface {
    HoverSurface::new(id, px(RADIUS_CARD))
        .foreground(rgb(TEXT_SECONDARY))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BUTTON_SIDE))
}

/// The Spaces entry, the one place of the app so far, in ink as the current one.
fn spaces_entry() -> HoverSurface {
    rail_button("rail-spaces")
        .ink(true)
        .child(Icon::new(IconName::LayoutGrid).size(px(ICON_SIZE)))
}

/// The Authorized User's avatar. Its menu names them and signs out.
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
                            session.update(cx, |session, cx| session.sign_out(cx));
                        }),
                )
        })
}
