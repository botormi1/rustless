//! The hook and the rope: what it takes to swing like a pendulum.

use crate::world::GRAVITY;
use eframe::egui::{Pos2, Vec2, vec2};

/// How high above his feet his hands hold the rope.
pub const GRIP_HEIGHT: f32 = 64.0;

/// A swing that starts in the middle of a jump. An angle of 0.0 hangs straight down
/// from the hook, and a positive angle is to the right of it.
#[derive(Clone, Copy)]
pub struct Swing {
    /// How he jumps, and how long he flies before the rope pulls tight.
    pub jump: Vec2,
    pub catch_time: f32,
    pub hook: Pos2,
    pub length: f32,
    pub start_angle: f32,
    pub start_speed: f32,
    pub release_angle: f32,
}

impl Swing {
    pub fn direction(&self) -> f32 {
        self.jump.x.signum()
    }

    pub fn hands_at(&self, angle: f32) -> Pos2 {
        self.hook + self.length * vec2(angle.sin(), angle.cos())
    }

    /// Falling along the arc makes him faster, and rising makes him slower.
    pub fn speed_at(&self, angle: f32) -> f32 {
        let fallen = self.length * (angle.cos() - self.start_angle.cos());
        let speed_squared = self.start_speed.powi(2) + 2.0 * GRAVITY * fallen;
        speed_squared.max(0.0).sqrt().max(40.0)
    }

    pub fn velocity_at(&self, angle: f32) -> Vec2 {
        self.direction() * self.speed_at(angle) * vec2(angle.cos(), -angle.sin())
    }
}
