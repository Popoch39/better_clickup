//! The letters that stand for a name where there is no picture: on a Space marker, a Workspace
//! square or a person's avatar.

use gpui_kit::SharedString;

/// The first letter of a name, in upper case.
pub fn initial(name: &str) -> SharedString {
    name.split_whitespace()
        .next()
        .map(first_letter)
        .unwrap_or_default()
        .into()
}

/// The first letter of the first and of the last word of a name, in upper case: "John Doe" is
/// "JD", "Maya" is "M".
pub fn initials(name: &str) -> SharedString {
    let mut words = name.split_whitespace();
    let first = words.next().map(first_letter).unwrap_or_default();
    let last = words.next_back().map(first_letter).unwrap_or_default();
    format!("{first}{last}").into()
}

/// The first letter of a word, in upper case: one letter can be several characters there.
fn first_letter(word: &str) -> String {
    word.chars()
        .next()
        .map(|letter| letter.to_uppercase().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{initial, initials};

    #[test]
    fn the_initial_is_the_first_letter_in_upper_case() {
        assert_eq!(initial("  product"), "P");
    }

    #[test]
    fn a_blank_name_has_no_initial() {
        assert_eq!(initial("   "), "");
    }

    #[test]
    fn initials_take_the_first_and_the_last_word() {
        assert_eq!(initials("John Doe"), "JD");
        assert_eq!(initials("Jean-Luc  Picard Smith"), "JS");
    }

    #[test]
    fn a_single_word_has_a_single_initial() {
        assert_eq!(initials("maya"), "M");
    }

    #[test]
    fn initials_are_upper_case_beyond_ascii() {
        assert_eq!(initials(" élodie  ørsted "), "ÉØ");
    }

    #[test]
    fn a_blank_name_has_no_initials() {
        assert_eq!(initials(""), "");
    }
}
