//! The panel of the date picker: which date of the Task is being set, the month shown, and the
//! day under the pointer or the keyboard. Every pick goes to the board at once. A view of its
//! own, kept while its chip shows. Not cached: it opens inside cached views, see
//! [`sized_panel`](super::super::popover_surface::sized_panel).

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Subscription, Window, px,
};
use jiff::civil::Date;

use super::calendar::{CALENDAR_HEIGHT, CALENDAR_WIDTH, calendar};
use super::day_range::{DateSlot, DayRange, shifted};
use super::footer::{FOOTER_HEIGHT, footer};
use super::instants::{day_range, task_dates};
use super::keys::{
    ClearSlot, GoToToday, KEY_CONTEXT, NextDay, NextMonth, NextWeek, PickDay, PreviousDay,
    PreviousMonth, PreviousWeek, SwitchSlot,
};
use super::month::Month;
use super::quick_picks::{QUICK_PICKS_WIDTH, quick_picks};
use super::slots::{SLOTS_HEIGHT, slots};
use super::surface::{DIVIDER, divider, enter, surface, vertical_divider};
use crate::features::board::due_date::today;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_edit::TaskDates;

/// The size of the panel, which the popover lays out before its content: it never changes, six
/// weeks whatever the month.
pub const PANEL_WIDTH: f32 = QUICK_PICKS_WIDTH + DIVIDER + CALENDAR_WIDTH;
pub const PANEL_HEIGHT: f32 = SLOTS_HEIGHT + DIVIDER + CALENDAR_HEIGHT + FOOTER_HEIGHT;

pub struct DatesPanel {
    /// The Task whose dates are set, once the panel opened.
    target: Option<EditTarget>,
    open: bool,
    /// Tells one opening from the next, so that each plays its entrance.
    openings: u64,
    slot: DateSlot,
    month: Month,
    /// Which way the last change of month went: positive to a later one.
    month_step: i32,
    /// The day the keyboard is on.
    cursor: Date,
    /// Whether the keyboard moved since the pointer did, which shows the day it is on.
    keyboard: bool,
    hovered: Option<Date>,
    focus_handle: FocusHandle,
    /// Draws the panel again as the Task changes, while it is open.
    _target_changed: Option<Subscription>,
}

impl DatesPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let today = today();
        Self {
            target: None,
            open: false,
            openings: 0,
            slot: DateSlot::Due,
            month: Month::of(today),
            month_step: 0,
            cursor: today,
            keyboard: false,
            hovered: None,
            focus_handle: cx.focus_handle(),
            _target_changed: None,
        }
    }

    /// Where the panel lies: its own size, whatever it shows.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL_HEIGHT))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Opens on the dates of `target`, setting its due date first, on the month of that date or
    /// of today.
    pub fn open(&mut self, target: EditTarget, cx: &mut Context<Self>) {
        let range = day_range(target.dates(cx));
        self._target_changed = Some(target.observe(cx));
        self.target = Some(target);
        self.open = true;
        self.openings += 1;
        self.slot = DateSlot::Due;
        self.hovered = None;
        self.keyboard = false;
        self.cursor = range.due.or(range.start).unwrap_or_else(today);
        self.month = Month::of(self.cursor);
        self.month_step = 0;
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self._target_changed = None;
            cx.notify();
        }
    }

    /// The dates of the Task as they stand, and the days they fall on.
    fn dates(&self, cx: &App) -> (TaskDates, DayRange) {
        let dates = self
            .target
            .as_ref()
            .map(|target| target.dates(cx))
            .unwrap_or_default();
        (dates, day_range(dates))
    }

    /// Picks `day` for the date being set, then goes on to the next one, or closes once both
    /// are set as the user meant.
    pub fn pick(&mut self, day: Date, cx: &mut Context<Self>) {
        let (before, range) = self.dates(cx);
        let pick = range.pick(self.slot, day);
        self.commit(pick.range, before, cx);
        match pick.next {
            Some(slot) => {
                self.slot = slot;
                self.cursor = day;
                cx.notify();
            }
            None => self.close(cx),
        }
    }

    /// Clears the date `slot`, and goes on setting it.
    pub fn clear(&mut self, slot: DateSlot, cx: &mut Context<Self>) {
        let (before, range) = self.dates(cx);
        self.commit(range.cleared(slot), before, cx);
        self.slot = slot;
        cx.notify();
    }

    /// Sets the date `slot` from now on, the keyboard on that date if it has one.
    pub fn set_slot(&mut self, slot: DateSlot, cx: &mut Context<Self>) {
        if self.slot == slot {
            return;
        }
        self.slot = slot;
        if let Some(day) = self.dates(cx).1.get(slot) {
            self.move_cursor_to(day);
        }
        cx.notify();
    }

    /// Shows the month `months` from the one shown, the keyboard on the same day of it.
    pub fn step_month(&mut self, months: i32, cx: &mut Context<Self>) {
        self.show_month(self.month.step(months));
        let first = self.month.first();
        let day = self.cursor.day().min(first.days_in_month());
        self.cursor = first.with().day(day).build().unwrap_or(first);
        cx.notify();
    }

    /// Marks `day` as under the pointer, or no day once it leaves the one it was on.
    pub fn hover(&mut self, day: Date, hovered: bool, cx: &mut Context<Self>) {
        let now = if hovered {
            Some(day)
        } else if self.hovered == Some(day) {
            None
        } else {
            return;
        };
        // The pointer takes over from the keyboard as it moves onto a day.
        let keyboard = self.keyboard && !hovered;
        if self.hovered != now || self.keyboard != keyboard {
            self.hovered = now;
            self.keyboard = keyboard;
            cx.notify();
        }
    }

    /// Commits the days `range`, the dates of the Task being `before`.
    fn commit(&self, range: DayRange, before: TaskDates, cx: &mut Context<Self>) {
        if let Some(target) = &self.target {
            target.set_dates(task_dates(range, before), cx);
        }
    }

    fn move_cursor_by(&mut self, days: i32, cx: &mut Context<Self>) {
        self.move_cursor_to(shifted(self.cursor, days));
        self.keyboard = true;
        cx.notify();
    }

    /// Puts the keyboard on `day`, showing its month.
    fn move_cursor_to(&mut self, day: Date) {
        self.cursor = day;
        if !self.month.contains(day) {
            self.show_month(Month::of(day));
        }
    }

    fn show_month(&mut self, month: Month) {
        self.month_step = (month.key() - self.month.key()).signum();
        self.month = month;
    }

    fn previous_day(&mut self, _: &PreviousDay, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor_by(-1, cx);
    }

    fn next_day(&mut self, _: &NextDay, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor_by(1, cx);
    }

    fn previous_week(&mut self, _: &PreviousWeek, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor_by(-7, cx);
    }

    fn next_week(&mut self, _: &NextWeek, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor_by(7, cx);
    }

    fn previous_month(&mut self, _: &PreviousMonth, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard = true;
        self.step_month(-1, cx);
    }

    fn next_month(&mut self, _: &NextMonth, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard = true;
        self.step_month(1, cx);
    }

    /// Puts the keyboard back on today, showing its month.
    pub fn show_today(&mut self, cx: &mut Context<Self>) {
        self.move_cursor_to(today());
        cx.notify();
    }

    /// Clears both dates of the Task, and closes.
    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        let (before, _) = self.dates(cx);
        self.commit(DayRange::default(), before, cx);
        self.close(cx);
    }

    fn go_to_today(&mut self, _: &GoToToday, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard = true;
        self.show_today(cx);
    }

    fn pick_cursor(&mut self, _: &PickDay, _: &mut Window, cx: &mut Context<Self>) {
        self.pick(self.cursor, cx);
    }

    fn switch_slot(&mut self, _: &SwitchSlot, _: &mut Window, cx: &mut Context<Self>) {
        self.set_slot(self.slot.other(), cx);
    }

    fn clear_slot(&mut self, _: &ClearSlot, _: &mut Window, cx: &mut Context<Self>) {
        self.clear(self.slot, cx);
    }
}

/// What the parts of the panel show, read once per render.
pub(super) struct PanelState {
    pub range: DayRange,
    pub slot: DateSlot,
    pub month: Month,
    pub month_step: i32,
    pub today: Date,
    pub hovered: Option<Date>,
    /// The day the keyboard is on, while it shows.
    pub cursor: Option<Date>,
    pub openings: u64,
}

impl Render for DatesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = PanelState {
            range: self.dates(cx).1,
            slot: self.slot,
            month: self.month,
            month_step: self.month_step,
            today: today(),
            hovered: self.hovered,
            cursor: self.keyboard.then_some(self.cursor),
            openings: self.openings,
        };
        let panel = cx.entity();
        let body = h_flex()
            .h(px(CALENDAR_HEIGHT))
            .child(quick_picks(&state, &panel))
            .child(vertical_divider())
            .child(calendar(&state, &panel));
        let surface = surface()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::previous_day))
            .on_action(cx.listener(Self::next_day))
            .on_action(cx.listener(Self::previous_week))
            .on_action(cx.listener(Self::next_week))
            .on_action(cx.listener(Self::previous_month))
            .on_action(cx.listener(Self::next_month))
            .on_action(cx.listener(Self::go_to_today))
            .on_action(cx.listener(Self::pick_cursor))
            .on_action(cx.listener(Self::switch_slot))
            .on_action(cx.listener(Self::clear_slot))
            .child(slots(&state, &panel))
            .child(divider())
            .child(body)
            .child(footer(&state));
        enter(surface, state.openings)
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};
    use jiff::civil::date;

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::{Board, loaded_board};

    /// A board of one Task, `a`, with no date.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 0.)],
            },
        )
    }

    /// The panel drawn alone in a window, open on the Task `a` of `board`, with the focus.
    fn open_panel<'a>(
        board: &Entity<Board>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<DatesPanel>, &'a mut VisualTestContext) {
        let (panel, cx) = cx.add_window_view(|_, cx| DatesPanel::new(cx));
        panel.update_in(cx, |panel, window, cx| {
            panel.open(EditTarget::task(board, "a"), cx);
            panel.focus_handle.clone().focus(window, cx);
        });
        cx.run_until_parked();
        (panel, cx)
    }

    /// The days the Task `a` of `board` takes.
    fn days(board: &Entity<Board>, cx: &VisualTestContext) -> DayRange {
        board.read_with(cx, |board, _| {
            day_range(board.task("a").map(TaskDates::of).unwrap_or_default())
        })
    }

    #[test]
    fn picking_a_day_sets_the_due_date_and_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| panel.pick(date(2026, 12, 16), cx));

        assert_eq!(days(&board, cx).due, Some(date(2026, 12, 16)));
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn a_start_picked_goes_on_to_the_due_date_then_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        panel.update(cx, |panel, cx| {
            panel.set_slot(DateSlot::Start, cx);
            panel.pick(date(2026, 12, 3), cx);
        });
        assert!(panel.read_with(cx, |panel, _| panel.is_open()));
        panel.update(cx, |panel, cx| panel.pick(date(2026, 12, 16), cx));

        assert_eq!(
            days(&board, cx),
            DayRange {
                start: Some(date(2026, 12, 3)),
                due: Some(date(2026, 12, 16)),
            }
        );
        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    // The board of these tests sends its changes to a ClickUp that refuses them at once, and
    // dispatching an action runs that answer: what the keys do is read on the panel.
    #[test]
    fn the_arrows_walk_the_keyboard_through_the_days() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(NextWeek);
        cx.dispatch_action(NextDay);

        let cursor = panel.read_with(cx, |panel, _| panel.cursor);
        assert_eq!(cursor, shifted(today(), 8));
    }

    #[test]
    fn enter_picks_the_day_of_the_keyboard_as_the_due_date_and_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(PickDay);

        assert!(!panel.read_with(cx, |panel, _| panel.is_open()));
    }

    #[test]
    fn tab_goes_from_the_due_date_to_the_start() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(SwitchSlot);

        let slot = panel.read_with(cx, |panel, _| panel.slot);
        assert_eq!(slot, DateSlot::Start);
    }

    #[test]
    fn clearing_the_due_date_keeps_the_start() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);
        panel.update(cx, |panel, cx| {
            panel.set_slot(DateSlot::Start, cx);
            panel.pick(date(2026, 12, 3), cx);
            panel.pick(date(2026, 12, 16), cx);
            panel.clear(DateSlot::Due, cx);
        });

        assert_eq!(
            days(&board, cx),
            DayRange {
                start: Some(date(2026, 12, 3)),
                due: None,
            }
        );
    }

    #[test]
    fn a_new_month_slides_in_from_the_side_it_comes_from() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let (panel, cx) = open_panel(&board, &mut cx);

        cx.dispatch_action(PreviousMonth);

        let step = panel.read_with(cx, |panel, _| panel.month_step);
        assert_eq!(step, -1);
    }
}
