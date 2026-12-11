// The derive macros of gpui name the `gpui` crate, which this crate reaches through gpui-kit.
extern crate gpui_kit as gpui;

mod app;
mod components;
mod features;
mod format;
mod services;
mod session;
mod theme;

use std::sync::Arc;

use clickup::OAuthApp;
use gpui_kit::{AppContext as _, QuitMode, TaskExt as _, TitlebarOptions, WindowOptions};

use crate::app::{AppAssets, RootView};
use crate::services::{ImageHttpClient, RuntimeBridge};
use crate::session::Session;

const WINDOW_TITLE: &str = "Better ClickUp";
/// Environment variables holding the client id and the client secret of the OAuth App that users
/// sign in through.
const CLIENT_ID_VARIABLE: &str = "CLICKUP_CLIENT_ID";
const CLIENT_SECRET_VARIABLE: &str = "CLICKUP_CLIENT_SECRET";
/// Environment variable holding the Personal API Token to sign in with at startup.
const TOKEN_VARIABLE: &str = "CLICKUP_API_TOKEN";
/// Environment variable replacing the ClickUp API root, to run against a simulated server.
const BASE_URL_VARIABLE: &str = "CLICKUP_API_BASE_URL";

fn main() -> anyhow::Result<()> {
    let runtime_bridge = RuntimeBridge::new()?;
    // Read once, kept in memory only: the secrets are never logged or written to disk.
    let oauth_app = oauth_app_from_env();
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
        // Without its fonts the interface still draws, in the system's.
        if let Err(error) = theme::install(cx) {
            eprintln!("Could not register the embedded fonts: {error:#}");
        }
        features::bind_board_keys(cx);
        features::bind_command_palette_keys(cx);
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        runtime_bridge.install(cx);

        let session = cx.new(|cx| {
            let mut session = Session::new(oauth_app, base_url);
            if let Some(token) = &token {
                session.sign_in_with_token(token, cx);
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

/// The OAuth App named by the environment, when both its client id and its client secret are set.
fn oauth_app_from_env() -> Option<OAuthApp> {
    let variable = |name| {
        std::env::var(name)
            .ok()
            .filter(|value| !value.trim().is_empty())
    };
    Some(OAuthApp::new(
        variable(CLIENT_ID_VARIABLE)?,
        variable(CLIENT_SECRET_VARIABLE)?,
    ))
}
