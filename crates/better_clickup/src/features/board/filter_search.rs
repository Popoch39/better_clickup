//! The search field of a view of the open List, bound to the Filter of the List both ways: what
//! the user types goes to the Filter, and a search typed in the other view shows in the field.
//! Escape in the field empties it, then gives the keyboard back to the view.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Subscription,
    Window,
};

use crate::session::Filter;

const PLACEHOLDER: &str = "Search tasks";

/// The key context of the field, where Escape empties it, then leaves it.
pub const KEY_CONTEXT: &str = "FilterSearch";

gpui_kit::actions!(filter_search, [EscapeSearch]);

pub struct FilterSearch {
    input: Entity<InputState>,
    /// What takes the keyboard back as Escape leaves the empty field: the view, whose own keys
    /// then work again.
    leave_to: FocusHandle,
    _typed: Subscription,
    _filter_changed: Subscription,
}

impl FilterSearch {
    /// The field of the view `cx` belongs to, showing the search of `filter` as it was left. The
    /// view draws again as the field takes or loses the keyboard, which Escape gives back to
    /// `leave_to` once the field is empty.
    pub fn new<V: 'static>(
        filter: &Entity<Filter>,
        leave_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let search = filter.read(cx).search().to_owned();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(PLACEHOLDER)
                .default_value(search)
        });
        let typed_into = filter.clone();
        let typed = cx.subscribe(
            &input,
            move |_, input, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    let search = input.read(cx).value();
                    typed_into.update(cx, |filter, cx| {
                        // Only a change of what the Filter keeps redraws its views.
                        if filter.set_search(&search) {
                            cx.notify();
                        }
                    });
                }
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            },
        );
        let shown = input.clone();
        let filter_changed = cx.observe_in(filter, window, move |_, filter, window, cx| {
            let search = SharedString::from(filter.read(cx).search().to_owned());
            if shown.read(cx).value() != search {
                shown.update(cx, |input, cx| input.set_value(search, window, cx));
            }
        });
        Self {
            input,
            leave_to,
            _typed: typed,
            _filter_changed: filter_changed,
        }
    }

    /// The state of the field, which the toolbar draws.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// What takes the keyboard back as Escape leaves the empty field.
    pub fn leave_to(&self) -> &FocusHandle {
        &self.leave_to
    }

    /// Puts the keyboard in the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = self.input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
}

/// Escape in the field `input`: empties it, the keyboard staying there; once it is empty, gives
/// the keyboard to `leave_to`, so that the keys of the view work again.
pub fn escape(
    input: &Entity<InputState>,
    leave_to: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    if input.read(cx).value().is_empty() {
        window.focus(leave_to, cx);
    } else {
        // Emptied as the user would: the Filter follows the change of the field.
        input.update(cx, |input, cx| input.clean(window, cx));
    }
}
