//! The design system every screen shares: the Spatial palette in each Theme, type and shapes,
//! how the interface moves, and the gpui-kit theme built from them.

pub mod animation_clock;
mod fonts;
mod kit_theme;
pub mod metrics;
pub mod motion;
pub mod palette;
mod palettes;
mod themes;
pub mod typography;

pub use kit_theme::{follow_preferences, install};
pub use themes::Theme;
