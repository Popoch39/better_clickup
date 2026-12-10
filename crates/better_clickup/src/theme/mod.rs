//! The design system every screen shares: the Spatial palette, type and shapes, how the
//! interface moves, and the gpui-kit theme built from them.

mod fonts;
mod kit_theme;
pub mod metrics;
pub mod motion;
pub mod palette;
pub mod typography;

pub use kit_theme::install;
