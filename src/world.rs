//! The world: the platforms Run can stand on, and how to jump between them.

use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::collections::VecDeque;

/// How fast things fall. Units are points per second, per second.
pub const GRAVITY: f32 = 900.0;

/// Roughly how tall Run is, used to check that his head has room.
const BODY_HEIGHT: f32 = 60.0;

const HIGHEST_CLIMB: f32 = 125.0;
const FASTEST_JUMP: f32 = 330.0;

/// A flat line to stand on. In screen coordinates, a bigger `y` is lower down.
pub struct Platform {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

impl Platform {
    fn new(left: f32, right: f32, y: f32) -> Self {
        Self { left, right, y }
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    fn has_room_at(&self, x: f32) -> bool {
        x >= self.left + 4.0 && x <= self.right - 4.0
    }
}

/// One jump: where to take off, and where to land.
#[derive(Clone, Copy)]
pub struct Hop {
    pub from_x: f32,
    pub to: usize,
    pub land_x: f32,
}

pub struct World {
    pub size: Vec2,
    pub platforms: Vec<Platform>,
}

impl World {
    /// A hand-made place to play in. One day these lines come from a real desktop.
    pub fn example() -> Self {
        Self {
            size: vec2(960.0, 600.0),
            platforms: vec![
                Platform::new(12.0, 948.0, 560.0),
                Platform::new(620.0, 900.0, 470.0),
                Platform::new(330.0, 540.0, 450.0),
                Platform::new(60.0, 260.0, 380.0),
                Platform::new(380.0, 600.0, 340.0),
                Platform::new(700.0, 880.0, 360.0),
                Platform::new(480.0, 740.0, 240.0),
                Platform::new(130.0, 350.0, 230.0),
                Platform::new(800.0, 920.0, 200.0),
            ],
        }
    }

    /// Finds the jumps that lead from one platform to another, fewest jumps first.
    pub fn route(&self, start: usize, goal: usize) -> Option<Vec<Hop>> {
        // For each platform, remember the route that first reached it.
        let mut routes: Vec<Option<Vec<Hop>>> = vec![None; self.platforms.len()];
        routes[start] = Some(vec![]);
        let mut to_visit = VecDeque::from([start]);

        while let Some(here) = to_visit.pop_front() {
            if here == goal {
                break;
            }
            for next in 0..self.platforms.len() {
                if routes[next].is_some() {
                    continue;
                }
                if let Some(hop) = self.find_hop(here, next) {
                    let mut route = routes[here].clone().unwrap_or_default();
                    route.push(hop);
                    routes[next] = Some(route);
                    to_visit.push_back(next);
                }
            }
        }
        routes[goal].take()
    }

    /// Imagines a few different jumps and returns the first one that works.
    /// The randomness is why Run rarely makes the same jump twice.
    fn find_hop(&self, from: usize, to: usize) -> Option<Hop> {
        (0..16)
            .map(|_| self.imagine_hop(from, to))
            .find(|hop| self.hop_works(from, hop))
    }

    fn imagine_hop(&self, from: usize, to: usize) -> Hop {
        let start = &self.platforms[from];
        let goal = &self.platforms[to];
        let to_the_right = fastrand::bool();
        let direction = if to_the_right { 1.0 } else { -1.0 };

        let (from_x, land_x) = if goal.y < start.y {
            // Going up: stand clear of the goal's edge, land a little way in.
            let edge = if to_the_right { goal.left } else { goal.right };
            let run_up = random_between(20.0, 130.0);
            let landing = random_between(14.0, 60.0);
            (edge - direction * run_up, edge + direction * landing)
        } else {
            // Going down or across: leave from the very edge.
            let edge = if to_the_right {
                start.right
            } else {
                start.left
            };
            let step_back = random_between(4.0, 14.0);
            let reach = random_between(30.0, 220.0);
            (edge - direction * step_back, edge + direction * reach)
        };
        Hop { from_x, to, land_x }
    }

    /// Can Run really make this jump without passing through a platform?
    fn hop_works(&self, from: usize, hop: &Hop) -> bool {
        let start = &self.platforms[from];
        let goal = &self.platforms[hop.to];
        if !start.has_room_at(hop.from_x) || !goal.has_room_at(hop.land_x) {
            return false;
        }
        if start.y - goal.y > HIGHEST_CLIMB {
            return false;
        }
        let takeoff = pos2(hop.from_x, start.y);
        let (velocity, flight_time) = launch(takeoff, pos2(hop.land_x, goal.y));
        velocity.x.abs() <= FASTEST_JUMP && self.path_is_clear(takeoff, velocity, flight_time)
    }

    /// Follows the jump in small steps and checks what the feet and head cross.
    fn path_is_clear(&self, start: Pos2, velocity: Vec2, flight_time: f32) -> bool {
        const STEPS: usize = 24;
        let feet_at = |step: usize| {
            let time = flight_time * (0.02 + 0.96 * step as f32 / STEPS as f32);
            start + velocity * time + vec2(0.0, GRAVITY * time * time / 2.0)
        };
        (0..STEPS).all(|step| {
            let (before, after) = (feet_at(step), feet_at(step + 1));
            let head = vec2(0.0, -BODY_HEIGHT);
            !self.crosses_platform(before, after)
                && !self.crosses_platform(before + head, after + head)
        })
    }

    fn crosses_platform(&self, before: Pos2, after: Pos2) -> bool {
        self.platforms.iter().any(|platform| {
            let crosses_line = (before.y < platform.y) != (after.y < platform.y);
            crosses_line && after.x > platform.left - 5.0 && after.x < platform.right + 5.0
        })
    }
}

/// The push needed to fly from `start` to `land`, and how long the flight takes.
pub fn launch(start: Pos2, land: Pos2) -> (Vec2, f32) {
    let distance = land.x - start.x;
    let clearance = 22.0 + 0.1 * distance.abs();
    let top = start.y.min(land.y) - clearance;

    let time_up = (2.0 * (start.y - top) / GRAVITY).sqrt();
    let time_down = (2.0 * (land.y - top) / GRAVITY).sqrt();
    let flight_time = time_up + time_down;
    (
        vec2(distance / flight_time, -GRAVITY * time_up),
        flight_time,
    )
}

pub fn random_between(low: f32, high: f32) -> f32 {
    low + (high - low) * fastrand::f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_platform_can_be_reached_from_every_other() {
        fastrand::seed(1);
        let world = World::example();
        for start in 0..world.platforms.len() {
            for goal in 0..world.platforms.len() {
                assert!(world.route(start, goal).is_some(), "{start} -> {goal}");
            }
        }
    }
}
