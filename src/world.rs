//! The world: solid boxes to run on and climb, and the ways to get between them.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use std::collections::VecDeque;

/// How fast things fall. Units are points per second, per second.
pub const GRAVITY: f32 = 900.0;

/// How far from a wall the middle of his body stays while he climbs it.
pub const WALL_GAP: f32 = 13.0;
/// How high above his feet his hands hold on to a wall.
pub const HAND_HEIGHT: f32 = 48.0;

/// Roughly how tall Run is, used to check that his head has room.
const BODY_HEIGHT: f32 = 66.0;
const HIGHEST_JUMP: f32 = 125.0;
const FASTEST_JUMP: f32 = 330.0;
const LONGEST_CLIMB: f32 = 420.0;
/// The space kept free between boxes, so that he fits everywhere.
const HEADROOM: f32 = 90.0;

/// A way to get from one box to another.
#[derive(Clone, Copy)]
pub struct Link {
    /// Where to stand before leaving.
    pub from_x: f32,
    /// The number of the box it leads to.
    pub to: usize,
    pub way: Way,
}

/// Every place here is where his feet are, also while he hangs on a wall.
#[derive(Clone, Copy)]
pub enum Way {
    Jump {
        land: Pos2,
    },
    /// Grab the side of the box, climb it and pull himself up on top.
    ClimbBox {
        grab: Pos2,
        top: Pos2,
        facing: f32,
    },
    /// Climb the side of the screen, then leap across to the box.
    ClimbScreen {
        grab: Pos2,
        leave: Pos2,
        land: Pos2,
        facing: f32,
    },
    /// Turn around, hang from the edge by the hands and let go.
    LowerDown {
        hang: Pos2,
        land: Pos2,
        facing: f32,
    },
}

pub struct World {
    pub size: Vec2,
    /// Box 0 is the floor. In screen coordinates, a bigger `y` is lower down.
    pub boxes: Vec<Rect>,
}

impl World {
    /// Scatters boxes over a screen of this size, differently every time.
    /// One day they will be real windows and paragraphs.
    pub fn scattered(size: Vec2) -> Self {
        let floor = Rect::from_min_max(pos2(0.0, size.y - 3.0), size.to_pos2());
        let mut world = Self {
            size,
            boxes: vec![floor],
        };
        for _ in 0..300 {
            let box_size = vec2(random_between(110.0, 330.0), random_between(16.0, 120.0));
            let corner = pos2(
                random_between(45.0, size.x - box_size.x - 45.0),
                random_between(110.0, size.y - box_size.y - HEADROOM - 5.0),
            );
            world.add_if_useful(Rect::from_min_size(corner, box_size));
        }
        world
    }

    /// Keeps a box only if it has space around it and Run can still get everywhere.
    fn add_if_useful(&mut self, new: Rect) {
        let personal_space = new.expand2(vec2(45.0, HEADROOM));
        if self.boxes.iter().any(|old| old.intersects(personal_space)) {
            return;
        }
        self.boxes.push(new);
        // A new box can also block the way to an older one, so check them all.
        let all_connected = (1..self.boxes.len())
            .all(|other| self.route(0, other).is_some() && self.route(other, 0).is_some());
        if !all_connected {
            self.boxes.pop();
        }
    }

    /// How far it is from a pair of feet up to the next box above them.
    pub fn space_above(&self, feet: Pos2) -> f32 {
        let above = self.boxes.iter().filter(|b| {
            b.bottom() < feet.y && feet.x > b.left() - 20.0 && feet.x < b.right() + 20.0
        });
        above.map(|b| feet.y - b.bottom()).fold(feet.y, f32::min)
    }

    /// Finds the way from one box to another with the fewest links.
    pub fn route(&self, start: usize, goal: usize) -> Option<Vec<Link>> {
        // For each box, remember the route that first reached it.
        let mut routes: Vec<Option<Vec<Link>>> = vec![None; self.boxes.len()];
        routes[start] = Some(vec![]);
        let mut to_visit = VecDeque::from([start]);

        while let Some(here) = to_visit.pop_front() {
            if here == goal {
                break;
            }
            for next in 0..self.boxes.len() {
                if routes[next].is_some() {
                    continue;
                }
                if let Some(link) = self.find_link(here, next) {
                    let mut route = routes[here].clone().unwrap_or_default();
                    route.push(link);
                    routes[next] = Some(route);
                    to_visit.push_back(next);
                }
            }
        }
        routes[goal].take()
    }

    /// Any way across will do: a jump if there is one, and otherwise a climb.
    fn find_link(&self, from: usize, to: usize) -> Option<Link> {
        let jump = (0..150).find_map(|_| self.imagine_jump(from, to));
        let lower = || (0..10).find_map(|_| self.imagine_lowering_down(from, to));
        let climb_box = || (0..60).find_map(|_| self.imagine_climbing_box(from, to));
        let climb_screen = || (0..60).find_map(|_| self.imagine_climbing_screen(from, to));
        jump.or_else(lower).or_else(climb_box).or_else(climb_screen)
    }

    /// Imagines many ways across, for him to choose from.
    pub fn ways(&self, from: usize, to: usize) -> Vec<Link> {
        let jumps = (0..80).filter_map(|_| self.imagine_jump(from, to));
        let lower = (0..4).filter_map(|_| self.imagine_lowering_down(from, to));
        let climb_box = (0..12).filter_map(|_| self.imagine_climbing_box(from, to));
        let climb_screen = (0..12).filter_map(|_| self.imagine_climbing_screen(from, to));
        jumps
            .chain(lower)
            .chain(climb_box)
            .chain(climb_screen)
            .collect()
    }

    fn imagine_jump(&self, from: usize, to: usize) -> Option<Link> {
        let start = self.boxes[from];
        let goal = self.boxes[to];
        if start.top() - goal.top() > HIGHEST_JUMP {
            return None;
        }

        let direction = random_direction();
        let (from_x, land_x) = if goal.top() < start.top() {
            // Going up: stand clear of the goal's edge, land a little way in.
            let edge = near_side(goal, direction);
            let run_up = random_between(20.0, 130.0);
            let landing = random_between(14.0, 60.0);
            (edge - direction * run_up, edge + direction * landing)
        } else {
            // Going down or across: leave from the very edge.
            let edge = near_side(start, -direction);
            let step_back = random_between(4.0, 14.0);
            let reach = random_between(30.0, 220.0);
            (edge - direction * step_back, edge + direction * reach)
        };

        let land = pos2(land_x, goal.top());
        let possible = has_room_at(start, from_x)
            && has_room_at(goal, land_x)
            && self.can_leap(pos2(from_x, start.top()), land);
        possible.then_some(Link {
            from_x,
            to,
            way: Way::Jump { land },
        })
    }

    fn imagine_climbing_box(&self, from: usize, to: usize) -> Option<Link> {
        let start = self.boxes[from];
        let goal = self.boxes[to];
        let facing = random_direction();
        let x = near_side(goal, facing) - facing * WALL_GAP;

        // With his hands on the top edge he is done. With his hands near the
        // bottom of the side, his feet still dangle below the box.
        let top = pos2(x, goal.top() + HAND_HEIGHT);
        let lowest = (goal.bottom() + 35.0).max(top.y);
        let grab = pos2(x, random_between(top.y, lowest));
        self.imagine_grab(start, grab, facing)
            .filter(|_| self.wall_is_free(top, grab))
            .map(|from_x| Link {
                from_x,
                to,
                way: Way::ClimbBox { grab, top, facing },
            })
    }

    fn imagine_climbing_screen(&self, from: usize, to: usize) -> Option<Link> {
        let start = self.boxes[from];
        let goal = self.boxes[to];
        // Facing the left side of the screen he leaps to the right, and the other
        // way round.
        let facing = random_direction();
        let wall = if facing > 0.0 { self.size.x } else { 0.0 };
        let x = wall - facing * WALL_GAP;

        let grab = pos2(x, start.top() - random_between(20.0, 90.0));
        let leave = pos2(x, goal.top() + random_between(-90.0, 70.0));
        let landing = random_between(14.0, 60.0);
        let land = pos2(near_side(goal, -facing) - facing * landing, goal.top());

        let climb = grab.y - leave.y;
        let possible = climb > 40.0
            && climb < LONGEST_CLIMB
            && leave.y > BODY_HEIGHT + 20.0
            && has_room_at(goal, land.x)
            && self.wall_is_free(leave, grab)
            && self.can_leap(leave, land);
        if !possible {
            return None;
        }
        let from_x = self.imagine_grab(start, grab, facing)?;
        Some(Link {
            from_x,
            to,
            way: Way::ClimbScreen {
                grab,
                leave,
                land,
                facing,
            },
        })
    }

    fn imagine_lowering_down(&self, from: usize, to: usize) -> Option<Link> {
        let start = self.boxes[from];
        let goal = self.boxes[to];
        // He faces the box while he hangs from its side.
        let facing = random_direction();
        let edge = near_side(start, facing);
        let x = edge - facing * WALL_GAP;
        let hang = pos2(x, start.top() + HAND_HEIGHT);
        let land = pos2(x, goal.top());

        let possible = goal.top() > hang.y + 15.0
            && has_room_at(goal, x)
            && self.wall_is_free(hang, land - vec2(0.0, 1.0));
        let way = Way::LowerDown { hang, land, facing };
        possible.then_some(Link {
            from_x: edge + facing * 12.0,
            to,
            way,
        })
    }

    /// Finds a place to jump from so that he can grab a wall. Returns its `x`.
    fn imagine_grab(&self, start: Rect, grab: Pos2, facing: f32) -> Option<f32> {
        let height = start.top() - grab.y;
        let from_x = grab.x - facing * random_between(0.0, 100.0);
        let possible = height > 12.0
            && height < HIGHEST_JUMP
            && has_room_at(start, from_x)
            && self.can_leap(pos2(from_x, start.top()), grab);
        possible.then_some(from_x)
    }

    /// Is there nothing in the way of his body while he climbs between two heights?
    fn wall_is_free(&self, top: Pos2, bottom: Pos2) -> bool {
        let half_body = WALL_GAP - 1.0;
        let path = Rect::from_min_max(
            pos2(top.x - half_body, top.y - BODY_HEIGHT),
            pos2(bottom.x + half_body, bottom.y),
        );
        path.left() >= 0.0
            && path.right() <= self.size.x
            && !self.boxes.iter().any(|b| b.intersects(path))
    }

    /// Can he leap this far without bumping into a box? Follows the leap in small
    /// steps and checks his feet, middle and head.
    fn can_leap(&self, start: Pos2, land: Pos2) -> bool {
        const STEPS: usize = 24;
        let (velocity, flight_time) = launch(start, land);
        if velocity.x.abs() > FASTEST_JUMP {
            return false;
        }
        (0..=STEPS).all(|step| {
            let time = flight_time * (0.02 + 0.96 * step as f32 / STEPS as f32);
            let feet = start + velocity * time + vec2(0.0, GRAVITY * time * time / 2.0);
            [0.0, 0.5, 1.0].iter().all(|part| {
                let point = feet - vec2(0.0, part * BODY_HEIGHT);
                !self
                    .boxes
                    .iter()
                    .any(|b| b.expand2(vec2(5.0, -0.5)).contains(point))
            })
        })
    }
}

/// The push needed to fly from `start` to `land`, and how long the flight takes.
pub fn launch(start: Pos2, land: Pos2) -> (Vec2, f32) {
    let distance = land.x - start.x;
    let clearance = 12.0 + 0.2 * distance.abs().min(100.0);
    let top = start.y.min(land.y) - clearance;

    let time_up = (2.0 * (start.y - top) / GRAVITY).sqrt();
    let time_down = (2.0 * (land.y - top) / GRAVITY).sqrt();
    let flight_time = time_up + time_down;
    (
        vec2(distance / flight_time, -GRAVITY * time_up),
        flight_time,
    )
}

/// The side he meets first when he comes towards a box in this direction.
fn near_side(b: Rect, direction: f32) -> f32 {
    if direction > 0.0 { b.left() } else { b.right() }
}

fn has_room_at(b: Rect, x: f32) -> bool {
    x >= b.left() + 4.0 && x <= b.right() - 4.0
}

/// 1.0 is to the right, -1.0 is to the left.
pub fn random_direction() -> f32 {
    if fastrand::bool() { 1.0 } else { -1.0 }
}

pub fn random_between(low: f32, high: f32) -> f32 {
    low + (high - low) * fastrand::f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_box_can_be_reached_from_every_other() {
        for seed in 0..6 {
            fastrand::seed(seed);
            let world = World::scattered(vec2(1500.0, 850.0));
            let count = world.boxes.len();
            assert!(count > 6, "only {count} places to play");

            for start in 0..count {
                for goal in 0..count {
                    // A hard way may take him more than one try to imagine.
                    let found = (0..5).any(|_| world.route(start, goal).is_some());
                    assert!(found, "world {seed}: no way from {start} to {goal}");
                }
            }
        }
    }
}
