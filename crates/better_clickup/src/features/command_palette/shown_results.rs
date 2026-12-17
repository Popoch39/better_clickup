//! The results the Command palette shows and the one highlighted among them: the one Enter goes
//! to. The arrow keys and the pointer move the highlight.

use super::search::{Results, SearchResult};

#[derive(Default)]
pub struct ShownResults {
    results: Results,
    /// The place of the highlighted result, counting from the first one down across the
    /// groups.
    highlighted: usize,
}

impl ShownResults {
    /// Shows `results`. Results that differ from the ones shown highlight their first one, so
    /// that Enter goes to the best match.
    pub fn show(&mut self, results: Results) {
        if results != self.results {
            self.results = results;
            self.highlighted = 0;
        }
    }

    pub fn results(&self) -> &Results {
        &self.results
    }

    /// Highlights the result under the highlighted one; the last result keeps the highlight.
    pub fn highlight_next(&mut self) {
        self.highlight(self.highlighted + 1);
    }

    /// Highlights the result above the highlighted one; the first result keeps the highlight.
    pub fn highlight_previous(&mut self) {
        self.highlight(self.highlighted.saturating_sub(1));
    }

    /// Highlights the result at `index`, when there is one.
    pub fn highlight(&mut self, index: usize) {
        if index < self.results.count() {
            self.highlighted = index;
        }
    }

    /// The place of the highlighted result, counting from the first one down across the
    /// groups.
    pub fn highlighted_index(&self) -> usize {
        self.highlighted
    }

    /// The highlighted result; none while there is no result.
    pub fn highlighted(&self) -> Option<&SearchResult> {
        self.results.get(self.highlighted)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{List, Space, SpaceContent, Workspace, WorkspaceOverview};

    use super::ShownResults;
    use crate::features::command_palette::search::{Catalog, Results};

    /// The results of `query` in a Workspace "Plans" that holds the Lists "Plan A" and "Plan B":
    /// "plan" finds the two Lists, then the Workspace.
    fn search(query: &str) -> Results {
        let named = |name: &str| (name.to_owned(), name.to_owned());
        let (id, name) = named("Product");
        let product = Space {
            id,
            name,
            private: false,
            color: None,
            avatar_url: None,
        };
        let (id, name) = named("Plans");
        let workspaces = [WorkspaceOverview {
            workspace: Workspace {
                id,
                name,
                color: None,
                avatar_url: None,
            },
            spaces: Ok(vec![product]),
        }];
        let content = SpaceContent {
            folders: Vec::new(),
            folderless_lists: ["Plan A", "Plan B"]
                .map(|name| {
                    let (id, name) = named(name);
                    List {
                        id,
                        name,
                        color: None,
                    }
                })
                .into(),
        };
        Catalog::new(&workspaces, workspaces.first(), |_| Some(&content)).search(query)
    }

    fn highlighted_name(shown: &ShownResults) -> Option<&str> {
        shown.highlighted().map(|result| result.name())
    }

    #[test]
    fn highlights_the_first_result_of_what_it_shows() {
        let mut shown = ShownResults::default();

        shown.show(search("plan"));

        assert_eq!(highlighted_name(&shown), Some("Plan A"));
        assert_eq!(shown.results(), &search("plan"));
    }

    #[test]
    fn the_down_arrow_moves_the_highlight_across_groups_and_stops_at_the_last_result() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));

        let mut visited = Vec::new();
        for _ in 0..4 {
            shown.highlight_next();
            visited.push(highlighted_name(&shown).map(str::to_owned));
        }

        let name = |name: &str| Some(name.to_owned());
        assert_eq!(
            visited,
            [name("Plan B"), name("Plans"), name("Plans"), name("Plans")]
        );
    }

    #[test]
    fn the_up_arrow_moves_the_highlight_back_and_stops_at_the_first_result() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));
        shown.highlight_next();
        shown.highlight_next();

        let mut visited = Vec::new();
        for _ in 0..3 {
            shown.highlight_previous();
            visited.push(highlighted_name(&shown).map(str::to_owned));
        }

        let name = |name: &str| Some(name.to_owned());
        assert_eq!(visited, [name("Plan B"), name("Plan A"), name("Plan A")]);
    }

    #[test]
    fn the_pointer_highlights_the_result_it_is_over() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));

        shown.highlight(2);
        assert_eq!(highlighted_name(&shown), Some("Plans"));

        shown.highlight(3);
        assert_eq!(highlighted_name(&shown), Some("Plans"));
    }

    #[test]
    fn results_that_change_highlight_their_first_one() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));
        shown.highlight_next();

        shown.show(search("plans"));

        assert_eq!(highlighted_name(&shown), Some("Plans"));
    }

    #[test]
    fn the_same_results_shown_again_keep_the_highlight() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));
        shown.highlight_next();

        shown.show(search("plan"));

        assert_eq!(highlighted_name(&shown), Some("Plan B"));
    }

    #[test]
    fn nothing_is_highlighted_while_there_is_no_result() {
        let mut shown = ShownResults::default();
        assert_eq!(highlighted_name(&shown), None);

        shown.show(search("plan"));
        shown.highlight_next();
        shown.show(search("roadmap"));
        shown.highlight_next();

        assert_eq!(highlighted_name(&shown), None);
    }

    #[test]
    fn tells_the_place_of_the_highlighted_result() {
        let mut shown = ShownResults::default();
        shown.show(search("plan"));
        assert_eq!(shown.highlighted_index(), 0);

        shown.highlight_next();
        shown.highlight_next();

        assert_eq!(shown.highlighted_index(), 2);
    }
}
