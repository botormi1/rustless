//! Run's mind: how he feels, where he is going, and what he does along the way.
//!
//! The mind never moves the body. It only writes a short plan, a list of steps,
//! and the body in `run.rs` carries it out.

use crate::parkour::{self, Condition, Landing};
use crate::rope::Swing;
use crate::world::{Link, STANDING_ROOM, Surface, Way, World, launch, random_between};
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
    /// Climb up or down the wall he is holding on to, to this height.
    ClimbTo(f32),
    /// Get from hanging on the edge to standing on top.
    PullUp {
        to: usize,
    },
    /// Turn around at the edge and hang from it by the hands.
    LowerDown {
        to: usize,
        hang: Pos2,
    },
    /// Let go of a wall and drop.
    LetGo(Leap),
    /// Aim, and shoot a hook with a rope on it.
    Shoot {
        hook: Pos2,
    },
    Swing(Swing, Leap),
    /// Be pulled up by the rope until he hangs from this place.
    Haul {
        to: usize,
        hang: Pos2,
    },
    Rappel(Leap),
    Roll,
    Act(Gesture, f32),
}

/// A flight through the air, however it starts.
#[derive(Clone, Copy)]
pub struct Leap {
    /// The number of the perch he lands on or grabs.
    pub to: usize,
    pub land: Pos2,
    pub landing: Landing,
    /// Jump with both feet from a standstill, instead of from a run.
    pub standing: bool,
    pub flip: bool,
}

impl Leap {
    /// A plain leap. The special ones change something about it.
    fn plain(to: usize, land: Pos2) -> Self {
        Self {
            to,
            land,
            landing: Landing::Soft,
            standing: false,
            flip: false,
        }
    }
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
    pub perch: usize,
    pub place: Pos2,
}

pub struct Mind {
    // Every feeling goes from 0.0 (none) to 1.0 (very strong).
    pub energy: f32,
    pub restlessness: f32,
    /// Rises quickly with effort and fades in seconds. It drives his breathing.
    pub breathless: f32,

    /// From 0.0 (pure parkour: efficient) to 1.0 (free running: playful).
    style: f32,
    /// He never shows off twice in a row.
    just_showed_off: bool,
    pub destination: Destination,
    /// The links he still has to take to get there.
    route: VecDeque<Link>,
    clock: f32,
    /// When he last was on each perch.
    last_visit: Vec<f32>,
}

impl Mind {
    pub fn new(world: &World, here: usize, position: Pos2, style: f32) -> Self {
        let mut mind = Self {
            energy: 0.9,
            restlessness: 0.6,
            breathless: 0.0,
            style,
            just_showed_off: false,
            destination: Destination {
                perch: here,
                place: position,
            },
            route: VecDeque::new(),
            clock: 0.0,
            last_visit: vec![-60.0; world.perches.len()],
        };
        mind.choose_destination(world, here, position);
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

    pub fn arrived_at(&mut self, perch: usize) {
        self.last_visit[perch] = self.clock;
    }

    fn condition(&self) -> Condition {
        Condition {
            energy: self.energy,
            style: self.style,
        }
    }

    /// Called whenever the plan runs out. Returns the next plan.
    pub fn decide(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let has_room = world.headroom(position) > STANDING_ROOM;
        let goal = self.destination;
        if here == goal.perch && (goal.place.x - position.x).abs() < 8.0 {
            self.choose_destination(world, here, position);
            return self.celebrate();
        }
        // The more tired he is, the harder it gets to ignore.
        let tiredness_he_ignores = random_between(0.55, 0.85);
        if has_room && 1.0 - self.energy > tiredness_he_ignores {
            return self.rest(world, here, position);
        }
        self.travel(world, here, position, has_room)
    }

    /// Picks a place he hasn't been to for a while, and works out how to get there.
    fn choose_destination(&mut self, world: &World, here: usize, position: Pos2) {
        let mut best = 0.0;
        for &perch in &world.destinations {
            let away_for = self.clock - self.last_visit[perch];
            let appeal = away_for * random_between(0.3, 1.0);
            let top = &world.perches[perch];
            let x = random_between(top.first.x + 8.0, top.last.x - 8.0);
            let place = pos2(x, top.first.y);
            let has_room = world.headroom(place) > STANDING_ROOM;
            if perch != here && has_room && appeal > best {
                best = appeal;
                self.destination = Destination { perch, place };
            }
        }
        let goal = (self.destination.perch, self.destination.place);
        let route = parkour::find_route(world, (here, position), goal, self.condition());
        self.route = route.unwrap_or_default().into();
    }

    /// The next stretch of the journey. It always ends on his feet, never on a wall.
    fn travel(&mut self, world: &World, here: usize, position: Pos2, has_room: bool) -> Vec<Step> {
        let mut plan = vec![];
        let mut perch = here;
        let mut place = position;
        // One speed for the whole stretch, so that he moves with purpose.
        let speed = self.pace();

        if has_room && fastrand::f32() < 0.05 + 0.4 * self.style * self.restlessness {
            plan.extend(self.moment_of_fun(here, position));
        }
        let mut links_left = fastrand::usize(2..=4);
        while links_left > 0 || !world.perches[perch].is_top() {
            links_left = links_left.saturating_sub(1);
            let Some(link) = self.route.pop_front() else {
                // The last stretch: he is on the right box already.
                self.run_along(&mut plan, place.x, self.destination.place.x, speed);
                break;
            };
            if world.perches[perch].is_top() {
                self.run_along(&mut plan, place.x, link.leave.x, speed);
            } else {
                plan.push(Step::ClimbTo(link.leave.y));
            }
            self.take_link(&mut plan, world, link);
            perch = link.to;
            place = link.arrive;
        }
        plan
    }

    /// Runs along a box. On a long stretch he may throw in a roll for fun.
    fn run_along(&mut self, plan: &mut Vec<Step>, from: f32, to: f32, speed: f32) {
        if (to - from).abs() > 260.0 && self.feels_like_showing_off(1.0) {
            let middle = from + (to - from) * random_between(0.3, 0.5);
            plan.push(Step::MoveTo { x: middle, speed });
            plan.push(Step::Roll);
        }
        plan.push(Step::MoveTo { x: to, speed });
    }

    fn feels_like_showing_off(&mut self, margin: f32) -> bool {
        let chance = parkour::chance_of_flair(self.condition(), margin);
        self.just_showed_off = !self.just_showed_off && fastrand::f32() < chance;
        self.just_showed_off
    }

    /// Turns a link into steps for the body.
    fn take_link(&mut self, plan: &mut Vec<Step>, world: &World, link: Link) {
        let goal = &world.perches[link.to];
        // Look one move ahead: where will he be heading after this one?
        let onward_x = self
            .route
            .front()
            .map_or(self.destination.place.x, |next| next.leave.x);
        let mut leap = Leap::plain(link.to, link.arrive);
        if goal.is_top() {
            leap.landing = parkour::choose_landing(&link, goal, onward_x, self.energy);
        }

        match link.way {
            Way::Jump => {
                let drop = link.arrive.y - link.leave.y;
                let speed = launch(link.leave, link.arrive).0.x;
                let margin = parkour::margin(speed, false, self.energy);
                // Before a deep drop, or a jump near his limit, he may look first.
                if (drop > 90.0 || margin < 0.15) && fastrand::f32() < 0.3 {
                    plan.push(Step::Act(Gesture::PeekDown, random_between(0.6, 1.3)));
                }
                if goal.is_top() {
                    leap.standing = leap.landing == Landing::Stick
                        && parkour::jumps_from_standstill(&link, goal, self.energy);
                    let time_to_flip = drop > 25.0 && !leap.standing;
                    leap.flip = time_to_flip && self.feels_like_showing_off(margin);
                }
                plan.push(Step::Jump(leap));
            }
            Way::LetGo => plan.push(Step::LetGo(leap)),
            Way::PullUp => {
                plan.push(Step::PullUp { to: link.to });
                if self.energy < 0.4 && fastrand::bool() {
                    plan.push(Step::Act(Gesture::CatchBreath, random_between(1.2, 2.0)));
                }
            }
            Way::LowerDown => {
                if let Surface::Wall(facing) = goal.surface {
                    plan.push(Step::Face(facing));
                }
                plan.push(Step::LowerDown {
                    to: link.to,
                    hang: link.arrive,
                });
            }
            Way::Swing(swing) => {
                plan.push(Step::Face(swing.direction()));
                plan.push(Step::Shoot { hook: swing.hook });
                plan.push(Step::Swing(swing, leap));
            }
            Way::Haul { hook } => {
                if let Surface::Wall(facing) = goal.surface {
                    plan.push(Step::Face(facing));
                }
                plan.push(Step::Shoot { hook });
                plan.push(Step::Haul {
                    to: link.to,
                    hang: link.arrive,
                });
            }
            Way::Rappel { hook } => {
                plan.push(Step::Shoot { hook });
                plan.push(Step::Rappel(leap));
            }
        }
    }

    fn moment_of_fun(&self, here: usize, position: Pos2) -> Vec<Step> {
        let hop = |flip| {
            Step::Jump(Leap {
                flip,
                ..Leap::plain(here, position)
            })
        };
        match fastrand::u32(0..6) {
            0 if self.energy > 0.5 && self.style > 0.0 => vec![hop(true)],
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
            // Sit with his legs over the nearest side. The floor (perch 0) has none.
            let top = &world.perches[here];
            let to_the_right = position.x > (top.first.x + top.last.x) / 2.0;
            let (x, direction) = if to_the_right {
                (top.last.x, 1.0)
            } else {
                (top.first.x, -1.0)
            };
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
