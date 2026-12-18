//! The configuration folder of the application, where what the user chose on this computer is
//! kept across launches: the Preferences, the Favorites and the List opened last.

use std::path::PathBuf;

/// The folder of the application in the configuration folder of the user.
const APPLICATION_FOLDER: &str = "better-clickup";

/// The configuration folder of the application, from the environment read through `lookup`:
/// `XDG_CONFIG_HOME` when it is set, else the configuration folder the system gives each user.
pub fn config_folder(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
    let user_config = set("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| system_config_folder(set))?;
    Some(user_config.join(APPLICATION_FOLDER))
}

/// Where the system keeps the configuration of the user.
fn system_config_folder(set: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        return set("APPDATA").map(PathBuf::from);
    }
    let home = PathBuf::from(set("HOME")?);
    if cfg!(target_os = "macos") {
        Some(home.join("Library").join("Application Support"))
    } else {
        Some(home.join(".config"))
    }
}
