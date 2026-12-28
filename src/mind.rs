//! Run's mind: how he feels, and what he decides to do about it.
//!
//! The mind never moves the body. It only writes a short plan, a list of steps,
//! and the body in `run.rs` carries it out.

use crate::world::{World, random_between};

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
    Jump {
        to: usize,
        land_x: f32,
        flip: bool,
    },
    Roll,
    Act(Gesture, f32),
}

/// Things Run does in one place. In a plan, each comes with its length in seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    LookAround,
    PeekDown,
    Stretch,
    TapFoot,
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

/// The kinds of things he may feel like doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wish {
    Explore,
    Dash,
    ShowOff,
    Wonder,
    Fidget,
    Rest,
}

/// Every feeling goes from 0.0 (none) to 1.0 (very strong).
pub struct Mind {
    pub energy: f32,
    pub restlessness: f32,
    pub curiosity: f32,
    /// Rises quickly with effort and fades in seconds. It drives his breathing.
    pub breathless: f32,
    pub last_wish: Wish,
    clock: f32,
    /// When he last stood on each platform.
    last_visit: Vec<f32>,
}

impl Mind {
    pub fn new(world: &World) -> Self {
        Self {
            energy: 0.9,
            restlessness: 0.6,
            curiosity: 0.6,
            breathless: 0.0,
            last_wish: Wish::Wonder,
            clock: 0.0,
            last_visit: vec![-60.0; world.platforms.len()],
        }
    }

    /// Feelings drift all the time. `effort` is 0.0 when still and 1.0 in a sprint.
    pub fn feel(&mut self, dt: f32, effort: f32, resting: bool) {
        self.clock += dt;
        let recovery = if resting { 0.045 } else { 0.004 };
        let drift = |value: f32, per_second: f32| (value + per_second * dt).clamp(0.0, 1.0);

        self.energy = drift(self.energy, recovery - 0.05 * effort);
        self.curiosity = drift(self.curiosity, 0.03);
        self.restlessness = drift(self.restlessness, 0.045 - 0.2 * effort);
        self.breathless = drift(self.breathless, 0.22 * effort - 0.07);
    }

    pub fn spend(&mut self, energy: f32) {
        self.energy = (self.energy - energy).max(0.0);
        self.breathless = (self.breathless + energy * 3.0).min(1.0);
    }

    pub fn arrived_at(&mut self, platform: usize) {
        let away_for = self.clock - self.last_visit[platform];
        // A place he hasn't seen for a while is more satisfying.
        self.curiosity = (self.curiosity - away_for / 120.0).max(0.0);
        self.last_visit[platform] = self.clock;
    }

    /// Called whenever the plan runs out. Returns the next plan.
    pub fn decide(&mut self, world: &World, here: usize, x: f32) -> Vec<Step> {
        let wish = self.strongest_wish();
        self.last_wish = wish;
        self.last_visit[here] = self.clock;
        match wish {
            Wish::Explore => self.explore(world, here),
            Wish::Dash => self.dash(world, here, x),
            Wish::ShowOff => self.show_off(here, x),
            Wish::Wonder => self.wonder(world, here),
            Wish::Fidget => self.fidget(),
            Wish::Rest => self.rest(world, here),
        }
    }

    /// Scores every wish from his feelings, adds some whim, and takes the highest.
    fn strongest_wish(&self) -> Wish {
        let tired = 1.0 - self.energy;
        let wishes = [
            (
                Wish::Explore,
                self.energy * (0.5 + self.curiosity + 0.5 * self.restlessness),
            ),
            (Wish::Dash, self.energy * (0.3 + self.restlessness)),
            (
                Wish::ShowOff,
                self.energy * self.energy * (0.3 + self.restlessness),
            ),
            (Wish::Wonder, 0.35 + 0.4 * self.curiosity),
            (Wish::Fidget, 0.45),
            (Wish::Rest, 2.4 * tired * tired),
        ];

        let mut best = (Wish::Wonder, 0.0);
        for (wish, strength) in wishes {
            // Having just done something makes it less tempting.
            let novelty = if wish == self.last_wish { 0.35 } else { 1.0 };
            let score = strength * novelty * random_between(0.5, 1.5);
            if score > best.1 {
                best = (wish, score);
            }
        }
        best.0
    }

    /// Go somewhere he hasn't been for a while.
    fn explore(&self, world: &World, here: usize) -> Vec<Step> {
        let mut goal = here;
        let mut best = 0.0;
        for platform in 0..world.platforms.len() {
            let away_for = self.clock - self.last_visit[platform];
            let appeal = away_for * random_between(0.3, 1.0);
            if platform != here && appeal > best {
                best = appeal;
                goal = platform;
            }
        }

        let mut plan = vec![];
        for hop in world.route(here, goal).unwrap_or_default() {
            plan.push(Step::MoveTo {
                x: hop.from_x,
                speed: self.pace(),
            });
            // Now and then he hesitates at the edge before he dares.
            if fastrand::f32() < 0.2 {
                plan.push(Step::Act(Gesture::PeekDown, random_between(0.5, 1.3)));
            }
            let flip = self.energy > 0.55 && fastrand::f32() < 0.18;
            plan.push(Step::Jump {
                to: hop.to,
                land_x: hop.land_x,
                flip,
            });
        }
        plan
    }

    /// Run for the joy of it, sometimes there and back.
    fn dash(&self, world: &World, here: usize, x: f32) -> Vec<Step> {
        let platform = &world.platforms[here];
        let middle = (platform.left + platform.right) / 2.0;
        let mut go_right = x < middle;
        let mut plan = vec![];
        for _ in 0..fastrand::usize(1..=3) {
            let reach = random_between(0.2, 0.48) * platform.width();
            let target = if go_right {
                middle + reach
            } else {
                middle - reach
            };
            plan.push(Step::MoveTo {
                x: target,
                speed: self.pace().max(JOG),
            });
            if fastrand::f32() < 0.3 {
                plan.push(Step::Roll);
            }
            go_right = !go_right;
        }
        plan
    }

    fn show_off(&self, here: usize, x: f32) -> Vec<Step> {
        match fastrand::u32(0..3) {
            0 => vec![Step::Roll],
            1 => vec![Step::Jump {
                to: here,
                land_x: x,
                flip: true,
            }],
            // A few little hops, never quite the same number.
            _ => vec![
                Step::Jump {
                    to: here,
                    land_x: x,
                    flip: false
                };
                fastrand::usize(1..=3)
            ],
        }
    }

    fn wonder(&self, world: &World, here: usize) -> Vec<Step> {
        if fastrand::bool() {
            return vec![Step::Act(Gesture::LookAround, random_between(1.2, 3.5))];
        }
        let (x, direction) = random_edge(world, here);
        vec![
            Step::MoveTo {
                x,
                speed: random_between(0.8, 1.6) * WALK,
            },
            Step::Face(direction),
            Step::Act(Gesture::PeekDown, random_between(1.0, 2.8)),
        ]
    }

    fn fidget(&self) -> Vec<Step> {
        let gesture = if self.restlessness > 0.6 {
            Gesture::TapFoot
        } else {
            Gesture::Stretch
        };
        vec![Step::Act(gesture, random_between(1.2, 2.4))]
    }

    fn rest(&self, world: &World, here: usize) -> Vec<Step> {
        let mut plan = vec![];
        if self.breathless > 0.4 {
            plan.push(Step::Act(Gesture::CatchBreath, random_between(2.0, 4.0)));
        }
        let long = random_between(8.0, 16.0);
        if self.energy < 0.35 && fastrand::bool() {
            plan.push(Step::Act(Gesture::Sit, random_between(2.0, 4.0)));
            plan.push(Step::Act(Gesture::Nap, long * 1.3));
            plan.push(Step::Act(Gesture::Stretch, 2.2));
        } else if here != 0 && fastrand::f32() < 0.6 {
            // Sit with his legs over the side. The floor (platform 0) has no side.
            let (x, direction) = random_edge(world, here);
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
        let keen = self.energy * random_between(0.5, 1.3);
        if keen > 0.6 {
            SPRINT * random_between(0.85, 1.05)
        } else if keen > 0.2 {
            JOG * random_between(0.8, 1.2)
        } else {
            WALK * random_between(0.9, 1.2)
        }
    }
}

/// Picks one end of a platform, and the direction that faces outwards there.
fn random_edge(world: &World, here: usize) -> (f32, f32) {
    let platform = &world.platforms[here];
    if fastrand::bool() {
        (platform.right - 3.0, 1.0)
    } else {
        (platform.left + 3.0, -1.0)
    }
}
