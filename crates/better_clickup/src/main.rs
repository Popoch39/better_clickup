// The derive macros of gpui name the `gpui` crate, which this crate reaches through gpui-kit.
extern crate gpui_kit as gpui;

mod assets;
mod avatar_image;
mod failure_message;
mod hover_row;
mod image_http;
mod motion;
mod root_view;
mod runtime_bridge;
mod session;
mod sign_in_view;
mod skeleton;
mod space_content;
mod space_marker;
mod spaces_view;

use std::sync::Arc;

use gpui_kit::{AppContext as _, QuitMode, TaskExt as _, TitlebarOptions, WindowOptions};

use crate::assets::AppAssets;
use crate::image_http::ImageHttpClient;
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

    let image_http = ImageHttpClient::new(runtime_bridge.handle())?;

    // The assets bundle the icons components draw, such as the spinner of a loading button.
    // gpui has no HTTP client of its own: this one lets it load remote images.
    let application = gpui_kit::application()
        .with_assets(AppAssets)
        .with_http_client(Arc::new(image_http));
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
