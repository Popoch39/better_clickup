//! A tile of the Folder page: one List at a glance, which opens its Board view. The first List
//! of the Folder gets the hero tile, twice as wide, with its first Tasks by name; the others show
//! their Tasks as dots. A view of its own, cached by the page: easing under the pointer, a tile
//! draws itself again and nothing else.
//!
//! It lifts under the pointer and reveals its way into the Board view, settles under a press,
//! rises in one after the other as the page opens, and fades into its board once it loads.

mod compact;
mod hero;
mod parts;
mod placeholder;

use std::time::Duration;

use gpui_kit::base::transition;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, WeakEntity, Window, div, px, rgb,
};

pub use parts::group_color;

use super::list_load::ListLoad;
use crate::components::PointerState;
use crate::session::{SelectedList, Session};
use crate::theme::metrics::{RADIUS_PANEL, hover_shadow};
use crate::theme::motion::{SLIDE, ease_control, eased, fade_in, rise_in_after};
use crate::theme::palette::colors;

/// How high a row of the grid is: the hero's, and that of the rows of the other tiles.
const HERO_HEIGHT: f32 = 340.;
const TILE_HEIGHT: f32 = 216.;
/// How far a tile rises under the pointer, in logical pixels, and how much of it stays under a
/// press.
const LIFT: f32 = 3.;
const PRESSED_LIFT: f32 = 0.33;
/// How long after the one before each tile starts to rise in as the page opens; the tiles past
/// the first few come in with the last of them.
const STAGGER: Duration = Duration::from_millis(40);
const MAX_STAGGERED: u32 = 8;

pub struct ListTile {
    /// The List, as the Board view it opens takes it.
    opening: SelectedList,
    /// The place of the List in the Folder: the first one is the hero.
    place: usize,
    load: ListLoad,
    session: WeakEntity<Session>,
    ids: TileIds,
}

/// The identities of what the tile keeps from one frame to the next: its pointer state and the
/// values it eases. Built once, not on every frame.
struct TileIds {
    root: ElementId,
    lift: SharedString,
    border: SharedString,
    reveal: SharedString,
}

impl TileIds {
    fn new(list_id: &str) -> Self {
        let id = |part: &str| SharedString::from(format!("list-tile-{part}-{list_id}"));
        Self {
            root: id("root").into(),
            lift: id("lift"),
            border: id("border"),
            reveal: id("reveal"),
        }
    }
}

/// Where the pointer has brought the tile, eased.
struct TileMotion {
    /// How far the tile is lifted, from 0 at rest to 1.
    lift: f32,
    border: Hsla,
    /// How far the way into the Board view shows, from 0 to 1.
    reveal: f32,
}

impl ListTile {
    pub fn new(opening: SelectedList, place: usize, session: WeakEntity<Session>) -> Self {
        Self {
            ids: TileIds::new(&opening.list.id),
            opening,
            place,
            load: ListLoad::Loading,
            session,
        }
    }

    pub fn set_load(&mut self, load: ListLoad, cx: &mut Context<Self>) {
        self.load = load;
        cx.notify();
    }

    /// Where the tile at `place` lies in a grid of `columns` columns: the hero spans two, and
    /// the tile beside it is as high as it is. A cached view is laid out from this style, not
    /// from its content.
    pub fn layout(place: usize, columns: u16) -> StyleRefinement {
        let in_hero_row = place == 0 || (place == 1 && columns > 2);
        let height = if in_hero_row {
            HERO_HEIGHT
        } else {
            TILE_HEIGHT
        };
        let span = if place == 0 { columns.min(2) } else { 1 };
        StyleRefinement::default().col_span(span).h(px(height))
    }

    fn is_hero(&self) -> bool {
        self.place == 0
    }

    /// What the tile shows of its List, as far as its board has loaded.
    fn body(&self, reveal: f32) -> AnyElement {
        let name = self.opening.list.name.as_str();
        let body = match &self.load {
            ListLoad::Loading => placeholder::loading(self.is_hero()).into_any_element(),
            ListLoad::Failed(message) => {
                placeholder::failed(name, message.clone()).into_any_element()
            }
            ListLoad::Loaded(digest) if self.is_hero() => {
                hero::hero(name, digest, reveal).into_any_element()
            }
            ListLoad::Loaded(digest) => compact::compact(name, digest, reveal).into_any_element(),
        };
        fade_in(div().size_full().child(body), self.load.key()).into_any_element()
    }

    /// Eases the tile towards where the pointer brings it.
    fn ease(&self, pointer: &PointerState, window: &mut Window, cx: &mut App) -> TileMotion {
        let (hovered, pressed) = (pointer.hovered(cx), pointer.pressed(cx));
        let lift_target = match (hovered, pressed) {
            (_, true) => PRESSED_LIFT,
            (true, false) => 1.,
            (false, false) => 0.,
        };
        let border_target: Hsla = if hovered {
            rgb(colors().border_strong).into()
        } else {
            rgb(colors().border).into()
        };
        let reveal_target = if hovered { 1. } else { 0. };
        TileMotion {
            lift: transition(self.ids.lift.clone(), lift_target, eased(SLIDE), window, cx),
            border: ease_control(self.ids.border.clone(), border_target, window, cx),
            reveal: ease_control(self.ids.reveal.clone(), reveal_target, window, cx),
        }
    }

    /// Opens the Board view of the List.
    fn open_handler(&self) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let (session, opening) = (self.session.clone(), self.opening.clone());
        move |_, _, cx| {
            // A Session already released has no List to open.
            session
                .update(cx, |session, cx| session.select_list(opening.clone(), cx))
                .ok();
        }
    }

    /// How long the tile waits before it rises in as the page opens.
    fn stagger(&self) -> Duration {
        let place = u32::try_from(self.place).unwrap_or(u32::MAX);
        STAGGER * place.min(MAX_STAGGERED)
    }
}

impl Render for ListTile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pointer = PointerState::track(&self.ids.root, window, cx);
        let motion = self.ease(&pointer, window, cx);
        let padding = if self.is_hero() { 18. } else { 16. };
        let surface = pointer
            .attach(div().id(self.ids.root.clone()))
            .relative()
            .top(px(-LIFT * motion.lift))
            .size_full()
            .p(px(padding))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(motion.border)
            .rounded(px(RADIUS_PANEL))
            .shadow(hover_shadow(motion.lift))
            .cursor_pointer()
            .on_click(self.open_handler())
            .child(self.body(motion.reveal));
        rise_in_after(div().size_full().child(surface), "tile-in", self.stagger())
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use clickup::List;
    use gpui_kit::{DefiniteLength, Length, TestAppContext};
    use jiff::civil::date;

    use super::*;
    use crate::features::folder::digest::ListDigest;
    use crate::features::folder::digest::tests::{TODAY, assigned, board, due, task, user};

    fn height(style: &StyleRefinement) -> Option<Length> {
        style.size.height
    }

    fn px_length(value: f32) -> Option<Length> {
        Some(Length::Definite(DefiniteLength::Absolute(px(value).into())))
    }

    /// A List with a Task of each group, one of them overdue and one assigned.
    fn sprint_digest() -> ListDigest {
        let content = board(vec![
            due(task("a", "to do"), date(2026, 12, 1)),
            assigned(task("b", "doing"), user("1")),
            task("c", "shipped"),
        ]);
        ListDigest::of(&content, TODAY)
    }

    fn opening(id: &str) -> SelectedList {
        SelectedList {
            list: List {
                id: id.to_owned(),
                name: format!("List {id}"),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: Some("Desktop app".to_owned()),
        }
    }

    /// Draws the tile at `place` in each state its board goes through, in a window.
    fn draw_every_state(place: usize, cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (tile, cx) = cx.add_window_view(|_, _| {
            ListTile::new(
                opening(&place.to_string()),
                place,
                WeakEntity::new_invalid(),
            )
        });
        cx.run_until_parked();
        for load in [
            ListLoad::Loaded(Rc::new(sprint_digest())),
            ListLoad::Loaded(Rc::new(ListDigest::default())),
            ListLoad::Failed("ClickUp could not be reached.".into()),
        ] {
            tile.update(cx, |tile, cx| tile.set_load(load, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_hero_tile_draws_in_every_state() {
        draw_every_state(0, &mut TestAppContext::single());
    }

    #[test]
    fn a_compact_tile_draws_in_every_state() {
        draw_every_state(3, &mut TestAppContext::single());
    }

    #[test]
    fn the_tile_beside_the_hero_is_as_high_as_it_in_three_columns() {
        assert_eq!(height(&ListTile::layout(1, 3)), px_length(HERO_HEIGHT));
    }

    #[test]
    fn the_tile_under_the_hero_is_as_high_as_the_other_tiles_in_two_columns() {
        assert_eq!(height(&ListTile::layout(1, 2)), px_length(TILE_HEIGHT));
    }

    #[test]
    fn the_tiles_past_the_first_row_are_as_high_as_one_another() {
        assert_eq!(height(&ListTile::layout(4, 3)), px_length(TILE_HEIGHT));
    }
}
