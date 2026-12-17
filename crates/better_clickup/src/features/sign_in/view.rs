//! The sign-in screen: the form on the left and, in a window wide enough, the sample board on ink
//! on the right. Both are views the screen caches, so that what moves in one does not draw the
//! other again; the screen itself only lays them out.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    px, rgb,
};

use super::form::SignInForm;
use super::showcase::Showcase;
use crate::session::Session;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::palette::colors;

/// Below this width the window shows the form alone.
const SHOWCASE_MIN_WINDOW_WIDTH: f32 = 880.;

pub struct SignInView {
    form: Entity<SignInForm>,
    showcase: Entity<Showcase>,
}

impl SignInView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            form: cx.new(|cx| SignInForm::new(session, window, cx)),
            showcase: cx.new(Showcase::new),
        }
    }
}

impl Render for SignInView {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let wide = window.viewport_size().width >= px(SHOWCASE_MIN_WINDOW_WIDTH);
        h_flex()
            .size_full()
            .p(px(SHELL_GAP))
            .gap(px(SHELL_GAP))
            .bg(rgb(colors().background))
            .child(self.form.clone().cached(SignInForm::layout()))
            .when(wide, |screen| {
                screen.child(self.showcase.clone().cached(Showcase::layout()))
            })
    }
}
