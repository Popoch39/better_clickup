//! The header of the List view as a view of its own, which the Board view caches beside the
//! rows: a frame of the rows scrolling, folding or easing under the pointer draws the rows alone,
//! and a keystroke in the search or the progress easing draws the header alone.

use gpui_kit::{Context, Entity, IntoElement, Render, StyleRefinement, Styled as _, Window, px};

use super::header::{HEADER_HEIGHT, ListViewHeader};
use crate::features::board::filter_toolbar::FilterToolbar;
use crate::features::board::list_summary::ListProgress;
use crate::features::board::new_task_sheet::NewTaskSheet;
use crate::session::SelectedList;

pub struct ListHeaderView {
    selected: SelectedList,
    toolbar: Entity<FilterToolbar>,
    new_task_sheet: Entity<NewTaskSheet>,
    /// How far the whole List is, once its board has loaded.
    progress: Option<ListProgress>,
}

impl ListHeaderView {
    pub fn new(
        selected: SelectedList,
        toolbar: Entity<FilterToolbar>,
        new_task_sheet: Entity<NewTaskSheet>,
    ) -> Self {
        Self {
            selected,
            toolbar,
            new_task_sheet,
            progress: None,
        }
    }

    /// Where the header lies at the top of the panel of the List view: the whole width, at its
    /// own height. A cached view is laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w_full()
            .h(px(HEADER_HEIGHT))
    }

    /// Shows `progress`, and draws again only when it changed.
    pub fn show_progress(&mut self, progress: Option<ListProgress>, cx: &mut Context<Self>) {
        if progress != self.progress {
            self.progress = progress;
            cx.notify();
        }
    }
}

impl Render for ListHeaderView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        crate::features::board::draw_count::count_header_draw();
        ListViewHeader::new(
            &self.selected,
            &self.toolbar,
            &self.new_task_sheet,
            self.progress,
        )
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, List, StatusKind};
    use gpui_kit::{AppContext as _, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status_of_kind as status, task};
    use crate::features::board::list_view::header::{HEADER_SELECTOR, TOOLBAR_IDS};
    use crate::features::board::state::loaded_board;

    /// The top of a panel, holding the header at the height of its content.
    struct Panel(Entity<ListHeaderView>);

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use gpui_kit::ParentElement as _;
            gpui_kit::component::v_flex()
                .size_full()
                .child(self.0.clone())
        }
    }

    #[test]
    fn the_header_is_as_high_as_the_room_its_view_is_laid_out_in() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let board = loaded_board(
            &mut cx,
            BoardContent {
                statuses: vec![status("to do", StatusKind::Open)],
                tasks: vec![task("a", "to do", 0.)],
            },
        );
        let selected = SelectedList {
            list: List {
                id: "900".to_owned(),
                name: "Sprint".to_owned(),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: Some("Q3".to_owned()),
        };
        let (_, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            let toolbar = cx.new(|cx| {
                FilterToolbar::new(TOOLBAR_IDS, board.clone(), focus.clone(), window, cx)
            });
            let sheet = cx.new(|cx| NewTaskSheet::new(board.clone(), focus, window, cx));
            let mut header = ListHeaderView::new(selected, toolbar, sheet);
            header.progress = Some(ListProgress { done: 1, total: 2 });
            Panel(cx.new(|_| header))
        });
        cx.run_until_parked();

        let header = cx
            .debug_bounds(HEADER_SELECTOR)
            .expect("the window draws the header");

        assert_eq!(header.size.height, px(HEADER_HEIGHT));
    }
}
