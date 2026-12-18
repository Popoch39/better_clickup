//! The entity of the Preferences, one for the application: views read it and observe it, and
//! the Preferences page changes it. Each change is written to the file off the UI thread.

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use super::file::{Choices, encode, preferences_file, read_choices};
use super::list_layout::ListLayout;
use super::task_opening::TaskOpening;
use crate::services::write_atomically;
use crate::theme::Theme;

pub struct Preferences {
    choices: Choices,
    /// Where the choices are kept across launches; nowhere without a configuration folder.
    file: Option<PathBuf>,
    /// The write of the file in flight. A newer write replaces it.
    save: Option<Task<()>>,
}

/// The Preferences of the application.
struct GlobalPreferences(Entity<Preferences>);

impl Global for GlobalPreferences {}

impl Preferences {
    /// Starts the Preferences with what their file kept, once, at startup. A file that is
    /// missing or does not read starts them at their defaults.
    pub fn install(cx: &mut App) {
        let file = preferences_file(|name| std::env::var(name).ok());
        Self::install_from(file, cx);
    }

    /// Starts the Preferences with what `file` kept, and keeps their changes in it.
    fn install_from(file: Option<PathBuf>, cx: &mut App) -> Entity<Self> {
        let choices = file.as_deref().map(read_choices).unwrap_or_default();
        let preferences = cx.new(|_| Self {
            choices,
            file,
            save: None,
        });
        cx.set_global(GlobalPreferences(preferences.clone()));
        preferences
    }

    /// The Preferences of the application. Where they were not installed, as in a test, they
    /// start at their defaults and are kept nowhere.
    pub fn global(cx: &mut App) -> Entity<Self> {
        match cx.try_global::<GlobalPreferences>() {
            Some(GlobalPreferences(preferences)) => preferences.clone(),
            None => Self::install_from(None, cx),
        }
    }

    /// Where a Task opens.
    pub fn task_opening(&self) -> TaskOpening {
        self.choices.task_opening
    }

    /// Opens Tasks in `opening` from now on, and keeps that choice. Nothing changes, and
    /// nothing draws again, when it is the choice already.
    pub fn set_task_opening(&mut self, opening: TaskOpening, cx: &mut Context<Self>) {
        if self.choices.task_opening == opening {
            return;
        }
        self.choices.task_opening = opening;
        self.save(cx);
        cx.notify();
    }

    /// How the open List lays out its Tasks.
    pub fn list_layout(&self) -> ListLayout {
        self.choices.list_layout
    }

    /// Lays the open List out in `layout` from now on, and keeps that choice. Nothing changes,
    /// and nothing draws again, when it is the choice already.
    pub fn set_list_layout(&mut self, layout: ListLayout, cx: &mut Context<Self>) {
        if self.choices.list_layout == layout {
            return;
        }
        self.choices.list_layout = layout;
        self.save(cx);
        cx.notify();
    }

    /// The Theme the interface draws in.
    pub fn theme(&self) -> Theme {
        self.choices.theme
    }

    /// Draws the interface in `theme` from now on, and keeps that choice. Nothing changes, and
    /// nothing draws again, when it is the choice already.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.choices.theme == theme {
            return;
        }
        self.choices.theme = theme;
        self.save(cx);
        cx.notify();
    }

    /// Whether the watch tells of new Notifications.
    pub fn notifications_on(&self) -> bool {
        self.choices.notifications
    }

    /// Switches Notifications `on` or off from now on, and keeps that choice. Nothing changes,
    /// and nothing draws again, when it is the choice already.
    pub fn set_notifications_on(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.choices.notifications == on {
            return;
        }
        self.choices.notifications = on;
        self.save(cx);
        cx.notify();
    }

    /// Writes the choices to the file off the UI thread, in place of a write in flight.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let content = encode(self.choices);
        self.save = Some(cx.background_spawn(async move {
            if let Err(error) = write_atomically(&file, &content) {
                eprintln!(
                    "Could not keep the Preferences in {}: {error}",
                    file.display()
                );
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::services::TestFolder;

    #[test]
    fn tasks_open_in_the_sheet_until_the_user_chooses() {
        let cx = TestAppContext::single();

        let opening = cx.update(|cx| Preferences::global(cx).read(cx).task_opening());

        assert_eq!(opening, TaskOpening::Sheet);
    }

    #[test]
    fn the_interface_draws_in_the_light_theme_until_the_user_chooses() {
        let cx = TestAppContext::single();

        let theme = cx.update(|cx| Preferences::global(cx).read(cx).theme());

        assert_eq!(theme, Theme::Light);
    }

    #[test]
    fn notifications_are_on_until_the_user_switches_them_off() {
        let cx = TestAppContext::single();

        let on = cx.update(|cx| Preferences::global(cx).read(cx).notifications_on());

        assert!(on);
    }

    #[test]
    fn the_next_launch_keeps_notifications_switched_off() {
        let folder = TestFolder::new("preferences-next-launch-notifications");
        let file = folder.path().join("preferences.json");
        let mut cx = TestAppContext::single();
        let preferences = cx.update(|cx| Preferences::install_from(Some(file.clone()), cx));

        preferences.update(&mut cx, |preferences, cx| {
            preferences.set_notifications_on(false, cx);
        });
        cx.run_until_parked();

        let next_launch = TestAppContext::single();
        let on = next_launch.update(|cx| {
            Preferences::install_from(Some(file), cx)
                .read(cx)
                .notifications_on()
        });
        assert!(!on);
    }

    #[test]
    fn the_next_launch_draws_in_the_theme_the_user_chose() {
        let folder = TestFolder::new("preferences-next-launch-theme");
        let file = folder.path().join("preferences.json");
        let mut cx = TestAppContext::single();
        let preferences = cx.update(|cx| Preferences::install_from(Some(file.clone()), cx));

        preferences.update(&mut cx, |preferences, cx| {
            preferences.set_theme(Theme::Ember, cx);
        });
        cx.run_until_parked();

        let next_launch = TestAppContext::single();
        let theme =
            next_launch.update(|cx| Preferences::install_from(Some(file), cx).read(cx).theme());
        assert_eq!(theme, Theme::Ember);
    }

    #[test]
    fn the_next_launch_opens_tasks_where_the_user_chose() {
        let folder = TestFolder::new("preferences-next-launch");
        let file = folder.path().join("preferences.json");
        let mut cx = TestAppContext::single();
        let preferences = cx.update(|cx| Preferences::install_from(Some(file.clone()), cx));

        preferences.update(&mut cx, |preferences, cx| {
            preferences.set_task_opening(TaskOpening::Drawer, cx);
        });
        cx.run_until_parked();

        let next_launch = TestAppContext::single();
        let opening = next_launch.update(|cx| {
            Preferences::install_from(Some(file), cx)
                .read(cx)
                .task_opening()
        });
        assert_eq!(opening, TaskOpening::Drawer);
    }
}
