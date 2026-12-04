//! Player state and movement.
//!
//! The player is a position (float, world-cell coordinates) with facing and
//! velocity. Movement is momentum-based: walking, sprinting, crouching, and
//! climbing (gated by terrain gradient). Collision is against terrain height —
//! the player cannot walk through mountains. No per-frame allocation.

use crate::engine::input::{vk, InputState};
use crate::engine::world::{ChunkCache, SEA_LEVEL};

/// The player's current movement intent, derived from input each frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveIntent {
    None,
    Walk,
    Sprint,
    Crouch,
    Climb,
}

/// The player. Position is in world-cell coordinates (continuous).
pub struct Player {
    /// World-cell position (continuous).
    pub x: f32,
    pub y: f32,
    /// Facing angle in radians (0 = +x / east).
    pub facing: f32,
    /// Current velocity (cells/sec).
    pub vx: f32,
    pub vy: f32,
    /// Current move intent.
    pub intent: MoveIntent,
    /// Whether the player is currently climbing.
    pub climbing: bool,
    /// Walk/sprint speed in cells per second.
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub climb_speed: f32,
}

impl Player {
    pub fn new(x: i32, y: i32) -> Self {
        Player {
            x: x as f32,
            y: y as f32,
            facing: 0.0,
            vx: 0.0,
            vy: 0.0,
            intent: MoveIntent::None,
            climbing: false,
            walk_speed: 4.5,
            sprint_speed: 7.5,
            climb_speed: 2.5,
        }
    }

    /// Derive the move intent from input and update facing.
    pub fn read_input(&mut self, input: &InputState, _dt: f32) {
        // Facing from movement direction (or mouse in the full game).
        let mut dx = 0.0f32;
        let mut dy = 0.0f32;
        let mut moving = false;

        // WASD / arrow keys.
        if input.key_down(vk::VK_W) || input.key_down(vk::VK_UP) {
            dy -= 1.0;
            moving = true;
        }
        if input.key_down(vk::VK_S) || input.key_down(vk::VK_DOWN) {
            dy += 1.0;
            moving = true;
        }
        if input.key_down(vk::VK_A) || input.key_down(vk::VK_LEFT) {
            dx -= 1.0;
            moving = true;
        }
        if input.key_down(vk::VK_D) || input.key_down(vk::VK_RIGHT) {
            dx += 1.0;
            moving = true;
        }

        if moving {
            let len = (dx * dx + dy * dy).sqrt();
            if len > 0.0 {
                dx /= len;
                dy /= len;
            }
            self.facing = dy.atan2(dx);
        }

        // Determine intent.
        let sprinting = input.key_down(vk::VK_SHIFT) && moving;
        let crouching = input.key_down(vk::VK_C) && moving;
        if !moving {
            self.intent = MoveIntent::None;
        } else if crouching {
            self.intent = MoveIntent::Crouch;
        } else if sprinting {
            self.intent = MoveIntent::Sprint;
        } else {
            self.intent = MoveIntent::Walk;
        }
    }

    /// Update position from intent, applying collision against terrain height.
    /// `cache` provides height lookup; `dt` is the fixed timestep in seconds.
    pub fn update(&mut self, cache: &mut ChunkCache, dt: f32) {
        let (dx, dy) = match self.intent {
            MoveIntent::None => (0.0, 0.0),
            MoveIntent::Walk => {
                let (dx, dy) = self.dir_from_facing();
                (dx * self.walk_speed, dy * self.walk_speed)
            }
            MoveIntent::Sprint => {
                let (dx, dy) = self.dir_from_facing();
                (dx * self.sprint_speed, dy * self.sprint_speed)
            }
            MoveIntent::Crouch => {
                let (dx, dy) = self.dir_from_facing();
                (dx * self.walk_speed * 0.6, dy * self.walk_speed * 0.6)
            }
            MoveIntent::Climb => {
                let (dx, dy) = self.dir_from_facing();
                (dx * self.climb_speed, dy * self.climb_speed)
            }
        };

        // Attempt X movement, then Y, checking height at each target.
        let new_x = self.x + dx * dt;
        if self.can_stand(cache, new_x, self.y) {
            self.x = new_x;
        }
        let new_y = self.y + dy * dt;
        if self.can_stand(cache, self.x, new_y) {
            self.y = new_y;
        }

        // Climbing: if the target cell is much higher and the player is
        // pressing toward it, allow vertical ascent (simplified).
        self.climbing = false;
        if self.intent == MoveIntent::Climb {
            let ahead = self.x + dx * dt * 0.5;
            let ahead_y = self.y + dy * dt * 0.5;
            let h_here = cache.height_at_world(self.x as i32, self.y as i32);
            let h_ahead = cache.height_at_world(ahead as i32, ahead_y as i32);
            if h_ahead > h_here + 2 {
                self.climbing = true;
            }
        }
    }

    /// Whether the player can stand at (x, y): the cell must be above water
    /// and not blocked by a steep cliff (height difference to current position
    /// within a climbable threshold).
    fn can_stand(&self, cache: &mut ChunkCache, x: f32, y: f32) -> bool {
        let xi = x.round() as i32;
        let yi = y.round() as i32;
        let h = cache.height_at_world(xi, yi);
        if h < SEA_LEVEL {
            return false; // water is not walkable
        }
        // Climbable height difference (allow climbing up to ~6 height units).
        let h_here = cache.height_at_world(self.x as i32, self.y as i32);
        (h - h_here).abs() <= 6 || self.intent == MoveIntent::Climb
    }

    fn dir_from_facing(&self) -> (f32, f32) {
        (self.facing.cos(), self.facing.sin())
    }

    /// The world-cell coordinate of the player (rounded).
    pub fn cell(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::input::InputState;

    #[test]
    fn player_starts_at_position() {
        let p = Player::new(10, 20);
        assert_eq!(p.cell(), (10, 20));
        assert_eq!(p.intent, MoveIntent::None);
    }

    #[test]
    fn input_sets_facing() {
        let mut p = Player::new(0, 0);
        let mut input = InputState::default();
        input.pressed[vk::VK_D as usize] = true;
        input.keys[vk::VK_D as usize] = true;
        p.read_input(&input, 0.016);
        assert_eq!(p.intent, MoveIntent::Walk);
        // facing east (+x) => angle near 0
        assert!(p.facing.abs() < 0.1);
    }

    #[test]
    fn sprint_intent() {
        let mut p = Player::new(0, 0);
        let mut input = InputState::default();
        input.keys[vk::VK_W as usize] = true;
        input.keys[vk::VK_SHIFT as usize] = true;
        p.read_input(&input, 0.016);
        assert_eq!(p.intent, MoveIntent::Sprint);
    }
}
