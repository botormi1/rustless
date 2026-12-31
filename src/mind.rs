//! Run's mind: how he feels, what he remembers, and what he does next.
//!
//! The mind never moves the body. It only writes a short plan, a list of steps,
//! and the body in `run.rs` carries it out. The feelings are in `feelings.rs`, his
//! troubles in `story.rs`, and the way to somewhere in `route.rs`.

use crate::feelings::{Feelings, Kind, Reason};
use crate::parkour::{self, Condition};
use crate::route::{Destination, JOG, SPRINT, Step, Trick, WALK};
use crate::story::Trouble;
use crate::world::{Link, Perch, STANDING_ROOM, World, random_between};
use eframe::egui::Pos2;
use std::collections::VecDeque;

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
    /// He stands still and looks straight at you.
    LookAtYou,
    /// Nothing happened. He is lying here because he likes it.
    ActCasual,
    /// Flat on his belly, chin on his hands, as if this were a picnic.
    LieThere,
    GetUp,
    /// Right at the edge, rowing with his arms.
    Teeter,
    /// Shaking out his arms before he tries again.
    GetReady,
    /// Down on his knees and holding on.
    Brace,
}

impl Gesture {
    pub fn is_restful(self) -> bool {
        matches!(
            self,
            Self::CatchBreath | Self::Sit | Self::SitOnEdge | Self::Nap
        )
    }
}

/// The rope is only funny when it is rare.
const TIME_BETWEEN_ROPES: f32 = 75.0;
/// The price of the rope when he isn't in trouble: only where nothing else leads.
pub const LAST_RESORT: f32 = 40.0;

pub struct Mind {
    // Both go from 0.0 to 1.0.
    pub energy: f32,
    /// Rises quickly with effort and fades in seconds. It drives his breathing.
    pub breathless: f32,
    pub feelings: Feelings,

    /// From 0.0 (pure parkour: efficient) to 1.0 (free running: playful).
    pub style: f32,
    /// He never does the same trick twice in a row, unless he fell the first time.
    pub last_trick: Trick,
    /// The trick that threw him, and which way he was going.
    pub trick_to_repeat: Option<(Trick, f32)>,
    /// The place that he can't get up at.
    pub trouble: Option<Trouble>,
    pub last_mistake: f32,
    pub pull_ups: u32,
    pub pull_ups_since_show: u32,
    pub last_long_climb: f32,
    pub last_rope: f32,
    /// Has he looked at his watch since the last flag?
    knows_the_time: bool,

    /// Where his thoughts are. The flag stays behind until he has touched it.
    pub destination: Destination,
    pub flag: Pos2,
    pub flag_perch: usize,
    /// The links he still has to take to get there.
    pub route: VecDeque<Link>,
    pub clock: f32,
    /// When he last was on each perch.
    pub last_visit: Vec<f32>,
    /// Does he write down what happens to him?
    pub keeps_diary: bool,
}

impl Mind {
    pub fn new(world: &World, here: usize, position: Pos2, style: f32) -> Self {
        let mut mind = Self {
            energy: 0.9,
            breathless: 0.0,
            feelings: Feelings::new(style),
            style,
            last_trick: Trick::Roll,
            trick_to_repeat: None,
            trouble: None,
            last_mistake: 0.0,
            pull_ups: 0,
            pull_ups_since_show: 2,
            last_long_climb: -100.0,
            last_rope: -60.0,
            knows_the_time: false,
            destination: Destination {
                perch: here,
                place: position,
            },
            flag: position,
            flag_perch: here,
            route: VecDeque::new(),
            clock: 0.0,
            last_visit: vec![-60.0; world.perches.len()],
            keeps_diary: false,
        };
        mind.choose_destination(world, here, position);
        mind.take_flag();
        mind
    }

    /// The world has changed. He still knows where he has been, and if the flag still has
    /// something to stand on, he still wants to go there.
    pub fn look_again(&mut self, before: &World, world: &World, here: usize, position: Pos2) {
        let visits = world.perches.iter().map(|perch| {
            let old = before.perches.iter().position(|old| old.is_same_as(perch));
            old.map_or(self.clock - 60.0, |old| self.last_visit[old])
        });
        self.last_visit = visits.collect();
        self.route.clear();

        let old = &before.perches[self.flag_perch];
        let has_room = |perch: &Perch| {
            let x = self.flag.x;
            x > perch.first.x + 4.0 && x < perch.last.x - 4.0
        };
        let new = |perch: &Perch| old.is_same_as(perch) && has_room(perch);
        if let Some(perch) = world.perches.iter().position(new) {
            self.flag_perch = perch;
            self.flag.y = world.perches[perch].first.y;
            self.forget_plan();
            if self.find_way(world, here, position) {
                return;
            }
        }
        self.tell("The place he wanted to go to is gone. He thinks of another one.");
        self.destination = Destination {
            perch: here,
            place: position,
        };
        self.choose_destination(world, here, position);
        self.take_flag();
    }

    /// Keeps the way he had in mind, if all of it is still there in the new world.
    pub fn keep_route(
        &mut self,
        world: &World,
        new_number: &dyn Fn(usize) -> Option<usize>,
    ) -> bool {
        let mut route = self.route.clone();
        for link in &mut route {
            match new_number(link.to) {
                Some(new) if world.has_link_to(new, link.arrive) => link.to = new,
                _ => return false,
            }
        }
        let goal = new_number(self.destination.perch);
        let flag = new_number(self.flag_perch);
        let (Some(goal), Some(flag)) = (goal, flag) else {
            return false;
        };
        self.route = route;
        self.destination.perch = goal;
        self.flag_perch = flag;
        let mut last_visit = vec![self.clock - 60.0; world.perches.len()];
        for (old, visit) in self.last_visit.iter().enumerate() {
            if let Some(new) = new_number(old) {
                last_visit[new] = *visit;
            }
        }
        self.last_visit = last_visit;
        true
    }

    /// The plan is off, but the flag that he hasn't touched yet is still his goal.
    pub fn forget_plan(&mut self) {
        self.route.clear();
        self.destination = Destination {
            perch: self.flag_perch,
            place: self.flag,
        };
    }

    /// Looks for a way to where he wants to go. Returns false if there is none.
    fn find_way(&mut self, world: &World, here: usize, position: Pos2) -> bool {
        let goal = (self.destination.perch, self.destination.place);
        let route = parkour::find_route(world, (here, position), goal, self.condition());
        self.route = route.map(|route| route.links).unwrap_or_default().into();
        here == goal.0 || !self.route.is_empty()
    }

    /// Time passes. `effort` is 0.0 when still and 1.0 in a sprint.
    pub fn feel(&mut self, dt: f32, effort: f32, resting: bool) {
        self.clock += dt;
        let recovery = if resting { 0.09 } else { 0.004 };
        let drift = |value: f32, per_second: f32| (value + per_second * dt).clamp(0.0, 1.0);
        self.energy = drift(self.energy, recovery - 0.016 * effort);
        self.breathless = drift(self.breathless, 0.18 * effort - 0.07);
        self.feelings.fade(dt);
    }

    pub fn spend(&mut self, energy: f32) {
        self.energy = (self.energy - energy).max(0.0);
        self.breathless = (self.breathless + energy * 3.0).min(1.0);
    }

    pub fn arrived_at(&mut self, perch: usize) {
        self.last_visit[perch] = self.clock;
    }

    pub fn take_flag(&mut self) {
        self.flag = self.destination.place;
        self.flag_perch = self.destination.perch;
        self.feelings.late *= 0.5;
        self.feelings.change_ego(0.04);
        self.knows_the_time = false;
    }

    pub fn condition(&self) -> Condition {
        Condition {
            energy: self.energy,
            style: self.style,
            playful: self.feelings.playful(),
            rope: match self.trouble {
                Some(trouble) if trouble.tries > 1 => 3.0,
                _ if self.clock - self.last_rope > TIME_BETWEEN_ROPES => LAST_RESORT,
                _ => f32::INFINITY,
            },
            pull_ups: self.pull_ups,
        }
    }

    /// If he was in trouble, the rope has got him out of it.
    pub fn used_rope(&mut self) {
        self.last_rope = self.clock;
        match self.trouble.take() {
            Some(_) => self.tell("Enough of this. He gets out his rope."),
            None => self.tell("There is no other way, so he gets out his rope."),
        }
    }

    /// Called whenever the plan runs out. Returns the next plan.
    pub fn decide(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let has_room = world.headroom(position) > STANDING_ROOM;
        let goal = self.destination;
        let is_there = here == goal.perch && (goal.place.x - position.x).abs() < 8.0;
        let stands = world.perches[here].is_top();
        if is_there {
            self.choose_destination(world, here, position);
            self.take_flag();
            if stands && has_room {
                self.tell("Got the flag. Where is it now?");
                let look = Step::Act(Gesture::LookAround, 1.1, Reason::WhereIsIt);
                if self.feelings.leading() != Some(Kind::Pride) {
                    return vec![look];
                }
                self.tell("And because he is proud of himself: a backflip.");
                return vec![Step::trick(Trick::BackFlip, here, position), look];
            }
        }
        if stands && has_room && self.energy < 0.25 {
            self.tell("He needs a rest.");
            return self.rest(world, here, position);
        }
        if stands && has_room && self.feelings.late > 0.8 && !self.knows_the_time {
            self.knows_the_time = true;
            self.feelings.add(Kind::Worried, 0.6);
            self.tell("Is it that late already? He has to hurry.");
            return vec![Step::Act(Gesture::CheckWatch, 1.8, Reason::Late)];
        }
        if self.route.is_empty()
            && here != self.destination.perch
            && !self.find_way(world, here, position)
        {
            self.choose_destination(world, here, position);
            self.take_flag();
        }
        self.travel(world, here, position)
    }

    fn rest(&self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let act = |gesture, seconds| Step::Act(gesture, seconds, Reason::Tired);
        let mut plan = vec![];
        if self.breathless > 0.4 {
            plan.push(act(Gesture::CatchBreath, random_between(2.0, 4.0)));
        }
        let long = random_between(4.5, 7.5);
        if self.energy < 0.12 {
            plan.push(act(Gesture::Sit, random_between(2.0, 4.0)));
            plan.push(act(Gesture::Nap, long * 1.2));
            plan.push(act(Gesture::Stretch, 4.4));
        } else if !world.is_floor(here) {
            // Sit with his legs over the nearest side. The floor has none.
            let top = &world.perches[here];
            let to_the_right = position.x > (top.first.x + top.last.x) / 2.0;
            let (x, direction) = if to_the_right {
                (top.last.x, 1.0)
            } else {
                (top.first.x, -1.0)
            };
            if (x - position.x).abs() < 500.0 {
                plan.push(Step::MoveTo { x, speed: WALK });
                plan.push(Step::Face(direction));
                plan.push(act(Gesture::SitOnEdge, long));
            } else {
                plan.push(act(Gesture::Sit, long));
            }
        } else {
            plan.push(act(Gesture::Sit, long));
        }
        plan
    }

    /// How fast he goes shows how he feels.
    pub fn pace(&self) -> f32 {
        match self.feelings.leading() {
            Some(Kind::Worried) => SPRINT,
            Some(Kind::Pride) => SPRINT * random_between(0.85, 1.0),
            Some(Kind::Embarrassed) => 1.4 * WALK,
            Some(Kind::Cross) => 0.8 * JOG,
            Some(Kind::Startled | Kind::LetDown) => WALK,
            None if self.energy > 0.4 => SPRINT * random_between(0.75, 0.95),
            None if self.energy > 0.15 => JOG * random_between(0.85, 1.15),
            None => JOG * random_between(0.6, 0.75),
        }
    }
}
