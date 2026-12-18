//! The search field of a view of the open List, bound to the Filter of the List both ways: what
//! the user types goes to the Filter, and a search typed in the other view shows in the field.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext as _, Context, Entity, SharedString, Subscription, Window};

use crate::session::Filter;

const PLACEHOLDER: &str = "Search tasks";

pub struct FilterSearch {
    input: Entity<InputState>,
    _typed: Subscription,
    _filter_changed: Subscription,
}

impl FilterSearch {
    /// The field of the view `cx` belongs to, showing the search of `filter` as it was left. The
    /// view draws again as the field takes or loses the keyboard.
    pub fn new<V: 'static>(
        filter: &Entity<Filter>,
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
            _typed: typed,
            _filter_changed: filter_changed,
        }
    }

    /// The state of the field, which the toolbar draws.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }
}
