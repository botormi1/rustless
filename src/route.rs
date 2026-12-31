//! The way to somewhere: he picks a place, and turns the way there into steps.

use crate::feelings::{Kind, Reason, VAIN};
use crate::mind::{Gesture, LAST_RESORT, Mind};
use crate::parkour::{self, Landing};
use crate::rope::Swing;
use crate::story::Why;
use crate::world::{Link, STANDING_ROOM, Surface, Way, World, launch, random_between};
use eframe::egui::{Pos2, pos2};

pub const WALK: f32 = 65.0;
pub const JOG: f32 = 170.0;
pub const SPRINT: f32 = 290.0;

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
        care: Care,
    },
    /// Stay where he hangs for some seconds.
    Hang(Hold, f32, Reason),
    /// A hand slips off the edge. With a `why` he falls, and without one the other hand
    /// holds.
    SlipOff {
        why: Option<Why>,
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
    /// A gesture, for some seconds. It never comes without a reason.
    Act(Gesture, f32, Reason),
}

/// How much care he takes with a pull-up.
#[derive(Clone, Copy, PartialEq)]
pub enum Care {
    /// He hasn't thought about it yet.
    None,
    /// He has made up his mind.
    Sure,
    /// Both hands, very slowly.
    Slow,
}

/// What he does while he hangs from an edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hold {
    /// Look, one hand!
    OneHand,
    LookDown,
    /// The other hand has just come off.
    Caught,
}

impl Step {
    /// The step for a trick on the ground that ends at `end`.
    pub fn trick(trick: Trick, perch: usize, end: Pos2) -> Self {
        match trick {
            Trick::FrontFlip | Trick::BackFlip | Trick::Twist => Step::Jump(Leap {
                trick: Some(trick),
                ..Leap::plain(perch, end)
            }),
            _ => Step::Trick(trick),
        }
    }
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

/// A way with more climbing than this is a long one.
const LONG_CLIMB: f32 = 700.0;

/// The place he is trying to reach.
#[derive(Clone, Copy)]
pub struct Destination {
    pub perch: usize,
    pub place: Pos2,
}

impl Mind {
    /// Thinks of a few places he hasn't been to for a while, and picks the one with the
    /// most fun way to get there.
    pub fn choose_destination(&mut self, world: &World, here: usize, position: Pos2) {
        // If he finds no way to anywhere, he goes to the other end of where he is.
        let ground = &world.perches[here];
        let is_left = position.x < (ground.first.x + ground.last.x) / 2.0;
        self.destination = Destination {
            perch: here,
            place: if is_left { ground.last } else { ground.first },
        };
        self.route.clear();
        let mut ideas = vec![];
        let is_high = |perch: &&usize| {
            let is_top = world.perches[**perch].is_top();
            is_top && !world.is_low(**perch) && **perch != here
        };
        let high_places = world.destinations.iter().filter(is_high).count();
        let is_bare = high_places < 3;
        for &perch in &world.destinations {
            let away_for = self.clock - self.last_visit[perch];
            let top = &world.perches[perch];
            let x = random_between(top.first.x + 8.0, top.last.x - 8.0);
            let place = pos2(x, top.first.y);
            let is_away = perch != here || (x - position.x).abs() > 300.0;
            if is_away && (top.is_under() || world.headroom(place) > STANDING_ROOM) {
                let mut appeal = away_for * random_between(0.3, 1.0);
                if world.is_low(perch) && !is_bare {
                    // Down there he only passes through. The fun is higher up.
                    appeal *= 0.15;
                } else if is_bare {
                    // With hardly any windows, every place will do.
                } else if top.is_under() {
                    // Monkey bars are a treat, but all of them look the same.
                    appeal *= 0.35;
                }
                ideas.push((appeal, Destination { perch, place }));
            }
        }
        ideas.sort_by(|a, b| b.0.total_cmp(&a.0));

        // Only the first few count. If he looked at them all, he would stay in one corner.
        let few = (ideas.len() / 3)
            .clamp(3, 10)
            .min(if is_bare { 3 } else { high_places });
        // Where only the screen itself leads up, a trip to the top is something special.
        let rarely_goes_up = is_bare && self.clock - self.last_long_climb < 300.0;
        let mut looked_at = 0;
        let mut least_boredom = f32::INFINITY;
        let mut goes_far_up = false;
        for (_, idea) in ideas {
            let goal = (idea.perch, idea.place);
            let route = parkour::find_route(world, (here, position), goal, self.condition());
            let Some(route) = route else {
                continue;
            };
            let is_up = idea.place.y < position.y - 300.0;
            let is_long = is_up && climbing_in(&route.links, world, position) > LONG_CLIMB;
            if is_long && rarely_goes_up {
                continue;
            }
            // The longer he has been away from a place, the more he is willing to do.
            let away_for = self.clock - self.last_visit[idea.perch];
            let mut boredom = route.boredom - away_for / 60.0;
            if route.links.iter().any(|link| link.way.needs_rope()) {
                // Nothing else leads there, so the rope is no reason against it.
                boredom -= LAST_RESORT / (route.links.len() as f32 + 1.0);
            }
            if is_long && is_bare {
                // But when it is time for one, he doesn't mind the climb.
                boredom -= 8.0;
            }
            if boredom < least_boredom {
                least_boredom = boredom;
                self.destination = idea;
                self.route = route.links.into();
                goes_far_up = is_long;
            }
            looked_at += 1;
            if looked_at == few {
                break;
            }
        }
        if goes_far_up {
            self.last_long_climb = self.clock;
        }
    }

    /// The next stretch of the journey. It always ends on his feet, never on a wall.
    pub fn travel(&mut self, world: &World, here: usize, position: Pos2) -> Vec<Step> {
        let mut plan = vec![];
        let mut perch = here;
        let mut place = position;
        // One speed for the whole stretch, so that he moves with purpose.
        let speed = self.pace();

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
                // While he is proud of himself nothing can stop him.
                let stops_there = self.feelings.leading() != Some(Kind::Pride);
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
            plan.push(Step::trick(trick, perch, pos2(end, from.y)));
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
        self.pull_ups = 0;
        Some(self.last_trick)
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
                // Before a deep drop he looks first, unless he is too full of himself.
                if drop > 90.0 && self.feelings.playful() < VAIN {
                    plan.push(Step::Act(Gesture::PeekDown, 0.7, Reason::DeepDrop));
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
                plan.push(Step::PullUp {
                    to: link.to,
                    care: Care::None,
                });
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
                self.used_rope();
                if let Surface::Wall(facing) = goal.surface {
                    plan.push(Step::Face(facing));
                }
                plan.push(Step::ClimbRope {
                    to: link.to,
                    hang: link.arrive,
                });
            }
            Way::SlideDownRope => {
                self.used_rope();
                plan.push(Step::HoldRope);
                plan.push(Step::ClimbTo(link.arrive.y - 25.0));
                plan.push(Step::LetGo(leap));
            }
            Way::Swing(swing) => {
                self.used_rope();
                leap.trick = self.pick_trick(&TRICKS_IN_THE_AIR, 1.0);
                plan.push(Step::Swing(swing, leap));
            }
        }
    }
}

/// How far he has to climb or swing by his hands on this way.
fn climbing_in(links: &[Link], world: &World, start: Pos2) -> f32 {
    let mut place = start;
    let mut perch_is_top = true;
    let mut total = 0.0;
    for link in links {
        if !perch_is_top {
            total += place.distance(link.leave);
        }
        place = link.arrive;
        perch_is_top = world.perches[link.to].is_top();
    }
    total
}
