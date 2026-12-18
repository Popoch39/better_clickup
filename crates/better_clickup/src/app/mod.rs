//! The application around the screens: the assets bundled in the binary and the content of the
//! main window.

mod assets;
#[cfg(debug_assertions)]
mod fps_counter;
#[cfg(debug_assertions)]
mod frame_rate;
mod launch_splash;
mod root_view;

pub use assets::{
    APP_ICON_PNG, AppAssets, CLICKUP_MARK_BOTTOM, CLICKUP_MARK_TOP, LIGHTSTACK_CAPSULES,
    LIGHTSTACK_CROSSINGS, PROGRESS_BAR, PriorityFlag, SHIMMER_BAND, ViewIcon,
};
pub use root_view::RootView;
