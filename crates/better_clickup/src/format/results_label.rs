//! How many results the Command palette shows, as its footer tells it.

/// "1 result", "8 results".
pub fn results_label(count: usize) -> String {
    match count {
        1 => "1 result".to_owned(),
        count => format!("{count} results"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_one_result_in_the_singular() {
        assert_eq!(results_label(1), "1 result");
    }

    #[test]
    fn counts_no_result_and_several_in_the_plural() {
        assert_eq!(results_label(0), "0 results");
        assert_eq!(results_label(8), "8 results");
    }
}
