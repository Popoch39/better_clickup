//! How many Attachments a Task has, as the cover of its sheet tells it.

/// "1 file" or "3 files".
pub fn files_label(count: usize) -> String {
    match count {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_one_file_in_the_singular() {
        assert_eq!(files_label(1), "1 file");
    }

    #[test]
    fn counts_several_files_in_the_plural() {
        assert_eq!(files_label(3), "3 files");
    }
}
