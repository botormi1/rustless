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
    /// Scatters platforms over a screen of this size, differently every time.
    /// One day they will be the edges of real windows.
    pub fn scattered(size: Vec2) -> Self {
        let floor = Platform::new(0.0, size.x, size.y - 3.0);
        let mut world = Self {
            size,
            platforms: vec![floor],
        };
        for _ in 0..300 {
            let width = random_between(130.0, 330.0);
            let left = random_between(10.0, size.x - width - 10.0);
            let y = random_between(130.0, size.y - 90.0);
            world.add_if_useful(Platform::new(left, left + width, y));
        }
        world
    }

    /// Keeps a platform only if it has space around it and Run can still get everywhere.
    fn add_if_useful(&mut self, new: Platform) {
        let too_close = self.platforms.iter().any(|old| {
            let side_by_side = new.left > old.right + 40.0 || new.right < old.left - 40.0;
            !side_by_side && (new.y - old.y).abs() < 85.0
        });
        if too_close {
            return;
        }
        self.platforms.push(new);
        // A new platform can also block the way to an older one, so check them all.
        let all_connected = (1..self.platforms.len())
            .all(|other| self.route(0, other).is_some() && self.route(other, 0).is_some());
        if !all_connected {
            self.platforms.pop();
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
        (0..200)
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
        for seed in 0..8 {
            fastrand::seed(seed);
            let world = World::scattered(vec2(1500.0, 850.0));
            let count = world.platforms.len();
            assert!(count > 6, "only {count} places to play");

            for start in 0..count {
                for goal in 0..count {
                    // A hard jump may take him more than one try to imagine.
                    let found = (0..5).any(|_| world.route(start, goal).is_some());
                    assert!(found, "world {seed}: no way from {start} to {goal}");
                }
            }
        }
    }
}
