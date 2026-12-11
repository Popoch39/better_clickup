//! How a Status is named on screen.

/// The name of a Status with its first letter capitalized, as the design writes them ("To do"):
/// ClickUp stores most names in lowercase. The rest of the name stays as it is.
pub fn status_label(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalizes_the_first_letter_of_a_lowercase_name() {
        assert_eq!(status_label("in progress"), "In progress");
    }

    #[test]
    fn keeps_the_rest_of_the_name_as_it_is() {
        assert_eq!(status_label("QA review"), "QA review");
        assert_eq!(status_label("été"), "Été");
    }

    #[test]
    fn keeps_an_empty_name_empty() {
        assert_eq!(status_label(""), "");
    }
}
