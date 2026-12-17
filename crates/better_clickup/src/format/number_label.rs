//! A number as the Spatial design writes it, "3" or "0.5", as Sprint points and number fields show,
//! and Sprint points as a user types them in.

/// `number` to two decimals at most, without the decimals of a whole number: "3", "0.5".
pub fn number_label(number: f64) -> String {
    // Display drops the ".0" of a whole number and keeps what a half or a quarter needs.
    let rounded = (number * 100.).round() / 100.;
    format!("{rounded}")
}

/// The points `typed` says, with a point or a comma before the decimals; none when it does not
/// read as a number of zero or more.
pub fn parse_points(typed: &str) -> Option<f64> {
    let points: f64 = typed.trim().replace(',', ".").parse().ok()?;
    (points.is_finite() && points >= 0.).then_some(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_whole_number_without_decimals() {
        assert_eq!(number_label(3.), "3");
    }

    #[test]
    fn writes_a_fraction_with_its_decimals() {
        assert_eq!(number_label(0.5), "0.5");
    }

    #[test]
    fn reads_a_comma_as_a_decimal_point() {
        assert_eq!(parse_points(" 2,5 "), Some(2.5));
    }

    #[test]
    fn refuses_a_negative_number_or_text() {
        assert_eq!([parse_points("-1"), parse_points("five")], [None, None]);
    }
}
