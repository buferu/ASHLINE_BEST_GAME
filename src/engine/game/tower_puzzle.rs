//! Tower restoration minigame — the physical puzzle of aligning and relaying
//! the signal at each tower.
//!
//! Each tower has a unique puzzle. The puzzles are deterministic logic
//! challenges (no random dungeon generation), solved by the player through
//! the in-game interface. The engine tracks puzzle state and verifies the
//! solution. Each puzzle type is a small state machine with a known solution;
//! the player interacts by setting inputs and the engine checks validity.

use super::progression::PuzzleKind;

/// The shared state of a tower restoration puzzle.
pub struct TowerPuzzle {
    pub tower_id: u8,
    pub kind: PuzzleKind,
    /// Current player inputs (indices / values).
    pub inputs: Vec<u8>,
    /// Whether the puzzle has been solved.
    pub solved: bool,
    /// The correct solution (indices).
    solution: Vec<u8>,
    /// Number of attempts.
    pub attempts: u32,
}

impl TowerPuzzle {
    /// Construct a puzzle for a tower of the given kind. The solution is
    /// deterministic given the tower id and always lies within the valid
    /// input range for that puzzle kind.
    pub fn new(tower_id: u8, kind: PuzzleKind) -> Self {
        let id = tower_id as u8;
        let solution = match kind {
            PuzzleKind::AlignRelay => vec![id.rem_euclid(4), id.rem_euclid(3), id.rem_euclid(5)],
            PuzzleKind::DecodeSignal => vec![(id * 2) % 7, (id + 1) % 7, (id * 3) % 7],
            PuzzleKind::RoutePower => vec![id.rem_euclid(3), id.rem_euclid(3), id.rem_euclid(3)],
            PuzzleKind::Calibrate => vec![(id + 1) % 8, (id * 2) % 8, (id + 3) % 8],
            PuzzleKind::Handshake => vec![id.rem_euclid(10), (id ^ 0xAA).rem_euclid(10), id.rem_euclid(10)],
        };
        let input_len = solution.len();
        TowerPuzzle {
            tower_id,
            kind,
            inputs: vec![0; input_len],
            solved: false,
            solution,
            attempts: 0,
        }
    }

    /// The number of inputs required.
    pub fn input_count(&self) -> usize {
        self.inputs.len()
    }

    /// Set an input value at `idx`. Returns false if out of range.
    pub fn set_input(&mut self, idx: usize, value: u8) -> bool {
        if idx >= self.inputs.len() {
            return false;
        }
        self.inputs[idx] = value;
        true
    }

    /// Submit the current inputs and check against the solution. Returns
    /// `true` if solved (correct).
    pub fn submit(&mut self) -> bool {
        self.attempts += 1;
        if self.inputs.len() == self.solution.len()
            && self.inputs.iter().zip(&self.solution).all(|(a, b)| a == b)
        {
            self.solved = true;
            true
        } else {
            false
        }
    }

    /// The max valid value for input `idx` (for UI slider ranges).
    pub fn max_value(&self, _idx: usize) -> u8 {
        match self.kind {
            PuzzleKind::AlignRelay => 3,
            PuzzleKind::DecodeSignal => 6,
            PuzzleKind::RoutePower => 2,
            PuzzleKind::Calibrate => 7,
            PuzzleKind::Handshake => 9,
        }
    }

    /// Whether the puzzle is solved.
    pub fn is_solved(&self) -> bool {
        self.solved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::game::progression::PuzzleKind;

    #[test]
    fn solve_align_relay() {
        let mut p = TowerPuzzle::new(1, PuzzleKind::AlignRelay);
        assert_eq!(p.input_count(), 3);
        // Find the solution by brute force (each input 0..=max).
        for a in 0..=p.max_value(0) {
            for b in 0..=p.max_value(1) {
                for c in 0..=p.max_value(2) {
                    p.set_input(0, a);
                    p.set_input(1, b);
                    p.set_input(2, c);
                    if p.submit() {
                        assert!(p.is_solved());
                        return;
                    }
                }
            }
        }
        panic!("no solution found");
    }

    #[test]
    fn wrong_solution_fails() {
        let mut p = TowerPuzzle::new(1, PuzzleKind::Calibrate);
        // Fill with wrong values.
        for i in 0..p.input_count() {
            p.set_input(i, 99);
        }
        assert!(!p.submit());
        assert!(!p.is_solved());
        assert_eq!(p.attempts, 1);
    }

    #[test]
    fn all_puzzle_kinds_solvable() {
        for kind in [
            PuzzleKind::AlignRelay,
            PuzzleKind::DecodeSignal,
            PuzzleKind::RoutePower,
            PuzzleKind::Calibrate,
            PuzzleKind::Handshake,
        ] {
            let mut p = TowerPuzzle::new(3, kind);
            let n = p.input_count();
            // Solve by brute force over small ranges.
            let ranges: Vec<u8> = (0..n).map(|i| p.max_value(i)).collect();
            let mut idx = vec![0u8; n];
            loop {
                for i in 0..n {
                    p.set_input(i, idx[i]);
                }
                if p.submit() {
                    break;
                }
                // Increment like a counter.
                let mut carry = true;
                let mut i = 0;
                while carry && i < n {
                    idx[i] += 1;
                    if idx[i] > ranges[i] {
                        idx[i] = 0;
                        carry = true;
                    } else {
                        carry = false;
                    }
                    i += 1;
                }
                if carry {
                    break; // exhausted
                }
            }
            assert!(p.is_solved(), "puzzle kind {:?} unsolvable", kind);
        }
    }

    #[test]
    fn out_of_range_input_rejected() {
        let mut p = TowerPuzzle::new(1, PuzzleKind::AlignRelay);
        assert!(!p.set_input(99, 0));
    }
}
