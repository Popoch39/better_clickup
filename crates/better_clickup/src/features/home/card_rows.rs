//! How the cards of Home fall into rows. Home sizes its rows to the main area rather than
//! scrolling the page: a cached card is drawn again whenever it moves, so a page scrolling under
//! them would draw every card on every frame of the scroll. A row is as high as its highest card
//! where the main area has room, and shrinks with the others where it has not, each card then
//! scrolling its own Tasks; the page scrolls only once every row is down to its least height.

/// The least height a row shrinks to, enough for a card to show a Task or two.
const MIN_ROW_HEIGHT: f32 = 200.;

/// How many cards each row holds, for cards spanning `spans` columns in their order in a grid
/// of `columns`: a card comes in the row of the one before it while that row has room for it,
/// as a grid places them.
pub fn row_sizes(spans: &[u16], columns: u16) -> Vec<usize> {
    let mut sizes: Vec<usize> = Vec::new();
    let mut room = 0;
    for &span in spans {
        let span = span.min(columns);
        match sizes.last_mut() {
            Some(size) if span <= room => *size += 1,
            _ => {
                sizes.push(1);
                room = columns;
            }
        }
        room -= span;
    }
    sizes
}

/// The least height of a row `height` high where the main area has room.
pub fn least_row_height(height: f32) -> f32 {
    height.min(MIN_ROW_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spans of Today, Overdue, Upcoming and No due date.
    const HOME: [u16; 4] = [2, 1, 2, 1];

    #[test]
    fn three_columns_lay_the_cards_in_two_rows() {
        assert_eq!(row_sizes(&HOME, 3), [2, 2]);
    }

    #[test]
    fn two_columns_give_each_card_a_row_of_its_own() {
        assert_eq!(row_sizes(&HOME, 2), [1, 1, 1, 1]);
    }

    #[test]
    fn one_column_gives_each_card_a_row_of_its_own() {
        assert_eq!(row_sizes(&HOME, 1), [1, 1, 1, 1]);
    }

    #[test]
    fn cards_one_column_wide_share_a_row_while_it_has_room() {
        assert_eq!(row_sizes(&[1, 1, 1], 2), [2, 1]);
    }

    #[test]
    fn a_row_shrinks_no_lower_than_its_least_height() {
        assert_eq!(least_row_height(600.), MIN_ROW_HEIGHT);
    }

    #[test]
    fn a_low_row_keeps_its_height() {
        assert_eq!(least_row_height(120.), 120.);
    }
}
