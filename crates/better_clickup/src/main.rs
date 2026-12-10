use gpui_kit::{
    AppContext as _, Context, IntoElement, QuitMode, Render, TaskExt as _, TitlebarOptions, Window,
    WindowOptions, div,
};

const WINDOW_TITLE: &str = "Better ClickUp";

struct RootView;

impl Render for RootView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::LastWindowClosed);

        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| RootView)).detach_and_log_err(cx);
    });
}
