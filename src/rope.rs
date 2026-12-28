//! The hook and the rope: what it takes to swing like a pendulum.

use crate::world::GRAVITY;
use eframe::egui::{Pos2, Vec2, vec2};

/// How high above his feet his hands hold the rope.
pub const GRIP_HEIGHT: f32 = 64.0;
/// The speed he pushes off with.
const PUSH: f32 = 110.0;

/// A swing on a rope of fixed length. An angle of 0.0 hangs straight down, and a
/// positive angle is to the right of the hook.
#[derive(Clone, Copy)]
pub struct Swing {
    pub hook: Pos2,
    pub length: f32,
    pub start_angle: f32,
    pub release_angle: f32,
}

impl Swing {
    pub fn direction(&self) -> f32 {
        (self.release_angle - self.start_angle).signum()
    }

    pub fn hands_at(&self, angle: f32) -> Pos2 {
        self.hook + self.length * vec2(angle.sin(), angle.cos())
    }

    /// Falling along the arc makes him faster, and rising makes him slower.
    pub fn speed_at(&self, angle: f32) -> f32 {
        let fallen = self.length * (angle.cos() - self.start_angle.cos());
        (PUSH * PUSH + 2.0 * GRAVITY * fallen)
            .max(PUSH * PUSH)
            .sqrt()
    }

    pub fn velocity_at(&self, angle: f32) -> Vec2 {
        self.direction() * self.speed_at(angle) * vec2(angle.cos(), -angle.sin())
    }
}
