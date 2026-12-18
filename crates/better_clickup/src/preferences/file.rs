//! The file the Preferences are kept in: where it lies, and what it holds, as JSON. A file that is
//! missing or does not read gives the default of every choice; a choice it does not know is left
//! at its default.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::list_layout::ListLayout;
use super::task_opening::TaskOpening;
use crate::services::config_folder;
use crate::theme::Theme;

const FILE_NAME: &str = "preferences.json";
/// The key of where a Task opens, and its values.
const TASK_OPENING_KEY: &str = "task_opening";
const DRAWER: &str = "drawer";
const SHEET: &str = "sheet";
/// The key of how the open List lays out its Tasks, and its values.
const LIST_LAYOUT_KEY: &str = "list_layout";
const BOARD: &str = "board";
const LIST: &str = "list";
/// The key of whether Notifications are switched on, a boolean.
const NOTIFICATIONS_KEY: &str = "notifications";
/// The key of the Theme the interface draws in, and its values.
const THEME_KEY: &str = "theme";
const LIGHT: &str = "light";
const CARBON: &str = "carbon";
const OBSIDIAN: &str = "obsidian";
const MIDNIGHT: &str = "midnight";
const EMBER: &str = "ember";
const SPECTRAL: &str = "spectral";

/// Every choice of the Preferences, as the file keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Choices {
    pub(super) task_opening: TaskOpening,
    pub(super) list_layout: ListLayout,
    pub(super) theme: Theme,
    /// Whether the watch tells of new Notifications: on until the user switches it off.
    pub(super) notifications: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            task_opening: TaskOpening::default(),
            list_layout: ListLayout::default(),
            theme: Theme::default(),
            notifications: true,
        }
    }
}

/// The file of the Preferences, from the environment read through `lookup`; none when the
/// environment names no configuration folder.
pub(super) fn preferences_file(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_folder(lookup).map(|folder| folder.join(FILE_NAME))
}

/// What `file` keeps; the defaults when it is missing or does not read.
pub(super) fn read_choices(file: &Path) -> Choices {
    std::fs::read(file)
        .map(|content| decode(&content))
        .unwrap_or_default()
}

/// The choices `content` holds, each at its default where it holds none that reads.
pub(super) fn decode(content: &[u8]) -> Choices {
    let Ok(value) = serde_json::from_slice::<Value>(content) else {
        return Choices::default();
    };
    let task_opening = match value.get(TASK_OPENING_KEY).and_then(Value::as_str) {
        Some(DRAWER) => TaskOpening::Drawer,
        // The default, as is a value written by a later version that this one does not know.
        _ => TaskOpening::Sheet,
    };
    let list_layout = match value.get(LIST_LAYOUT_KEY).and_then(Value::as_str) {
        Some(LIST) => ListLayout::List,
        _ => ListLayout::Board,
    };
    let theme = match value.get(THEME_KEY).and_then(Value::as_str) {
        Some(CARBON) => Theme::Carbon,
        Some(OBSIDIAN) => Theme::Obsidian,
        Some(MIDNIGHT) => Theme::Midnight,
        Some(EMBER) => Theme::Ember,
        Some(SPECTRAL) => Theme::Spectral,
        _ => Theme::Light,
    };
    let notifications = value
        .get(NOTIFICATIONS_KEY)
        .and_then(Value::as_bool)
        .unwrap_or(true);
    Choices {
        task_opening,
        list_layout,
        theme,
        notifications,
    }
}

/// `choices`, as the file keeps them.
pub(super) fn encode(choices: Choices) -> Vec<u8> {
    let task_opening = match choices.task_opening {
        TaskOpening::Drawer => DRAWER,
        TaskOpening::Sheet => SHEET,
    };
    let list_layout = match choices.list_layout {
        ListLayout::Board => BOARD,
        ListLayout::List => LIST,
    };
    let theme = match choices.theme {
        Theme::Light => LIGHT,
        Theme::Carbon => CARBON,
        Theme::Obsidian => OBSIDIAN,
        Theme::Midnight => MIDNIGHT,
        Theme::Ember => EMBER,
        Theme::Spectral => SPECTRAL,
    };
    let content = json!({
        TASK_OPENING_KEY: task_opening,
        LIST_LAYOUT_KEY: list_layout,
        THEME_KEY: theme,
        NOTIFICATIONS_KEY: choices.notifications,
    });
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&content).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(variables: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            variables
                .iter()
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn the_file_is_in_the_xdg_config_home_when_it_is_set() {
        let file = preferences_file(environment(&[
            ("XDG_CONFIG_HOME", "/config"),
            ("HOME", "/home/me"),
        ]));

        assert_eq!(
            file,
            Some(PathBuf::from("/config/better-clickup/preferences.json"))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_file_is_in_the_home_of_the_user_otherwise() {
        let file = preferences_file(environment(&[
            ("XDG_CONFIG_HOME", " "),
            ("HOME", "/home/me"),
        ]));

        assert_eq!(
            file,
            Some(PathBuf::from(
                "/home/me/.config/better-clickup/preferences.json"
            ))
        );
    }

    #[test]
    fn there_is_no_file_when_the_environment_names_no_folder() {
        assert_eq!(preferences_file(environment(&[])), None);
    }

    #[test]
    fn the_choices_kept_read_back_as_they_were() {
        let choices = Choices {
            task_opening: TaskOpening::Drawer,
            list_layout: ListLayout::List,
            theme: Theme::Midnight,
            notifications: false,
        };

        assert_eq!(decode(&encode(choices)), choices);
    }

    #[test]
    fn every_theme_reads_back_as_it_was_kept() {
        for theme in Theme::ALL {
            let choices = Choices {
                theme,
                ..Choices::default()
            };

            assert_eq!(decode(&encode(choices)).theme, theme);
        }
    }

    #[test]
    fn the_spectral_theme_is_kept_by_its_name() {
        let choices = decode(br#"{ "theme": "spectral" }"#);

        assert_eq!(choices.theme, Theme::Spectral);
    }

    #[test]
    fn content_that_does_not_read_gives_the_defaults() {
        assert_eq!(decode(b"not json"), Choices::default());
    }

    #[test]
    fn a_task_opening_it_does_not_know_opens_tasks_in_the_sheet() {
        let choices = decode(br#"{ "task_opening": "window" }"#);

        assert_eq!(choices.task_opening, TaskOpening::Sheet);
    }

    #[test]
    fn a_file_kept_before_the_list_view_lays_lists_out_as_boards() {
        let choices = decode(br#"{ "task_opening": "sheet" }"#);

        assert_eq!(choices.list_layout, ListLayout::Board);
    }

    #[test]
    fn a_file_kept_before_the_themes_draws_in_the_light_theme() {
        let choices = decode(br#"{ "task_opening": "sheet", "list_layout": "list" }"#);

        assert_eq!(choices.theme, Theme::Light);
    }

    #[test]
    fn a_file_kept_before_the_notifications_switch_has_them_on() {
        let choices = decode(br#"{ "theme": "ember" }"#);

        assert!(choices.notifications);
    }

    #[test]
    fn notifications_switched_off_read_back_off() {
        let choices = decode(br#"{ "notifications": false }"#);

        assert!(!choices.notifications);
    }

    #[test]
    fn a_theme_it_does_not_know_draws_in_the_light_theme() {
        let choices = decode(br#"{ "theme": "solarized" }"#);

        assert_eq!(choices.theme, Theme::Light);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let choices = read_choices(Path::new("/nonexistent/better-clickup/preferences.json"));

        assert_eq!(choices, Choices::default());
    }
}
