//! Run's mind: how he feels, where he is going, and what he does along the way.
//!
//! The mind never moves the body. It only writes a short plan, a list of steps,
//! and the body in `run.rs` carries it out.

use crate::world::{Link, Way, World, random_between};
use eframe::egui::{Pos2, pos2};
use std::collections::VecDeque;

const WALK: f32 = 65.0;
const JOG: f32 = 170.0;
const SPRINT: f32 = 290.0;

/// One thing on Run's to-do list.
#[derive(Clone, Copy)]
pub enum Step {
    MoveTo {
        x: f32,
        speed: f32,
    },
    /// Turn towards the right (1.0) or the left (-1.0).
    Face(f32),
    Jump(Leap),
    /// Climb the wall he is holding on to, up to this height.
    ClimbTo(f32),
    /// Get from hanging on the edge to standing on top of this box.
    PullUp {
        onto: usize,
    },
    Roll,
    Act(Gesture, f32),
}

#[derive(Clone, Copy)]
pub struct Leap {
    pub land: Pos2,
    pub onto: Onto,
    pub flip: bool,
}

/// What a leap ends on.
#[derive(Clone, Copy)]
pub enum Onto {
    Box(usize),
    /// A wall to hold on to, to his right (1.0) or his left (-1.0).
    Wall(f32),
}

/// Things Run does in one place. In a plan, each comes with its length in seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    LookAround,
    PeekDown,
    Stretch,
    TapFoot,
    Cheer,
    CatchBreath,
    Sit,
    SitOnEdge,
    Nap,
}

impl Gesture {
    pub fn is_restful(self) -> bool {
        matches!(
            self,
            Self::CatchBreath | Self::Sit | Self::SitOnEdge | Self::Nap
        )
    }
}

/// The place he is trying to reach.
#[derive(Clone, Copy)]
pub struct Destination {
    pub on_box: usize,
    pub place: Pos2,
}

pub struct Mind {
    // Every feeling goes from 0.0 (none) to 1.0 (very strong).
    pub energy: f32,
    pub restlessness: f32,
    /// Rises quickly with effort and fades in seconds. It drives his breathing.
    pub breathless: f32,

    pub destination: Destination,
    /// The links he still has to take to get there.
    route: VecDeque<Link>,
    clock: f32,
    /// When he last stood on each box.
    last_visit: Vec<f32>,
}

impl Mind {
    pub fn new(world: &World, here: usize, position: Pos2) -> Self {
        let mut mind = Self {
            energy: 0.9,
            restlessness: 0.6,
            breathless: 0.0,
            destination: Destination {
                on_box: here,
                place: position,
            },
            route: VecDeque::new(),
            clock: 0.0,
            last_visit: vec![-60.0; world.boxes.len()],
        };
        mind.choose_destination(world, here);
        mind
    }

    /// Feelings drift all the time. `effort` is 0.0 when still and 1.0 in a sprint.
    pub fn feel(&mut self, dt: f32, effort: f32, resting: bool) {
        self.clock += dt;
        let recovery = if resting { 0.055 } else { 0.004 };
        let drift = |value: f32, per_second: f32| (value + per_second * dt).clamp(0.0, 1.0);

        self.energy = drift(self.energy, recovery - 0.03 * effort);
        self.restlessness = drift(self.restlessness, 0.03 - 0.12 * effort);
        self.breathless = drift(self.breathless, 0.18 * effort - 0.07);
    }

    pub fn spend(&mut self, energy: f32) {
        self.energy = (self.energy - energy).max(0.0);
        self.breathless = (self.breathless + energy * 3.0).min(1.0);
    }

    pub fn arrived_at(&mut self, on_box: usize) {
        self.last_visit[on_box] = self.clock;
    }

    /// Called whenever the plan runs out. Returns the next plan.
    pub fn decide(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let goal = self.destination;
        if here == goal.on_box && (goal.place.x - position.x).abs() < 8.0 {
            self.choose_destination(world, here);
            return self.celebrate();
        }
        // The more tired he is, the harder it gets to ignore.
        let tiredness_he_ignores = random_between(0.55, 0.85);
        if 1.0 - self.energy > tiredness_he_ignores {
            return self.rest(world, here, position);
        }
        self.travel(world, here, position)
    }

    /// Picks a place he hasn't been to for a while, and works out how to get there.
    fn choose_destination(&mut self, world: &World, here: usize) {
        let mut best = 0.0;
        for on_box in 0..world.boxes.len() {
            let away_for = self.clock - self.last_visit[on_box];
            let appeal = away_for * random_between(0.3, 1.0);
            if on_box == here || appeal <= best {
                continue;
            }
            if let Some(route) = world.route(here, on_box) {
                let area = world.boxes[on_box];
                let x = random_between(area.left() + 25.0, area.right() - 25.0);
                self.destination = Destination {
                    on_box,
                    place: pos2(x, area.top()),
                };
                self.route = route.into();
                best = appeal;
            }
        }
    }

    /// The next stretch of the journey, with some fun along the way.
    fn travel(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let mut plan = vec![];
        let mut on_box = here;
        let mut x = position.x;
        // One speed for the whole stretch, so that he moves with purpose.
        let speed = self.pace();

        if fastrand::f32() < 0.35 * self.restlessness + 0.1 {
            plan.extend(self.moment_of_fun(on_box, position));
        }
        for _ in 0..fastrand::usize(2..=4) {
            let Some(link) = self.route.pop_front() else {
                // The last stretch: he is on the right box already.
                self.go_along(&mut plan, x, self.destination.place.x, speed);
                break;
            };
            self.go_along(&mut plan, x, link.from_x, speed);
            self.take_link(&mut plan, link, world.boxes[on_box].top());
            on_box = link.to;
            x = arrival_x(link);
        }
        plan
    }

    /// Runs along a box. On a long stretch he may throw in a roll.
    fn go_along(&self, plan: &mut Vec<Step>, from: f32, to: f32, speed: f32) {
        let feels_like_rolling = fastrand::f32() < 0.4 * self.energy;
        if (to - from).abs() > 260.0 && feels_like_rolling {
            let middle = from + (to - from) * random_between(0.3, 0.5);
            plan.push(Step::MoveTo { x: middle, speed });
            plan.push(Step::Roll);
        }
        plan.push(Step::MoveTo { x: to, speed });
    }

    fn take_link(&self, plan: &mut Vec<Step>, link: Link, start_y: f32) {
        let onto = Onto::Box(link.to);
        match link.way {
            Way::Jump { land } => {
                // Before a long drop he may stop and look first.
                if land.y - start_y > 180.0 && fastrand::f32() < 0.4 {
                    plan.push(Step::Act(Gesture::PeekDown, random_between(0.6, 1.4)));
                }
                let flip = self.energy > 0.5 && fastrand::f32() < 0.2;
                plan.push(Step::Jump(Leap { land, onto, flip }));
            }
            Way::ClimbBox { grab, top, facing } => {
                plan.push(Step::Jump(Leap {
                    land: grab,
                    onto: Onto::Wall(facing),
                    flip: false,
                }));
                plan.push(Step::ClimbTo(top.y));
                plan.push(Step::PullUp { onto: link.to });
            }
            Way::ClimbScreen {
                grab,
                leave,
                land,
                facing,
            } => {
                plan.push(Step::Jump(Leap {
                    land: grab,
                    onto: Onto::Wall(facing),
                    flip: false,
                }));
                plan.push(Step::ClimbTo(leave.y));
                plan.push(Step::Jump(Leap {
                    land,
                    onto,
                    flip: false,
                }));
            }
        }
    }

    fn moment_of_fun(&self, here: usize, position: Pos2) -> Vec<Step> {
        let hop = |flip| {
            Step::Jump(Leap {
                land: position,
                onto: Onto::Box(here),
                flip,
            })
        };
        match fastrand::u32(0..6) {
            0 if self.energy > 0.5 => vec![hop(true)],
            1 if self.energy > 0.4 => vec![hop(false); fastrand::usize(1..=3)],
            2 => vec![Step::Act(Gesture::TapFoot, random_between(1.0, 2.0))],
            3 => vec![Step::Act(Gesture::Stretch, random_between(1.4, 2.2))],
            _ => vec![Step::Act(Gesture::LookAround, random_between(1.0, 2.6))],
        }
    }

    /// He made it! Sometimes that calls for a dance, sometimes only for a look around.
    fn celebrate(&self) -> Vec<Step> {
        let cheer = Step::Act(Gesture::Cheer, random_between(0.9, 1.9));
        let look = Step::Act(Gesture::LookAround, random_between(0.8, 2.2));
        match fastrand::u32(0..4) {
            0 => vec![cheer, look],
            1 => vec![look],
            _ => vec![cheer],
        }
    }

    fn rest(&self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let mut plan = vec![];
        if self.breathless > 0.4 {
            plan.push(Step::Act(Gesture::CatchBreath, random_between(2.0, 4.0)));
        }
        let long = random_between(7.0, 13.0);
        if self.energy < 0.3 && fastrand::bool() {
            plan.push(Step::Act(Gesture::Sit, random_between(2.0, 4.0)));
            plan.push(Step::Act(Gesture::Nap, long * 1.2));
            plan.push(Step::Act(Gesture::Stretch, 2.2));
        } else if here != 0 && fastrand::f32() < 0.6 {
            // Sit with his legs over the nearest side. The floor (box 0) has none.
            let area = world.boxes[here];
            let direction = (position.x - area.center().x).signum();
            let x = area.center().x + direction * (area.width() / 2.0 - 3.0);
            plan.push(Step::MoveTo { x, speed: WALK });
            plan.push(Step::Face(direction));
            plan.push(Step::Act(Gesture::SitOnEdge, long));
        } else {
            plan.push(Step::Act(Gesture::Sit, long));
        }
        plan
    }

    /// Fresh legs sprint, tired legs walk.
    fn pace(&self) -> f32 {
        let keen = self.energy + random_between(-0.12, 0.12);
        if keen > 0.55 {
            SPRINT * random_between(0.85, 1.0)
        } else if keen > 0.25 {
            JOG * random_between(0.85, 1.15)
        } else {
            WALK * random_between(0.95, 1.2)
        }
    }
}

/// Where he stands after taking a link, before any roll.
fn arrival_x(link: Link) -> f32 {
    match link.way {
        Way::Jump { land } | Way::ClimbScreen { land, .. } => land.x,
        Way::ClimbBox { top, .. } => top.x,
    }
}
