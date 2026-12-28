//! Touch: how the desktop answers when Run lands, grabs and pushes off.
//!
//! Nothing on the real screen moves. The edge he touches shows up as an ink line
//! that gives under him and springs back, and small drops of ink fly off.

use crate::world::{GRAVITY, random_between};
use eframe::egui::{Pos2, Vec2, vec2};

/// How far along an edge his touch can be seen, to either side.
pub const REACH: f32 = 34.0;
/// A bigger number makes edges stiffer, so that they shake faster.
const STIFFNESS: f32 = 700.0;
/// How quickly an edge comes to rest.
const DAMPING: f32 = 15.0;
const DROP_LIFE: f32 = 0.55;

/// A piece of an edge that gives a little.
pub struct Edge {
    pub place: Pos2,
    /// The way he pushes it: down on a floor, sideways on a wall.
    pub push: Vec2,
    /// How much edge there is before and after the place he touches.
    pub before: f32,
    pub after: f32,
    /// How far it gives at this moment. It swings around `weight`.
    pub depth: f32,
    speed: f32,
    weight: f32,
    /// True for as long as he stands on it or holds on to it.
    held: bool,
}

pub struct Drop {
    pub place: Pos2,
    pub size: f32,
    velocity: Vec2,
    age: f32,
}

#[derive(Default)]
pub struct Touch {
    pub edges: Vec<Edge>,
    pub drops: Vec<Drop>,
}

impl Touch {
    /// He hits an edge at some speed. `weight` is how far it keeps giving while he
    /// hangs on it. `ends` are the two corners of that side of the box.
    pub fn press(&mut self, place: Pos2, push: Vec2, ends: [f32; 2], speed: f32, weight: f32) {
        self.release();
        // Floors run from left to right, and walls run from top to bottom.
        let along = if push.x == 0.0 { place.x } else { place.y };
        self.edges.push(Edge {
            place,
            push,
            before: (along - ends[0]).clamp(0.0, REACH),
            after: (ends[1] - along).clamp(0.0, REACH),
            depth: 0.0,
            speed: speed * 0.55,
            weight,
            held: true,
        });
    }

    /// He lets go of everything.
    pub fn release(&mut self) {
        for edge in &mut self.edges {
            edge.held = false;
            edge.weight = 0.0;
        }
    }

    /// Ink flies off. `strength` is 0.0 for a light step and 1.0 for a hard landing.
    pub fn splash(&mut self, place: Pos2, direction: f32, strength: f32) {
        let count = 1 + (5.0 * strength) as usize;
        for _ in 0..count {
            let sideways = direction * 60.0 + random_between(-90.0, 90.0) * strength;
            let up = random_between(40.0, 70.0 + 120.0 * strength);
            self.drops.push(Drop {
                place,
                size: random_between(1.6, 2.4 + 2.0 * strength),
                velocity: vec2(sideways, -up),
                age: 0.0,
            });
        }
    }

    /// How far his body moves along with the edge that he touches.
    pub fn give(&self) -> Vec2 {
        match self.edges.last() {
            Some(edge) if edge.held => edge.push * edge.depth,
            _ => Vec2::ZERO,
        }
    }

    pub fn update(&mut self, dt: f32) {
        for edge in &mut self.edges {
            let spring = (edge.weight - edge.depth) * STIFFNESS;
            edge.speed += (spring - edge.speed * DAMPING) * dt;
            edge.depth += edge.speed * dt;
        }
        self.edges
            .retain(|edge| edge.held || edge.depth.abs() > 0.1 || edge.speed.abs() > 3.0);

        for drop in &mut self.drops {
            drop.velocity.y += GRAVITY * dt;
            drop.place += drop.velocity * dt;
            drop.age += dt;
        }
        self.drops.retain(|drop| drop.age < DROP_LIFE);
    }
}

impl Edge {
    /// The bent edge, as points from one end to the other.
    pub fn line(&self) -> Vec<Pos2> {
        let along = vec2(self.push.y.abs(), self.push.x.abs());
        let point = |step: i32| {
            let far = -self.before + (self.before + self.after) * step as f32 / 12.0;
            let share = 1.0 - (far / REACH).powi(2);
            self.place + along * far + self.push * self.depth * share * share
        };
        (0..=12).map(point).collect()
    }

    /// The line is clear while the edge gives, and is gone when it is at rest.
    pub fn visibility(&self) -> f32 {
        (self.depth.abs() / 1.5).min(1.0)
    }
}

impl Drop {
    /// Drops get smaller until they are gone.
    pub fn radius(&self) -> f32 {
        self.size * (1.0 - self.age / DROP_LIFE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn an_edge_gives_a_little_and_then_comes_to_rest() {
        let mut touch = Touch::default();
        let hardest_landing = 480.0;
        touch.press(
            pos2(50.0, 0.0),
            vec2(0.0, 1.0),
            [0.0, 100.0],
            hardest_landing,
            0.0,
        );
        touch.splash(pos2(50.0, 0.0), 1.0, 1.0);

        let mut deepest = 0.0_f32;
        for _ in 0..240 {
            touch.update(1.0 / 120.0);
            deepest = deepest.max(touch.give().y);
        }
        assert!((3.0..10.0).contains(&deepest), "it gave {deepest}");
        touch.release();
        touch.update(1.0 / 120.0);
        assert!(touch.edges.is_empty() && touch.drops.is_empty());
    }
}
