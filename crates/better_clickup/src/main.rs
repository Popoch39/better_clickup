// The derive macros of gpui name the `gpui` crate, which this crate reaches through gpui-kit.
extern crate gpui_kit as gpui;

mod app;
mod components;
mod config;
mod features;
mod format;
mod preferences;
mod services;
mod session;
mod theme;

use std::sync::Arc;

use gpui_kit::{AppContext as _, QuitMode, TaskExt as _, TitlebarOptions, WindowOptions};

use crate::app::{AppAssets, RootView};
use crate::services::{ImageHttpClient, RuntimeBridge, SystemKeyring};
use crate::session::Session;

const WINDOW_TITLE: &str = "Better ClickUp";
/// Environment variable holding the Personal API Token to sign in with at startup.
const TOKEN_VARIABLE: &str = "CLICKUP_API_TOKEN";

fn main() -> anyhow::Result<()> {
    let runtime_bridge = RuntimeBridge::new()?;
    // Read once, kept in memory only: the token is never logged or written to disk.
    let token = std::env::var(TOKEN_VARIABLE).ok();
    let gateway_url = config::gateway_url(|name| std::env::var(name).ok());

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
        services::install_caches(cx);
        preferences::Preferences::install(cx);

        let session = cx.new(|cx| {
            let keyring = Arc::new(SystemKeyring::new(gateway_url.clone()));
            let mut session = Session::new(gateway_url).with_token_store(keyring);
            match &token {
                Some(token) => session.sign_in_with_token(token, cx),
                None => session.restore(cx),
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
