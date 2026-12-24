// A release build on Windows is a GUI program: launched from the Explorer or the Start menu, it
// opens no console window beside its own. Debug builds keep the console, for what they print.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The derive macros of gpui name the `gpui` crate, which this crate reaches through gpui-kit.
extern crate gpui_kit as gpui;

mod app;
mod components;
mod config;
mod favorites;
mod features;
mod fold;
mod format;
mod inbox;
mod preferences;
mod services;
mod session;
mod theme;
mod updates;

use std::sync::Arc;

use gpui_kit::{
    App, AppContext as _, Entity, QuitMode, TaskExt as _, TitlebarOptions, WindowOptions,
};

use crate::app::{APP_ICON_PNG, AppAssets, RootView};
use crate::inbox::Inbox;
use crate::services::{ImageHttpClient, RuntimeBridge, SystemKeyring};
use crate::session::{
    CAUGHT_UP_TAG, MARK_AS_READ_ACTION, Session, last_list_file, last_watch_file,
};

const WINDOW_TITLE: &str = "Better ClickUp";
/// The application id the desktop matches the window with: the name of the desktop entry the
/// Linux packages install, and the bundle identifier of the macOS app.
const APP_ID: &str = "io.github.popoch39.BetterClickUp";
/// Environment variable holding the Personal API Token to sign in with at startup.
const TOKEN_VARIABLE: &str = "CLICKUP_API_TOKEN";

fn main() -> anyhow::Result<()> {
    let runtime_bridge = RuntimeBridge::new()?;
    // Read once: the token and the client secret are never logged.
    let token = std::env::var(TOKEN_VARIABLE).ok();
    let environment = |name: &str| std::env::var(name).ok();
    let oauth_app = config::oauth_app(environment);
    let api_base_url = config::api_base_url(environment);

    let image_http = ImageHttpClient::new(runtime_bridge.handle())?;

    // The assets bundle the icons components draw, such as the spinner of a loading button.
    // gpui has no HTTP client of its own: this one lets it load remote images.
    let application = gpui_kit::application()
        .with_assets(AppAssets)
        .with_http_client(Arc::new(image_http));
    application.run(move |cx| {
        theme::animation_clock::record_animation_epoch(cx);
        gpui_kit::init(cx);
        preferences::Preferences::install(cx);
        favorites::Favorites::install(cx);
        inbox::Inbox::install(cx);
        // Without its fonts the interface still draws, in the system's.
        let chosen_theme = preferences::Preferences::global(cx).read(cx).theme();
        if let Err(error) = theme::install(chosen_theme, cx) {
            eprintln!("Could not register the embedded fonts: {error:#}");
        }
        theme::follow_preferences(cx);
        features::bind_board_keys(cx);
        features::bind_date_picker_keys(cx);
        features::bind_priority_menu_keys(cx);
        features::bind_task_text_editor_keys(cx);
        features::bind_comment_composer_keys(cx);
        features::bind_task_sheet_keys(cx);
        features::bind_assignee_menu_keys(cx);
        features::bind_tag_menu_keys(cx);
        features::bind_status_menu_keys(cx);
        features::bind_field_menu_keys(cx);
        features::bind_filter_menu_keys(cx);
        features::bind_new_task_sheet_keys(cx);
        features::bind_command_palette_keys(cx);
        features::bind_image_viewer_keys(cx);
        features::bind_toast_keys(cx);
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        // Before any desktop notification: Linux names the app it comes from with it.
        cx.set_app_identity(APP_ID, WINDOW_TITLE);
        runtime_bridge.install(cx);
        features::send_waiting_before_quitting(cx);
        updates::UpdateCheck::check_automatically(cx);
        services::install_caches(cx);

        let session = cx.new(|cx| {
            let mut session = Session::new(oauth_app, api_base_url)
                .with_credential_store(Arc::new(SystemKeyring));
            if let Some(file) = last_list_file(|name| std::env::var(name).ok()) {
                session = session.with_last_list_file(file);
            }
            if let Some(file) = last_watch_file(|name| std::env::var(name).ok()) {
                session = session.with_last_watch_file(file);
            }
            match &token {
                Some(token) => session.sign_in_with_token(token, cx),
                None => session.restore(cx),
            }
            session
        });

        open_notified_tasks(session.clone(), cx);

        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..TitlebarOptions::default()
            }),
            app_id: Some(APP_ID.to_owned()),
            icon: window_icon(),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            features::send_waiting_before_closing(window, cx);
            cx.new(|cx| RootView::new(session, window, cx))
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}

/// Opens the Task of a desktop notification the user clicks, or the Inbox for the summary of the
/// Notifications missed while the app was closed, with the window brought to the front; its "Mark as read" button marks it read and leaves the app where it is.
fn open_notified_tasks(session: Entity<Session>, cx: &mut App) {
    cx.on_system_notification_response(move |response, cx| {
        match response.action_id.as_deref() {
            Some(MARK_AS_READ_ACTION) => {
                Inbox::global(cx).update(cx, |inbox, cx| inbox.mark_read(&response.tag, cx));
            }
            // A button of a later version that this one does not know.
            Some(_) => {}
            None => {
                session.update(cx, |session, cx| {
                    if response.tag == CAUGHT_UP_TAG {
                        session.open_inbox(cx);
                    } else {
                        session.open_notification(&response.tag, cx);
                    }
                });
                bring_window_to_front(cx);
            }
        }
    });
}

fn bring_window_to_front(cx: &mut App) {
    cx.activate(true);
    if let Some(window) = cx.windows().first() {
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
    }
}

/// The icon of the window on X11. Wayland takes it from the desktop entry `APP_ID` names, macOS
/// and Windows from the bundle and the executable. Without it the window keeps the default one.
fn window_icon() -> Option<Arc<image::RgbaImage>> {
    match image::load_from_memory_with_format(APP_ICON_PNG, image::ImageFormat::Png) {
        Ok(icon) => Some(Arc::new(icon.into_rgba8())),
        Err(error) => {
            eprintln!("Could not read the icon of the window: {error}");
            None
        }
    }
}
