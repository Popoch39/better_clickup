//! How far the Task index has loaded, as the footer of the Command palette tells it.

/// "Indexing… 1 Task", "Indexing… 250 Tasks".
pub fn indexing_label(tasks: usize) -> String {
    match tasks {
        1 => "Indexing\u{2026} 1 Task".to_owned(),
        tasks => format!("Indexing\u{2026} {tasks} Tasks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_one_task_in_the_singular() {
        assert_eq!(indexing_label(1), "Indexing\u{2026} 1 Task");
    }

    #[test]
    fn counts_no_task_and_several_in_the_plural() {
        assert_eq!(indexing_label(0), "Indexing\u{2026} 0 Tasks");
        assert_eq!(indexing_label(250), "Indexing\u{2026} 250 Tasks");
    }
}
