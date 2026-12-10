//! The icons embedded in the binary.

use std::borrow::Cow;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

// The default set of gpui-kit has no lock, which marks a private Space, no list, which stands for
// a List, no grid, the Spaces entry of the rail, and no door, which signs out. It has the
// chevrons of a Space row and the folder.
icon_assets!(ExtraIcons, [Lock, List, LayoutGrid, LogOut]);

/// The icons gpui-kit components draw, plus the few more this application uses.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        Ok(paths)
    }
}
