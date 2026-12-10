mod assets;
mod root_view;
mod runtime_bridge;
mod session;
mod sign_in_view;
mod spaces_view;

use gpui_kit::{AppContext as _, QuitMode, TaskExt as _, TitlebarOptions, WindowOptions};

use crate::assets::AppAssets;
use crate::root_view::RootView;
use crate::runtime_bridge::RuntimeBridge;
use crate::session::Session;

const WINDOW_TITLE: &str = "Better ClickUp";
/// Environment variable holding the Personal API Token to sign in with at startup.
const TOKEN_VARIABLE: &str = "CLICKUP_API_TOKEN";
/// Environment variable replacing the ClickUp API root, to run against a simulated server.
const BASE_URL_VARIABLE: &str = "CLICKUP_API_BASE_URL";

fn main() -> anyhow::Result<()> {
    let runtime_bridge = RuntimeBridge::new()?;
    // Read once, kept in memory only: the token is never logged or written to disk.
    let token = std::env::var(TOKEN_VARIABLE).ok();
    let base_url = std::env::var(BASE_URL_VARIABLE).ok();

    // The assets bundle the icons components draw, such as the spinner of a loading button.
    let application = gpui_kit::application().with_assets(AppAssets);
    application.run(move |cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        runtime_bridge.install(cx);

        let session = cx.new(|cx| {
            let mut session = Session::new(base_url);
            if let Some(token) = &token {
                session.sign_in(token, cx);
            }
            session
        });

        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| RootView::new(session, window, cx))
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}
