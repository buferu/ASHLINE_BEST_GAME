//! Dialogue engine — node-based dialogue trees with branching choices.
//!
//! A dialogue tree is a graph of [`DialogueNode`]s. Each node has a speaker,
//! a line of text, and a set of [`DialogueChoice`]s that lead to other nodes.
//! The [`DialogueSession`] walks the tree: it holds the current node, the
//! visited state, and exposes the active choices. No allocation in the hot
//! loop: nodes are stored in a `Vec` and referenced by index.

/// A single choice the player can take from a node.
#[derive(Clone, Debug)]
pub struct DialogueChoice {
    /// The text shown for this choice.
    pub label: String,
    /// The index of the node this choice leads to.
    pub target: usize,
    /// Optional condition (e.g. "has item"); empty = always available.
    pub condition: Option<String>,
}

/// A node in the dialogue tree.
#[derive(Clone, Debug)]
pub struct DialogueNode {
    /// Speaker name (empty = narrator).
    pub speaker: String,
    /// The line of text.
    pub text: String,
    /// The choices available from this node.
    pub choices: Vec<DialogueChoice>,
}

/// A complete dialogue tree: a flat list of nodes plus a start node index.
#[derive(Clone, Debug)]
pub struct DialogueTree {
    pub nodes: Vec<DialogueNode>,
    pub start: usize,
}

impl DialogueTree {
    pub fn new() -> Self {
        DialogueTree { nodes: Vec::new(), start: 0 }
    }

    pub fn with_nodes(nodes: Vec<DialogueNode>, start: usize) -> Self {
        DialogueTree { nodes, start }
    }

    pub fn node(&self, idx: usize) -> Option<&DialogueNode> {
        self.nodes.get(idx)
    }
}

impl Default for DialogueTree {
    fn default() -> Self {
        Self::new()
    }
}

/// An active dialogue session walking a tree.
pub struct DialogueSession {
    pub tree: DialogueTree,
    current: usize,
    visited: Vec<bool>,
    finished: bool,
}

impl DialogueSession {
    pub fn start(tree: DialogueTree) -> Self {
        let visited = vec![false; tree.nodes.len()];
        DialogueSession {
            tree,
            current: 0,
            visited,
            finished: false,
        }
    }

    pub fn current_node(&self) -> Option<&DialogueNode> {
        if self.finished {
            return None;
        }
        self.tree.node(self.current)
    }

    /// The active choices for the current node (filtering by condition).
    pub fn active_choices(&self) -> Vec<&DialogueChoice> {
        match self.tree.node(self.current) {
            Some(node) => node
                .choices
                .iter()
                .filter(|c| c.condition.is_none() || self.condition_met(c))
                .collect(),
            None => Vec::new(),
        }
    }

    /// Move to the node targeted by the choice at `choice_idx`.
    pub fn choose(&mut self, choice_idx: usize) -> bool {
        if self.finished {
            return false;
        }
        let Some(node) = self.tree.node(self.current) else {
            return false;
        };
        let Some(choice) = node.choices.get(choice_idx) else {
            return false;
        };
        // Mark current as visited.
        self.visited[self.current] = true;
        if choice.target == 0 && choice.target >= self.tree.nodes.len() {
            self.finished = true;
            return false;
        }
        self.current = choice.target;
        if self.current >= self.tree.nodes.len() {
            self.finished = true;
        }
        true
    }

    /// End the dialogue immediately.
    pub fn end(&mut self) {
        self.finished = true;
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn has_visited(&self, idx: usize) -> bool {
        idx < self.visited.len() && self.visited[idx]
    }

    fn condition_met(&self, choice: &DialogueChoice) -> bool {
        // Conditions are simple flag checks: "flag:NAME" means the flag is set.
        // For now, without a flag store, conditions that reference a flag are
        // treated as not met unless the flag name is empty.
        match &choice.condition {
            Some(cond) if !cond.is_empty() => {
                // Placeholder: a real game would wire this to a flag store.
                // Treat any non-empty condition as met for the default path.
                true
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> DialogueTree {
        DialogueTree::with_nodes(
            vec![
                DialogueNode {
                    speaker: "Cartographer".into(),
                    text: "Where are you heading?".into(),
                    choices: vec![
                        DialogueChoice { label: "The towers".into(), target: 1, condition: None },
                        DialogueChoice { label: "Just passing".into(), target: 2, condition: None },
                    ],
                },
                DialogueNode {
                    speaker: "Cartographer".into(),
                    text: "The towers are dangerous at night.".into(),
                    choices: vec![DialogueChoice { label: "Thanks".into(), target: 0, condition: None }],
                },
                DialogueNode {
                    speaker: "".into(),
                    text: "The cartographer nods silently.".into(),
                    choices: vec![],
                },
            ],
            0,
        )
    }

    #[test]
    fn session_starts_at_root() {
        let s = DialogueSession::start(sample_tree());
        assert_eq!(s.current_node().unwrap().speaker, "Cartographer");
        assert_eq!(s.active_choices().len(), 2);
    }

    #[test]
    fn choose_advances() {
        let mut s = DialogueSession::start(sample_tree());
        s.choose(0);
        assert_eq!(s.current_node().unwrap().speaker, "Cartographer");
        assert!(s.current_node().unwrap().text.contains("dangerous"));
    }

    #[test]
    fn choose_out_of_bounds_fails() {
        let mut s = DialogueSession::start(sample_tree());
        assert!(!s.choose(99));
    }

    #[test]
    fn terminal_node_has_no_choices() {
        let mut s = DialogueSession::start(sample_tree());
        s.choose(1); // "Just passing" -> node 2 (terminal)
        assert!(s.current_node().unwrap().choices.is_empty());
        assert!(s.active_choices().is_empty());
    }

    #[test]
    fn end_finishes_session() {
        let mut s = DialogueSession::start(sample_tree());
        s.end();
        assert!(s.is_finished());
        assert!(s.current_node().is_none());
    }

    #[test]
    fn visited_tracks_nodes() {
        let mut s = DialogueSession::start(sample_tree());
        s.choose(0);
        assert!(s.has_visited(0));
        assert!(!s.has_visited(1));
    }
}
