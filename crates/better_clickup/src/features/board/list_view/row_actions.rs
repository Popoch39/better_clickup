//! The more button at the end of a row of the List view, as ClickUp has it: it eases in over the
//! end of the row while the row is under the pointer, and opens the menu of what the user can do
//! with its Task, the same as the more button of a card. It stays while its menu is open.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    Anchor, App, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px,
    rgb,
};

use super::grid::ROW_PADDING;
use crate::components::HoverSurface;
use crate::features::board::card_menu::{MenuTarget, card_menu};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const BUTTON_SIDE: f32 = 28.;
const ICON_SIZE: f32 = 15.;
/// How far the button slides in from the right as it appears.
const SLIDE: f32 = 4.;
/// The room left of the button, which hides the end of the cell it lies over.
const LEAD: f32 = 12.;

#[derive(IntoElement)]
pub struct RowActions {
    id: ElementId,
    target: MenuTarget,
    /// Whether the row is under the pointer or its Task open.
    shown: bool,
    /// Whether the menu is open, which the row reads to stay lit.
    menu_open: Entity<bool>,
    /// The fill of the row once lit, which hides the end of the cell under the button.
    fill: Hsla,
}

impl RowActions {
    /// The more button of the row `row`, acting on `target`, telling `menu_open` whether its
    /// menu is open.
    pub fn new(row: &ElementId, target: MenuTarget, menu_open: Entity<bool>) -> Self {
        Self {
            id: ElementId::NamedChild(row.clone().into(), "actions".into()),
            target,
            shown: false,
            menu_open,
            fill: rgb(colors().well).into(),
        }
    }

    /// Shows the button while the row is lit.
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }

    /// Lays the button on `fill`, the solid fill of the row once lit.
    pub fn fill(mut self, fill: Hsla) -> Self {
        self.fill = fill;
        self
    }
}

impl RenderOnce for RowActions {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target_presence = self.shown || *self.menu_open.read(cx);
        let presence = ease_control(
            (self.id.clone(), "presence"),
            f32::from(u8::from(target_presence)),
            window,
            cx,
        );
        // Gone once it has faded out: the rows not under the pointer draw no button. What stands
        // in its place is out of the flow as the button is, so that the row lays its columns out
        // the same, under the pointer or not.
        if !target_presence && presence <= 0. {
            return div().absolute().into_any_element();
        }
        let fill = self.fill;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(-SLIDE * (1. - presence)))
            .flex()
            .items_center()
            .pl(px(LEAD))
            .pr(px(ROW_PADDING - (BUTTON_SIDE - ICON_SIZE) / 2.))
            .bg(fill)
            .opacity(presence)
            // A press on the button is not a press on its row.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(more_button(&self.id, self.target, self.menu_open))
            .into_any_element()
    }
}

/// The button that opens the menu of the Task, and tells `menu_open` whether it is open.
fn more_button(id: &ElementId, target: MenuTarget, menu_open: Entity<bool>) -> impl IntoElement {
    let selector = format!("list-more-{}", target.task_id);
    HoverSurface::new(
        ElementId::NamedChild(id.clone().into(), "more".into()),
        px(RADIUS_SMALL),
    )
    .debug_selector(move || selector)
    .foreground(rgb(colors().text_secondary))
    .flex()
    .flex_none()
    .items_center()
    .justify_center()
    .size(px(BUTTON_SIDE))
    .tooltip(|window, cx| Tooltip::new("More").build(window, cx))
    .child(Icon::new(IconName::Ellipsis).size(px(ICON_SIZE)))
    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| card_menu(menu, &target))
    .on_open_change(move |open, _, cx| {
        menu_open.update(cx, |menu_open, cx| {
            if *menu_open != *open {
                *menu_open = *open;
                cx.notify();
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, StatusKind};
    use gpui_kit::{AppContext as _, Context, Pixels, Render, TestAppContext, Window};

    use super::*;
    use crate::features::board::fixtures::{status_of_kind as status, task};
    use crate::features::board::list_view::columns::ColumnWidth;
    use crate::features::board::list_view::grid::{column_cell, grid_row};
    use crate::features::board::state::loaded_board;

    /// A row holding a column that grows, then the more button, shown or not.
    struct Row {
        target: MenuTarget,
        menu_open: Entity<bool>,
        shown: bool,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row: ElementId = "row".into();
            let actions = RowActions::new(&row, self.target.clone(), self.menu_open.clone())
                .shown(self.shown);
            grid_row()
                .relative()
                .w(px(600.))
                .child(column_cell(ColumnWidth::growing(100.)).debug_selector(|| "grown".into()))
                .child(actions)
        }
    }

    /// How wide the column that grows is, the more button shown or not.
    fn grown_width(shown: bool) -> Pixels {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![status("open", StatusKind::Open)],
                tasks: vec![task("a", "open", 0.)],
            },
        );
        let menu_open = cx.new(|_| false);
        let target = MenuTarget {
            board,
            task_id: "a".into(),
            shown_id: "a".into(),
        };
        let (_, cx) = cx.add_window_view(|_, _| Row {
            target,
            menu_open,
            shown,
        });
        cx.run_until_parked();
        cx.debug_bounds("grown")
            .expect("the column is drawn")
            .size
            .width
    }

    #[test]
    fn the_columns_of_a_row_stay_put_as_its_button_shows() {
        assert_eq!(grown_width(false), grown_width(true));
    }
}
