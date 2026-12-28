//! Run's mind: how he feels, where he is going, and what he does along the way.
//!
//! The mind never moves the body. It only writes a short plan, a list of steps,
//! and the body in `run.rs` carries it out.

use crate::parkour::{self, Condition, Landing};
use crate::rope::Swing;
use crate::world::{Link, Perch, STANDING_ROOM, Surface, Way, World, launch, random_between};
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
    /// Hand over hand along the top bar.
    CrossTo(f32),
    /// Get hold of the top bar, or get from there to a wall.
    Reach {
        to: usize,
        place: Pos2,
    },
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
    /// Jump, catch a rope in mid-air, swing, and let go.
    Swing(Swing, Leap),
    /// Throw the hook over an edge, and climb up to hang from it.
    ClimbRope {
        to: usize,
        hang: Pos2,
    },
    /// Hook the rope to the edge he hangs from.
    HoldRope,
    /// A trick that travels over the ground: a roll, a cartwheel or a handspring.
    Trick(Trick),
    /// Touch the flag in passing. The next one is already waiting.
    TakeFlag,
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
    pub trick: Option<Trick>,
}

impl Leap {
    /// A plain leap. The special ones change something about it.
    pub fn plain(to: usize, land: Pos2) -> Self {
        Self {
            to,
            land,
            landing: Landing::Soft,
            standing: false,
            trick: None,
        }
    }
}

/// Moves that nobody needs, which is why they are fun.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trick {
    Roll,
    Cartwheel,
    Handspring,
    FrontFlip,
    BackFlip,
    /// A full turn around his own axis, like a dancer.
    Twist,
}

const TRICKS_ON_THE_GROUND: [Trick; 5] = [
    Trick::Roll,
    Trick::Cartwheel,
    Trick::Handspring,
    Trick::FrontFlip,
    Trick::Twist,
];
const TRICKS_IN_THE_AIR: [Trick; 2] = [Trick::FrontFlip, Trick::Twist];

/// How far he travels while he does a trick on the ground.
pub fn length_of(trick: Trick) -> f32 {
    match trick {
        Trick::Roll => 92.0,
        Trick::Cartwheel => 125.0,
        Trick::Handspring => 135.0,
        Trick::FrontFlip | Trick::BackFlip | Trick::Twist => 150.0,
    }
}

/// Things Run does in one place. In a plan, each comes with its length in seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    LookAround,
    PeekDown,
    Stretch,
    CheckWatch,
    Cheer,
    CatchBreath,
    Sit,
    SitOnEdge,
    Nap,
    /// Something was so funny that he has to hold his knees.
    Laugh,
    /// He knows that you are there.
    Wave,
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
    pub style: f32,
    /// He never does the same trick twice in a row.
    last_trick: Trick,
    /// When and where he last used the rope.
    last_rope: f32,
    last_hook: Pos2,
    /// Rises with every trick and fades in seconds.
    flow: f32,
    /// When he last did a trick or a swing.
    last_fun: f32,
    pull_ups: u32,
    last_wave: f32,
    /// True after a pause for fun, so that he moves again before the next one.
    has_paused: bool,
    /// Where his thoughts are. The flag stays behind until he has touched it.
    pub destination: Destination,
    pub flag: Pos2,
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
            last_trick: Trick::Roll,
            last_rope: -60.0,
            last_hook: Pos2::ZERO,
            flow: 0.0,
            last_fun: 0.0,
            pull_ups: 0,
            last_wave: -60.0,
            has_paused: false,
            destination: Destination {
                perch: here,
                place: position,
            },
            flag: position,
            route: VecDeque::new(),
            clock: 0.0,
            last_visit: vec![-60.0; world.perches.len()],
        };
        mind.choose_destination(world, here, position);
        mind.flag = mind.destination.place;
        mind
    }

    /// The world has changed, so his plans are worth nothing.
    /// But he still knows where he has been.
    pub fn look_again(&mut self, before: &World, world: &World, here: usize, position: Pos2) {
        let visits = world.perches.iter().map(|perch| {
            let is_same = |old: &Perch| {
                old.surface == perch.surface && old.first.distance(perch.first) < 40.0
            };
            let old = before.perches.iter().position(is_same);
            old.map_or(self.clock - 60.0, |old| self.last_visit[old])
        });
        self.last_visit = visits.collect();
        self.route.clear();
        self.destination = Destination {
            perch: here,
            place: position,
        };
        self.choose_destination(world, here, position);
        self.flag = self.destination.place;
    }

    /// Feelings drift all the time. `effort` is 0.0 when still and 1.0 in a sprint.
    pub fn feel(&mut self, dt: f32, effort: f32, resting: bool) {
        self.clock += dt;
        let recovery = if resting { 0.09 } else { 0.004 };
        let drift = |value: f32, per_second: f32| (value + per_second * dt).clamp(0.0, 1.0);

        self.energy = drift(self.energy, recovery - 0.016 * effort);
        self.restlessness = drift(self.restlessness, 0.03 - 0.12 * effort);
        self.flow = drift(self.flow, -0.07);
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
            rope_is_special: ((self.clock - self.last_rope) / 120.0).min(1.0),
            last_hook: self.last_hook,
            flow: self.flow,
            itch: ((self.clock - self.last_fun - 3.0) / 6.0).clamp(0.0, 1.0),
            pull_ups: self.pull_ups,
        }
    }

    /// Called whenever the plan runs out. Returns the next plan.
    pub fn decide(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let has_room = world.headroom(position) > STANDING_ROOM;
        let goal = self.destination;
        let is_there = here == goal.perch && (goal.place.x - position.x).abs() < 8.0;
        if !world.perches[here].is_top() {
            // Hanging around is no place to rest or to celebrate.
            if is_there {
                self.choose_destination(world, here, position);
                self.flag = self.destination.place;
            }
            return self.travel(world, here, position, false);
        }
        if is_there {
            self.choose_destination(world, here, position);
            self.flag = self.destination.place;
            return self.celebrate(here, position);
        }
        // The more tired he is, the harder it gets to ignore.
        let tiredness_he_ignores = random_between(0.65, 0.9);
        if has_room && 1.0 - self.energy > tiredness_he_ignores {
            return self.rest(world, here, position);
        }
        // Now and then he remembers that somebody is watching.
        if has_room && self.clock - self.last_wave > 150.0 && fastrand::f32() < 0.3 {
            self.last_wave = self.clock;
            return vec![Step::Act(Gesture::Wave, 2.3)];
        }
        // Where there is little to climb, he passes the time in his own way.
        let sparse = world.destinations.len() < 4;
        if sparse && has_room && !self.has_paused && fastrand::f32() < 0.6 {
            self.has_paused = true;
            return vec![self.pass_the_time()];
        }
        self.has_paused = false;
        self.travel(world, here, position, has_room)
    }

    /// Thinks of a few places he hasn't been to for a while, and picks the one with the
    /// most fun way to get there.
    fn choose_destination(&mut self, world: &World, here: usize, position: Pos2) {
        let mut ideas = vec![];
        let mut high_ideas = 0;
        for &perch in &world.destinations {
            let away_for = self.clock - self.last_visit[perch];
            let top = &world.perches[perch];
            let x = random_between(top.first.x + 8.0, top.last.x - 8.0);
            let place = pos2(x, top.first.y);
            let is_away = perch != here || (x - position.x).abs() > 500.0;
            if is_away && (top.is_under() || world.headroom(place) > STANDING_ROOM) {
                let mut appeal = away_for * random_between(0.3, 1.0);
                if world.is_low(perch) {
                    // Down there he only passes through. The fun is higher up.
                    appeal *= 0.15;
                } else if top.is_under() {
                    // Monkey bars are a treat, but all of them look the same.
                    appeal *= 0.35;
                } else {
                    high_ideas += 1;
                }
                ideas.push((appeal, Destination { perch, place }));
            }
        }
        ideas.sort_by(|a, b| b.0.total_cmp(&a.0));

        // Only the first few count. If he looked at them all, he would stay in one corner.
        let few = (ideas.len() / 3).clamp(3, 10).min(high_ideas.max(1));
        // Places that need a climb up the rope have to wait until that is special again.
        let climbs_rope = self.clock - self.last_rope > 60.0;
        let mut looked_at = 0;
        let mut least_boredom = f32::INFINITY;
        for (_, idea) in ideas {
            let goal = (idea.perch, idea.place);
            let route = parkour::find_route(world, (here, position), goal, self.condition());
            let Some(route) = route else {
                continue;
            };
            let needs_rope = route
                .links
                .iter()
                .any(|l| matches!(l.way, Way::ClimbRope | Way::SlideDownRope));
            if needs_rope && !climbs_rope {
                continue;
            }
            // The longer he has been away from a place, the more he is willing to do.
            let away_for = self.clock - self.last_visit[idea.perch];
            let mut boredom = route.boredom - away_for / 60.0;
            if needs_rope {
                // There is no other way, and he has waited for this.
                boredom -= parkour::ROPE_CLIMB / (route.links.len() as f32 + 1.0);
            }
            if boredom < least_boredom {
                least_boredom = boredom;
                self.destination = idea;
                self.route = route.links.into();
            }
            looked_at += 1;
            if looked_at == few {
                break;
            }
        }
    }

    /// The next stretch of the journey. It always ends on his feet, never on a wall.
    fn travel(&mut self, world: &World, here: usize, position: Pos2, has_room: bool) -> Vec<Step> {
        let mut plan = vec![];
        let mut perch = here;
        let mut place = position;
        // One speed for the whole stretch, so that he moves with purpose.
        let speed = self.pace();

        // When he is fresh he keeps moving. When he is tired he finds excuses to stop.
        if has_room && fastrand::f32() < 0.35 * (1.0 - self.energy) {
            plan.push(self.excuse_to_stop());
        }
        let mut took_flag = false;
        let mut links_left = fastrand::usize(2..=4);
        while links_left > 0 || (!world.perches[perch].is_top() && plan.len() < 60) {
            links_left = links_left.saturating_sub(1);
            let Some(link) = self.route.pop_front() else {
                // The last stretch: he is on the right box already.
                let flag = self.destination.place;
                let hangs = world.perches[perch].is_under();
                if hangs {
                    plan.push(Step::CrossTo(flag.x));
                } else {
                    self.run_along(&mut plan, (perch, place), flag.x, speed);
                }
                let stops_there = self.energy < 0.35 || fastrand::f32() < 0.25;
                if !hangs && (stops_there || took_flag) {
                    break;
                }
                // He is in the flow, so he only touches it and runs on to the next.
                took_flag = true;
                plan.push(Step::TakeFlag);
                self.choose_destination(world, perch, flag);
                place = flag;
                continue;
            };
            if world.perches[perch].is_top() {
                self.run_along(&mut plan, (perch, place), link.leave.x, speed);
            } else if world.perches[perch].is_under() {
                plan.push(Step::CrossTo(link.leave.x));
            } else {
                plan.push(Step::ClimbTo(link.leave.y));
            }
            self.take_link(&mut plan, world, link);
            perch = link.to;
            place = link.arrive;
        }
        plan
    }

    /// Runs along a box, and strings tricks together where there is room for them.
    fn run_along(
        &mut self,
        plan: &mut Vec<Step>,
        (perch, from): (usize, Pos2),
        to: f32,
        speed: f32,
    ) {
        let direction = (to - from.x).signum();
        let mut x = from.x + direction * random_between(20.0, 70.0);
        while let Some(trick) = self.pick_trick(&TRICKS_ON_THE_GROUND, 1.0) {
            let end = x + direction * length_of(trick);
            // Leave room for a few steps before whatever comes next.
            if (to - end) * direction < 20.0 {
                break;
            }
            plan.push(Step::MoveTo { x, speed });
            plan.push(match trick {
                Trick::FrontFlip | Trick::BackFlip | Trick::Twist => Step::Jump(Leap {
                    trick: Some(trick),
                    ..Leap::plain(perch, pos2(end, from.y))
                }),
                _ => Step::Trick(trick),
            });
            // Often the next trick follows at once, and that makes a combo.
            let steps_between = if fastrand::bool() { 10.0 } else { 120.0 };
            x = end + direction * steps_between;
        }
        plan.push(Step::MoveTo { x: to, speed });
    }

    fn pick_trick(&mut self, tricks: &[Trick], margin: f32) -> Option<Trick> {
        if fastrand::f32() > parkour::chance_of_trick(self.condition(), margin) {
            return None;
        }
        let new = |trick: &Trick| *trick != self.last_trick;
        let choices: Vec<Trick> = tricks.iter().copied().filter(new).collect();
        self.last_trick = fastrand::choice(choices)?;
        self.last_fun = self.clock;
        self.flow = (self.flow + 0.35).min(1.0);
        self.pull_ups = 0;
        Some(self.last_trick)
    }

    pub fn take_flag(&mut self) {
        self.flag = self.destination.place;
    }

    /// Turns a link into steps for the body.
    fn take_link(&mut self, plan: &mut Vec<Step>, world: &World, link: Link) {
        let goal = &world.perches[link.to];
        self.pull_ups = parkour::count_pull_ups(self.pull_ups, &link, goal);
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
                let (velocity, flight_time) = launch(link.leave, link.arrive);
                let margin = parkour::margin(velocity.x, false, self.energy);
                // Before a deep drop, or a jump near his limit, he may look first.
                let hesitates = 0.5 * (1.0 - self.energy);
                if (drop > 90.0 || margin < 0.1) && fastrand::f32() < hesitates {
                    plan.push(Step::Act(Gesture::PeekDown, random_between(0.5, 1.0)));
                }
                if goal.is_top() {
                    leap.standing = parkour::jumps_from_standstill(&link, goal, self.energy);
                    // A trick needs time in the air.
                    if flight_time > parkour::TIME_FOR_A_TRICK && !leap.standing {
                        leap.trick = self.pick_trick(&TRICKS_IN_THE_AIR, margin);
                    }
                }
                plan.push(Step::Jump(leap));
            }
            Way::Reach => plan.push(Step::Reach {
                to: link.to,
                place: link.arrive,
            }),
            Way::LetGo => plan.push(Step::LetGo(leap)),
            Way::PullUp => {
                plan.push(Step::PullUp { to: link.to });
                if self.energy < 0.3 && fastrand::bool() {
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
            Way::ClimbRope => {
                self.last_rope = self.clock;
                if let Surface::Wall(facing) = goal.surface {
                    plan.push(Step::Face(facing));
                }
                plan.push(Step::ClimbRope {
                    to: link.to,
                    hang: link.arrive,
                });
            }
            Way::SlideDownRope => {
                self.last_rope = self.clock;
                plan.push(Step::HoldRope);
                plan.push(Step::ClimbTo(link.arrive.y - 25.0));
                plan.push(Step::LetGo(leap));
            }
            Way::Swing(swing) => {
                self.last_rope = self.clock;
                self.last_hook = swing.hook;
                self.last_fun = self.clock;
                leap.trick = self.pick_trick(&TRICKS_IN_THE_AIR, 1.0);
                plan.push(Step::Swing(swing, leap));
            }
        }
    }

    fn pass_the_time(&self) -> Step {
        match fastrand::u32(0..6) {
            0 => Step::Act(Gesture::Wave, 2.3),
            1 => Step::Act(Gesture::Laugh, random_between(3.0, 4.6)),
            2 => Step::Act(Gesture::Sit, random_between(3.0, 6.0)),
            _ => self.excuse_to_stop(),
        }
    }

    fn excuse_to_stop(&self) -> Step {
        match fastrand::u32(0..4) {
            0 => Step::Act(Gesture::CheckWatch, random_between(2.0, 2.6)),
            1 => Step::Act(Gesture::Stretch, random_between(3.4, 4.4)),
            _ => Step::Act(Gesture::LookAround, random_between(1.0, 2.0)),
        }
    }

    /// He made it! Mostly that is a reason to go faster, sometimes one to show off.
    fn celebrate(&mut self, here: usize, position: Pos2) -> Vec<Step> {
        let cheer = Step::Act(Gesture::Cheer, random_between(1.4, 2.6));
        if self.energy < 0.4 {
            let look = Step::Act(Gesture::LookAround, random_between(0.8, 1.8));
            return if fastrand::bool() {
                vec![cheer]
            } else {
                vec![look]
            };
        }
        match self.pick_trick(&[Trick::BackFlip, Trick::Twist], 1.0) {
            Some(trick) if fastrand::bool() => vec![Step::Jump(Leap {
                trick: Some(trick),
                ..Leap::plain(here, position)
            })],
            _ if fastrand::f32() < 0.25 => vec![cheer],
            // Sometimes he can't believe that it worked.
            _ if fastrand::f32() < 0.12 => {
                vec![Step::Act(Gesture::Laugh, random_between(3.0, 4.6))]
            }
            _ => vec![],
        }
    }

    fn rest(&self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let mut plan = vec![];
        if self.breathless > 0.4 {
            plan.push(Step::Act(Gesture::CatchBreath, random_between(2.0, 4.0)));
        }
        let long = random_between(4.5, 7.5);
        if self.energy < 0.3 && fastrand::bool() {
            plan.push(Step::Act(Gesture::Sit, random_between(2.0, 4.0)));
            plan.push(Step::Act(Gesture::Nap, long * 1.2));
            plan.push(Step::Act(Gesture::Stretch, 4.4));
        } else if !world.is_floor(here) && fastrand::f32() < 0.6 {
            // Sit with his legs over the nearest side. The floor has none.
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

    /// Fresh legs sprint, tired legs trot.
    fn pace(&self) -> f32 {
        let keen = self.energy + random_between(-0.12, 0.12);
        if keen > 0.4 {
            SPRINT * random_between(0.85, 1.0)
        } else if keen > 0.15 {
            JOG * random_between(0.85, 1.15)
        } else {
            JOG * random_between(0.6, 0.75)
        }
    }
}
