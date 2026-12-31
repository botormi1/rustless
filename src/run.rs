//! Run himself: his body, and how it carries out the plans his mind makes.

use crate::feelings::Reason;
use crate::mind::{Gesture, Mind};
use crate::parkour::{self, BAR_SPEED, Landing};
use crate::pose::{
    BAR_STRIDE, CLIMB_STRIDE, CRAWL_STRIDE, Pose, Skeleton, smooth as ease, stride_length, struggle,
};
use crate::rope::{GRIP_HEIGHT, Swing};
use crate::route::{Care, Hold, JOG, Leap, Step, Trick, length_of};
use crate::scarf::Scarf;
use crate::story::{Event, Omen, Reaction, Why};
use crate::world::{
    BAR_HEIGHT, CRAWLING_ROOM, GRAVITY, HAND_HEIGHT, Perch, STANDING_ROOM, Surface, WALL_GAP,
    World, launch, random_between, time_to_fall,
};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const ACCELERATION: f32 = 1000.0;
const BRAKING: f32 = 950.0;
const CLIMB_SPEED: f32 = 115.0;
pub const TIME_TO_THROW: f32 = 0.6;
const SLIDE_DOWN_SPEED: f32 = 330.0;
const FASTEST_FALL: f32 = 470.0;
const CRAWL_SPEED: f32 = 60.0;
/// How quickly he slows down while he slides under something.
const SLIDING_FRICTION: f32 = 170.0;
/// How long he lies there after a fall before he moves again.
const TIME_ON_THE_GROUND: f32 = 1.4;
/// How long his last hand still holds before he falls.
const TIME_TO_SLIP: f32 = 0.55;
/// After this many seconds of climbing without a break, he needs one.
const LONG_CLIMB: f32 = 5.5;

/// What his body is doing right now.
#[derive(Clone, Copy)]
pub enum Action {
    Stand {
        seconds: f32,
    },
    Move {
        x: f32,
        speed: f32,
    },
    WindUp {
        leap: Leap,
        seconds: f32,
    },
    Fly {
        leap: Leap,
        seconds: f32,
    },
    /// Climbs until his feet are at this height.
    Climb {
        to_y: f32,
    },
    /// Hand over hand along the top bar.
    Cross {
        x: f32,
    },
    /// Getting hold of the top bar, or getting from there to a wall.
    Reach {
        to: usize,
        from: Pos2,
        place: Pos2,
        seconds: f32,
    },
    /// Pulling himself up, played backwards.
    LowerDown {
        to: usize,
        hang: Pos2,
        seconds: f32,
    },
    /// In the air, with the hook on its way.
    FlyToRope {
        swing: Swing,
        leap: Leap,
    },
    Swing {
        swing: Swing,
        leap: Leap,
    },
    /// On the ground, with the hook on its way to an edge above him.
    ThrowRope {
        to: usize,
        hang: Pos2,
    },
    /// `from` is where he hung when he started to pull himself up.
    PullUp {
        to: usize,
        from: Pos2,
        seconds: f32,
    },
    Land {
        landing: Landing,
        depth: f32,
        seconds: f32,
    },
    Trick {
        trick: Trick,
        seconds: f32,
    },
    /// Hanging still.
    Hang {
        hold: Hold,
        grip: Grip,
        seconds: f32,
    },
    /// Only one hand is left, and it is sliding off.
    Slip {
        why: Why,
        to: usize,
        land: Pos2,
    },
    /// Down on the ground after a fall.
    Fallen {
        landing: Landing,
    },
    Act(Gesture, f32),
}

/// What he holds while he hangs still.
#[derive(Clone, Copy, PartialEq)]
pub enum Grip {
    Edge,
    /// Somewhere in the middle of a wall.
    Wall,
    Bar,
}

/// The rope between his hand and the hook.
#[derive(Clone, Copy)]
pub struct Rope {
    pub hook: Pos2,
    /// How far the hook has flown: 0.0 is in his hand, 1.0 is all the way.
    pub flown: f32,
}

pub struct Run {
    /// The point on the ground between his feet.
    pub position: Pos2,
    pub velocity: Vec2,
    /// 1.0 when he faces right, -1.0 when he faces left.
    pub facing: f32,
    /// Follows `facing` smoothly, so that he visibly turns around.
    pub turn: f32,
    /// Where he is, or where he was last while he flies.
    pub perch: usize,
    /// True while he hangs on a wall instead of standing.
    pub on_wall: bool,
    /// How far below his feet the wall ends. Negative when his feet dangle.
    pub wall_below: f32,
    /// 0.0 when he has room to stand up, 1.0 when he has to crawl.
    pub low: f32,
    /// 1.0 when even crawling is too tall, and he has to squeeze through.
    pub flat: f32,
    /// Under a low ceiling: 0.0 when he crawls, 1.0 when he is fast enough to slide.
    pub slide: f32,
    /// How far he looks up (or down, below 0.0) at what comes next.
    pub gaze: f32,
    /// The angle of the rope while he swings.
    pub rope_angle: f32,
    pub rope: Option<Rope>,
    /// The height of the edge he is climbing over.
    pub edge_y: f32,
    /// True when the current leap ends on a wall.
    pub grabs_next: bool,
    pub action: Action,
    pub action_time: f32,
    /// How far through a pair of steps his legs are, from 0.0 to 1.0.
    pub stride: f32,
    /// Leaning into speeding up and out of slowing down.
    pub sway: f32,
    pub breath: f32,
    pub eyes_closed: bool,
    /// 1.0 while he looks at you as he runs, to see whether you see him.
    pub glance: f32,
    pub mind: Mind,
    pub scarf: Scarf,
    plan: VecDeque<Step>,
    /// How the next jump or trick will go.
    omen: Omen,
    /// Why he will fall when he comes down, if he will.
    falls_because: Option<Why>,
    /// How much of his strength the current jump takes.
    effort: f32,
    climbing_for: f32,
    next_blink: f32,
    pose: Pose,
    /// What is left of the previous pose. It fades, so poses flow into each other.
    leftover: Pose,
    /// How far his legs hung over an edge. That fades too when he gets up from there.
    legs_below: f32,
}

impl Run {
    pub fn new(world: &World, style: f32) -> Self {
        Self::start_at(world, 0, pos2(600.0, world.perches[0].first.y), style)
    }

    /// Puts him into a new world, because the windows have moved. If the ground is still
    /// there he hardly notices. If it is gone, he falls down to whatever is below.
    pub fn move_to(&mut self, before: &World, world: &World) {
        if self.is_on_his_feet() && self.keep_plan(before, world) {
            return;
        }
        let old_perch = self.perch;
        let feet = self.position;
        // The top bar is always there, so he can go on hanging from it.
        let bar = world.perches.iter().position(|perch| {
            let is_same = perch.first == before.perches[old_perch].first;
            perch.is_under() && is_same
        });
        if let (Action::Cross { .. }, Some(bar)) = (self.action, bar) {
            self.plan.clear();
            self.perch = bar;
            self.mind.look_again(before, world, bar, feet);
            self.start_next_step(world);
            return;
        }
        let below = |perch: &usize| {
            let top = &world.perches[*perch];
            let is_under_him = feet.x >= top.first.x - 6.0 && feet.x <= top.last.x + 6.0;
            // The floor stops beside the Dock, but there he only needs to step aside.
            let is_under_him = is_under_him || world.is_floor(*perch);
            top.is_top() && is_under_him && top.first.y > feet.y - 4.0
        };
        // There is always a floor.
        let perch = (0..world.perches.len()).filter(below);
        let height = |perch: usize| world.perches[perch].first.y;
        let aside = |perch: usize| {
            let top = &world.perches[perch];
            (feet.x.clamp(top.first.x, top.last.x) - feet.x).abs()
        };
        let perch = perch.min_by(|a, b| {
            let price = |perch: usize| height(perch) + aside(perch);
            price(*a).total_cmp(&price(*b))
        });
        let perch = perch.unwrap_or(0);
        let ground = &world.perches[perch];
        let land = pos2(feet.x.clamp(ground.first.x, ground.last.x), ground.first.y);

        self.plan.clear();
        self.rope = None;
        self.perch = perch;
        self.mind.look_again(before, world, perch, land);
        let depth = land.y - feet.y;
        let was_busy = self.on_wall || !self.is_on_his_feet();
        let (old, new) = (&before.perches[old_perch], &world.perches[perch]);
        let ground_moved = !was_busy && old.is_same_as(new) && old.first.distance(new.first) > 4.0;
        self.on_wall = false;
        self.grabs_next = false;
        if depth > 4.0 {
            self.velocity = vec2(0.0, 0.0);
            self.position.x = land.x;
            let seconds = (2.0 * depth / GRAVITY).sqrt();
            let leap = Leap {
                landing: Landing::Stick,
                ..Leap::plain(perch, land)
            };
            self.start(Action::Fly { leap, seconds });
        } else {
            self.position = land;
            if was_busy || old_perch != perch {
                self.velocity.y = 0.0;
                self.start(Action::Stand { seconds: 0.1 });
            }
            if ground_moved {
                self.tell_mind(Event::GroundMoved, world);
                self.start_next_step(world);
            }
        }
    }

    /// Mostly something changes far away from him, and then he just carries on. Returns
    /// false if his plan doesn't work any more.
    fn keep_plan(&mut self, before: &World, world: &World) -> bool {
        let new_number = |old: usize| {
            let old = &before.perches[old];
            world.perches.iter().position(|new| {
                new.is_same_as(old)
                    && new.first.distance(old.first) < 1.0
                    && new.last.distance(old.last) < 1.0
            })
        };
        let Some(here) = new_number(self.perch) else {
            return false;
        };
        let mut plan = self.plan.clone();
        for step in &mut plan {
            let (to, place) = match step {
                Step::Jump(leap) | Step::LetGo(leap) | Step::Swing(_, leap) => {
                    (&mut leap.to, leap.land)
                }
                Step::Reach { to, place } => (to, *place),
                Step::LowerDown { to, hang } | Step::ClimbRope { to, hang } => (to, *hang),
                Step::PullUp { to, .. } => match new_number(*to) {
                    Some(new) => {
                        *to = new;
                        continue;
                    }
                    None => return false,
                },
                _ => continue,
            };
            let Some(new) = new_number(*to) else {
                return false;
            };
            *to = new;
            // A trick on the spot needs no way. Everything else does.
            if new != here && !world.has_link_to(new, place) {
                return false;
            }
        }
        if !self.mind.keep_route(world, &new_number) {
            return false;
        }
        self.plan = plan;
        self.perch = here;
        true
    }

    /// Tells the mind what has happened, and does what it says about it.
    fn tell_mind(&mut self, event: Event, world: &World) {
        match self.mind.notice(event, world, self.perch, self.position) {
            Reaction::CarryOn => {}
            Reaction::First(steps) => self.do_first(steps),
            Reaction::Instead(steps) => {
                self.plan = steps.into();
                self.mind.forget_plan();
            }
        }
    }

    fn do_first(&mut self, steps: Vec<Step>) {
        for step in steps.into_iter().rev() {
            self.plan.push_front(step);
        }
    }

    /// False while he jumps, climbs or swings. Then it is a bad moment to move his world.
    pub fn is_on_his_feet(&self) -> bool {
        matches!(
            self.action,
            Action::Stand { .. } | Action::Move { .. } | Action::Land { .. } | Action::Act(..)
        )
    }

    fn start_at(world: &World, perch: usize, position: Pos2, style: f32) -> Self {
        Self {
            position,
            velocity: Vec2::ZERO,
            facing: 1.0,
            turn: 1.0,
            perch,
            on_wall: false,
            wall_below: 0.0,
            low: 0.0,
            flat: 0.0,
            slide: 0.0,
            gaze: 0.0,
            rope_angle: 0.0,
            rope: None,
            edge_y: 0.0,
            grabs_next: false,
            action: Action::Stand { seconds: 1.0 },
            action_time: 0.0,
            stride: 0.0,
            sway: 0.0,
            breath: 0.0,
            eyes_closed: false,
            glance: 0.0,
            mind: Mind::new(world, perch, position, style),
            scarf: Scarf::new(position - vec2(0.0, 50.0)),
            plan: VecDeque::new(),
            omen: Omen::Clean,
            falls_because: None,
            effort: 0.0,
            climbing_for: 0.0,
            next_blink: 2.0,
            pose: Pose::default(),
            leftover: Pose::default(),
            legs_below: 0.0,
        }
    }

    /// Moves his whole life forward by `dt` seconds.
    pub fn update(&mut self, dt: f32, world: &World) {
        self.action_time += dt;
        let speed_before = self.velocity.x;

        if self.carry_on(dt, world) {
            self.start_next_step(world);
        }
        let in_the_air = matches!(
            self.action,
            Action::Fly { .. }
                | Action::FlyToRope { .. }
                | Action::Swing { .. }
                | Action::Reach { .. }
        );
        if self.on_wall {
            self.wall_below = world.perches[self.perch].wall_end - self.position.y;
        } else if !in_the_air {
            self.stay_on_top(world);
        }

        self.update_rope(dt);
        self.update_low(dt, world);
        self.update_gaze(dt);
        self.update_feelings(dt, world);
        self.update_details(dt, speed_before);
        self.update_pose(dt);
        // In the air, on a wall or half over an edge, the scarf has nothing to rest on.
        let over_an_edge = matches!(
            self.action,
            Action::PullUp { .. } | Action::LowerDown { .. }
        );
        let floor = if in_the_air || self.on_wall || over_an_edge {
            f32::INFINITY
        } else {
            world.perches[self.perch].first.y
        };
        // The knot is at the back of his neck, so the scarf hangs behind him.
        let body = self.skeleton();
        let knot = body.neck - body.ahead * 4.5;
        self.scarf.update(dt, knot, floor);
    }

    pub fn skeleton(&self) -> Skeleton {
        self.pose.skeleton(self.position, self.visible_turn())
    }

    /// Which way he faces, from 1.0 (right) to -1.0 (left), also in the middle of a twist.
    pub fn visible_turn(&self) -> f32 {
        let turn = match self.action {
            Action::Fly { leap, seconds } if leap.trick == Some(Trick::Twist) => {
                self.turn * (TAU * ease(self.action_time / seconds)).cos()
            }
            _ => self.turn,
        };
        // Seen from the front he would be as thin as paper, so that moment is short.
        turn.signum() * turn.abs().sqrt()
    }

    /// Continues the current action. Returns true when it is finished.
    fn carry_on(&mut self, dt: f32, world: &World) -> bool {
        match self.action {
            Action::Move { x, speed } => self.move_towards(x, speed, dt),
            Action::WindUp { leap, seconds } => {
                self.position.x += self.velocity.x * dt;
                if self.action_time >= seconds {
                    self.take_off(world, leap);
                }
                false
            }
            Action::Fly { leap, .. } => {
                // On a very long fall his scarf slows him down. Don't ask.
                self.velocity.y = (self.velocity.y + GRAVITY * dt).min(FASTEST_FALL);
                self.position += self.velocity * dt;
                if self.velocity.y > 0.0 && self.position.y >= leap.land.y {
                    self.touch_down(world, leap);
                }
                false
            }
            Action::Climb { to_y } if self.slides_down(to_y) => {
                // Hands and feet loosely around the edge, like on a fireman's pole.
                let left = to_y - self.position.y;
                let faster = self.velocity.y + 600.0 * dt;
                self.velocity.y = faster.min(SLIDE_DOWN_SPEED).min((1200.0 * left).sqrt());
                self.position.y = (self.position.y + self.velocity.y * dt).min(to_y);
                false
            }
            Action::Climb { to_y } => {
                // Every pull is a surge, and between pulls he slows down.
                let surge = 1.0 + 0.6 * (self.stride * 2.0 * TAU).sin();
                let direction = (to_y - self.position.y).signum();
                let speed = CLIMB_SPEED * surge * (0.6 + 0.5 * self.mind.energy);
                self.velocity.y = direction * speed;
                self.position.y = approach(self.position.y, to_y, speed * dt);
                let there = (self.position.y - to_y).abs() < 0.5;
                if there {
                    self.velocity = Vec2::ZERO;
                }
                there
            }
            Action::Cross { x } => {
                // Each hand pulls him on, and in between he swings.
                let surge = 1.0 + 0.25 * (self.stride * 2.0 * TAU).sin();
                let speed = BAR_SPEED * surge * (0.7 + 0.4 * self.mind.energy);
                self.velocity.x = self.facing * speed;
                self.position.x = approach(self.position.x, x, speed * dt);
                (self.position.x - x).abs() < 0.5
            }
            Action::Reach {
                to,
                from,
                place,
                seconds,
            } => {
                let crouch = self.time_to_crouch();
                let progress = ((self.action_time - crouch) / (seconds - crouch)).clamp(0.0, 1.0);
                // Like any jump, it is fast at first and slow at the top.
                let rise = 1.0 - (1.0 - progress).powi(2);
                self.position = from + (place - from) * vec2(ease(progress), rise);
                if progress >= 1.0 {
                    self.grab(world, to, place);
                }
                progress >= 1.0
            }
            Action::PullUp { to, from, seconds } => {
                let progress = struggle(self.action_time / seconds, self.mind.energy);
                self.pull_up(world, to, from, progress)
            }
            Action::FlyToRope { swing, leap } => {
                self.velocity.y += GRAVITY * dt;
                self.position += self.velocity * dt;
                let progress = self.action_time / swing.catch_time;
                self.rope = Some(Rope {
                    hook: swing.hook,
                    flown: ((progress - 0.35) / 0.6).clamp(0.0, 1.0),
                });
                if progress >= 1.0 {
                    self.rope_angle = swing.start_angle;
                    self.start(Action::Swing { swing, leap });
                }
                false
            }
            Action::ThrowRope { to, hang } => {
                self.velocity.x = approach(self.velocity.x, 0.0, BRAKING * dt);
                let progress = self.action_time / TIME_TO_THROW;
                self.rope = Some(Rope {
                    hook: self.hook_above(&world.perches[to], hang),
                    flown: ((progress - 0.35) / 0.5).clamp(0.0, 1.0),
                });
                if progress >= 1.0 {
                    self.grab(world, to, pos2(hang.x, self.position.y));
                    self.start(Action::Climb { to_y: hang.y });
                }
                false
            }
            Action::Swing { swing, leap } => {
                self.swing(swing, leap, dt);
                false
            }
            Action::Trick { seconds, .. } => {
                self.position.x += self.velocity.x * dt;
                if let Some(why) = self.falls_because
                    && self.action_time > 0.7 * seconds
                {
                    self.fall(world, why, Landing::Nose);
                    return false;
                }
                let is_done = self.action_time >= seconds;
                if is_done {
                    self.tell_mind(Event::DidTrick, world);
                }
                is_done
            }
            Action::Hang { hold, seconds, .. } => {
                let is_done = self.action_time >= seconds;
                if is_done && hold == Hold::Caught {
                    self.tell_mind(Event::CaughtHimself, world);
                }
                is_done
            }
            Action::Slip { why, to, land } => {
                if self.action_time >= TIME_TO_SLIP {
                    self.on_wall = false;
                    self.grabs_next = false;
                    self.falls_because = Some(why);
                    let seconds = (2.0 * (land.y - self.position.y) / GRAVITY).sqrt();
                    self.velocity = vec2((land.x - self.position.x) / seconds, 0.0);
                    let leap = Leap {
                        landing: Landing::Bottom,
                        ..Leap::plain(to, land)
                    };
                    self.start(Action::Fly { leap, seconds });
                }
                false
            }
            Action::Fallen { .. } => {
                self.velocity.x = approach(self.velocity.x, 0.0, 420.0 * dt);
                self.position.x += self.velocity.x * dt;
                self.action_time >= TIME_ON_THE_GROUND
            }
            Action::LowerDown { to, hang, seconds } => {
                let progress = self.action_time / seconds;
                let top = world.perches[self.perch].first.y;
                self.position = self.over_the_edge(hang, top, 1.0 - progress);
                if progress >= 1.0 {
                    self.perch = to;
                    self.on_wall = true;
                    self.wall_below = world.perches[self.perch].wall_end - self.position.y;
                    // The wall can go on above the ledge that he came from.
                    self.edge_y = edge_of(&world.perches[to]);
                }
                progress >= 1.0
            }
            Action::Stand { seconds } | Action::Land { seconds, .. } | Action::Act(_, seconds) => {
                // A soft landing hardly slows him down, so he can run on.
                let lands_softly = matches!(
                    self.action,
                    Action::Land {
                        landing: Landing::Soft,
                        ..
                    }
                );
                let braking = if lands_softly { 200.0 } else { BRAKING };
                self.velocity.x = approach(self.velocity.x, 0.0, braking * dt);
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
        }
    }

    /// Goes on with the plan, and makes a new one when it runs out.
    fn start_next_step(&mut self, world: &World) {
        for _ in 0..30 {
            match self.plan.pop_front() {
                Some(step) if self.begin(step, world) => return,
                Some(_) => {}
                None => self.plan = self.mind.decide(world, self.perch, self.position).into(),
            }
        }
        // He can't think of anything to do, so he takes a moment.
        self.start(Action::Stand { seconds: 0.3 });
    }

    /// Starts a step. Returns false when there is nothing to do for it.
    fn begin(&mut self, step: Step, world: &World) -> bool {
        match step {
            Step::MoveTo { x, speed } => {
                self.omen = self.see_omen(world, x);
                if (x - self.position.x).abs() <= 3.0 {
                    return false;
                }
                self.facing = (x - self.position.x).signum();
                self.start(Action::Move { x, speed });
            }
            Step::Face(direction) => {
                self.facing = direction;
                return false;
            }
            Step::Jump(mut leap) => {
                match std::mem::replace(&mut self.omen, Omen::Clean) {
                    Omen::LosesHisNerve => {
                        self.lose_his_nerve(leap);
                        return false;
                    }
                    Omen::WillFall(why) => {
                        self.falls_because = Some(why);
                        leap.landing = Landing::Nose;
                        leap.standing = false;
                    }
                    Omen::Clean | Omen::LooksAtYou => {}
                }
                // On a wall he only turns around when he lets go.
                if !self.on_wall {
                    self.face_landing(world, leap);
                }
                let seconds = if self.on_wall {
                    // He looks back over his shoulder before he lets go.
                    0.55 - 0.27 * self.mind.energy
                } else if leap.standing {
                    0.42
                } else {
                    self.wind_up_time()
                };
                self.start(Action::WindUp { leap, seconds });
            }
            Step::ClimbTo(to_y) => self.start(Action::Climb { to_y }),
            Step::CrossTo(x) => {
                if (x - self.position.x).abs() < 1.0 {
                    return false;
                }
                self.facing = (x - self.position.x).signum();
                self.start(Action::Cross { x });
            }
            Step::Reach { to, place } => {
                let from = self.position;
                let mut seconds = 0.42;
                if let Surface::Wall(facing) = world.perches[to].surface {
                    self.facing = facing;
                } else if self.on_wall {
                    self.facing = (place.x - from.x).signum();
                } else {
                    let rise = from.y - place.y;
                    seconds = self.time_to_crouch() + (2.0 * rise / GRAVITY).sqrt();
                }
                self.velocity = Vec2::ZERO;
                self.start(Action::Reach {
                    to,
                    from,
                    place,
                    seconds,
                });
            }
            Step::PullUp { to, care } => {
                self.edge_y = world.perches[to].first.y;
                if care == Care::None {
                    let can_fall = self.ground_to_fall_on(world).is_some();
                    let steps = self.mind.before_pull_up(to, self.position, can_fall);
                    self.do_first(steps);
                    return false;
                }
                let slower = if care == Care::Slow { 2.2 } else { 1.0 };
                self.start(Action::PullUp {
                    to,
                    from: self.position,
                    seconds: slower * (1.15 - 0.68 * self.mind.energy),
                });
            }
            Step::Hang(hold, seconds, reason) => {
                self.mind.tell(&format!("{hold:?}, because: {reason:?}"));
                self.hang(world, hold, seconds);
            }
            Step::SlipOff { why } => match (why, self.ground_to_fall_on(world)) {
                (Some(why), Some((to, land))) => self.start(Action::Slip { why, to, land }),
                _ => self.hang(world, Hold::Caught, 0.7),
            },
            Step::LowerDown { to, hang } => {
                self.edge_y = self.position.y;
                self.velocity = Vec2::ZERO;
                self.start(Action::LowerDown {
                    to,
                    hang,
                    seconds: 0.95 - 0.45 * self.mind.energy,
                });
            }
            Step::LetGo(leap) => {
                self.on_wall = false;
                self.grabs_next = false;
                self.velocity = Vec2::ZERO;
                let seconds = (2.0 * (leap.land.y - self.position.y) / GRAVITY).sqrt();
                self.start(Action::Fly { leap, seconds });
            }
            Step::Swing(swing, leap) => {
                self.facing = swing.direction();
                self.velocity = swing.jump;
                self.mind.spend(0.02);
                self.start(Action::FlyToRope { swing, leap });
            }
            Step::ClimbRope { to, hang } => {
                self.position.x = hang.x;
                self.start(Action::ThrowRope { to, hang });
            }
            Step::HoldRope => {
                let hook = self.hook_above(&world.perches[self.perch], self.position);
                self.rope = Some(Rope { hook, flown: 1.0 });
                return false;
            }
            Step::Trick(trick) => {
                if let Omen::WillFall(why) = std::mem::replace(&mut self.omen, Omen::Clean) {
                    self.falls_because = Some(why);
                }
                let starts = self.start_trick(world, trick);
                if !starts {
                    self.falls_because = None;
                    self.mind.trick_to_repeat = None;
                }
                return starts;
            }
            Step::TakeFlag => {
                self.mind.take_flag();
                return false;
            }
            Step::Act(gesture, seconds, reason) => {
                self.mind.tell(&format!("{gesture:?}, because: {reason:?}"));
                self.start(Action::Act(gesture, seconds));
            }
        }
        true
    }

    /// Asks his mind how the jump or the trick after this run will go. That is known early,
    /// so that you can see it coming.
    fn see_omen(&mut self, world: &World, x: f32) -> Omen {
        let next = self.plan.front().copied();
        let trick_ends = match next {
            Some(Step::Trick(trick)) => Some(x + self.direction_to(x) * length_of(trick)),
            Some(Step::Jump(leap)) if leap.to == self.perch && leap.trick.is_some() => {
                Some(leap.land.x)
            }
            _ => None,
        };
        if let Some(end) = trick_ends {
            // Nobody should fall half over an edge.
            return match self.mind.before_trick() {
                Omen::WillFall(_) if !world.perches[self.perch].has_room_around(end, 60.0) => {
                    Omen::LooksAtYou
                }
                omen => omen,
            };
        }
        let Some(Step::Jump(leap)) = next else {
            return Omen::Clean;
        };
        if self.on_wall || leap.standing || leap.to == self.perch {
            return Omen::Clean;
        }
        let from = pos2(x, self.position.y);
        let speed = launch(from, leap.land).0.x;
        let margin = parkour::margin(speed, false, self.mind.energy);
        let goal = &world.perches[leap.to];
        let run_up = x - (leap.land.x - x).signum() * 120.0;
        match self.mind.before_jump(margin.clamp(0.0, 1.0)) {
            Omen::WillFall(_) if !goal.is_top() || !goal.has_room_around(leap.land.x, 60.0) => {
                Omen::Clean
            }
            Omen::LosesHisNerve if !world.perches[self.perch].has_room_around(run_up, 5.0) => {
                Omen::Clean
            }
            omen => omen,
        }
    }

    fn direction_to(&self, x: f32) -> f32 {
        if (x - self.position.x).abs() < 3.0 {
            self.facing
        } else {
            (x - self.position.x).signum()
        }
    }

    /// He stops at the very edge, goes back, and takes a proper run at it.
    fn lose_his_nerve(&mut self, leap: Leap) {
        let edge = self.position.x;
        let direction = (leap.land.x - edge).signum();
        self.do_first(vec![
            Step::Act(Gesture::Teeter, 1.1, Reason::LostHisNerve),
            Step::MoveTo {
                x: edge - direction * 120.0,
                speed: JOG,
            },
            Step::Face(direction),
            Step::Act(Gesture::GetReady, 0.6, Reason::LostHisNerve),
            Step::MoveTo {
                x: edge,
                speed: 290.0,
            },
            Step::Jump(leap),
        ]);
    }

    /// Where he would land if he let go now, a little away from the wall.
    fn ground_to_fall_on(&self, world: &World) -> Option<(usize, Pos2)> {
        world.ground_below(self.position - vec2(self.facing * 12.0, 0.0))
    }

    fn hang(&mut self, world: &World, hold: Hold, seconds: f32) {
        let edge = self.position.y - self.edge_y;
        let grip = if world.perches[self.perch].is_under() {
            Grip::Bar
        } else if (edge - HAND_HEIGHT).abs() < 8.0 {
            Grip::Edge
        } else {
            Grip::Wall
        };
        self.velocity = Vec2::ZERO;
        self.start(Action::Hang {
            hold,
            grip,
            seconds,
        });
    }

    /// He hits the ground, and not with his feet.
    fn fall(&mut self, world: &World, why: Why, landing: Landing) {
        self.falls_because = None;
        let trick = match self.action {
            Action::Trick { trick, .. } => Some(trick),
            Action::Fly { leap, .. } if leap.to == self.perch => leap.trick,
            _ => None,
        };
        self.mind.trick_to_repeat = trick.map(|trick| (trick, self.facing));
        self.velocity = vec2(self.velocity.x * 0.7, 0.0);
        self.start(Action::Fallen { landing });
        self.tell_mind(Event::Fell { why, landing }, world);
    }

    fn start(&mut self, action: Action) {
        self.action = action;
        self.action_time = 0.0;
        // Keep the difference between the old pose and the new one, and let it fade.
        self.leftover = self.pose.minus(Pose::of(self)).the_short_way();
    }

    fn move_towards(&mut self, x: f32, speed: f32, dt: f32) -> bool {
        let distance = (x - self.position.x) * self.facing;
        let forward_speed = self.velocity.x * self.facing;
        let runs_through = self.keeps_speed_at(x);
        let speed = speed + (CRAWL_SPEED - speed).min(0.0) * self.low;

        let wanted = if runs_through {
            speed
        } else {
            // The fastest speed he can still stop from in time.
            speed.min((2.0 * 0.7 * BRAKING * distance.max(0.0)).sqrt())
        };
        let slides = self.low > 0.4 && forward_speed > CRAWL_SPEED;
        let change = if wanted > forward_speed {
            ACCELERATION
        } else if slides && distance > 30.0 {
            SLIDING_FRICTION
        } else {
            BRAKING
        };
        self.velocity.x = self.facing * approach(forward_speed, wanted, change * dt);
        self.position.x += self.velocity.x * dt;

        // Before a running jump he has to start winding up a little early.
        let early = if runs_through {
            match self.plan.front() {
                Some(Step::Jump(_)) => forward_speed * self.wind_up_time(),
                _ => 1.5,
            }
        } else {
            1.5
        };
        distance <= early.max(1.5)
    }

    /// He only brakes when the next step doesn't go on in the same direction.
    fn keeps_speed_at(&self, x: f32) -> bool {
        let next = self.plan.iter().find(|s| !matches!(s, Step::TakeFlag));
        match next {
            Some(Step::Jump(leap)) if leap.standing || self.omen == Omen::LosesHisNerve => false,
            Some(Step::Jump(leap)) => (leap.land.x - x) * self.facing > 0.0,
            Some(Step::MoveTo { x: next, .. }) => (next - x) * self.facing > 0.0,
            Some(Step::Swing(swing, _)) => swing.direction() == self.facing,
            Some(Step::Trick(_)) => true,
            _ => false,
        }
    }

    /// From the ground he has to jump up to the top bar. From a wall he only reaches over.
    pub fn time_to_crouch(&self) -> f32 {
        if self.on_wall { 0.0 } else { 0.2 }
    }

    /// A standing jump needs a deep crouch, a running jump only a quick dip.
    fn wind_up_time(&self) -> f32 {
        if self.velocity.x.abs() > 100.0 {
            0.08
        } else {
            0.22
        }
    }

    fn face_landing(&mut self, world: &World, leap: Leap) {
        let distance = leap.land.x - self.position.x;
        if let Surface::Wall(facing) = world.perches[leap.to].surface {
            self.facing = facing;
        } else if distance.abs() > 3.0 {
            self.facing = distance.signum();
        }
    }

    fn take_off(&mut self, world: &World, mut leap: Leap) {
        self.face_landing(world, leap);
        self.on_wall = false;
        self.grabs_next = !world.perches[leap.to].is_top();
        let (velocity, mut seconds) = launch(self.position, leap.land);
        self.velocity = velocity;
        self.effort = 1.0 - parkour::margin(velocity.x, leap.standing, self.mind.energy);
        let on_the_spot = leap.to == self.perch && (leap.land.x - self.position.x).abs() < 20.0;
        if on_the_spot {
            // Vary the height, go higher for a trick, but don't hit a ceiling.
            let wanted = if leap.trick.is_some() {
                44.0
            } else {
                random_between(6.0, 24.0)
            };
            let room = world.headroom(self.position) - STANDING_ROOM;
            let height = room.clamp(2.0, wanted);
            self.velocity = vec2(0.0, -(2.0 * GRAVITY * height).sqrt());
            seconds = -2.0 * self.velocity.y / GRAVITY;
        }
        // Too little time or too low a ceiling turns a trick into a plain jump.
        let has_room = leap.to != self.perch || world.headroom(leap.land) > 100.0;
        if seconds < 0.36 || !has_room {
            leap.trick = None;
        }
        self.mind.spend(0.02);
        if self.grabs_next {
            self.edge_y = edge_of(&world.perches[leap.to]);
        }
        self.start(Action::Fly { leap, seconds });
    }

    fn touch_down(&mut self, world: &World, leap: Leap) {
        let impact = self.velocity.y;
        self.position.y = leap.land.y;
        self.velocity.y = 0.0;
        if world.perches[leap.to].is_top() {
            if let Some(why) = self.falls_because {
                self.fall(world, why, leap.landing);
                self.arrive_on(leap.to);
                return;
            }
            let did_trick = leap.trick.is_some() && leap.to == self.perch;
            self.arrive_on(leap.to);
            self.land(world, leap.landing, impact);
            let effort = self.effort;
            let event = if did_trick {
                Event::DidTrick
            } else {
                Event::Landed { effort }
            };
            self.tell_mind(event, world);
        } else {
            self.grab(world, leap.to, leap.land);
            self.start_next_step(world);
        }
    }

    /// Holds on to a wall, and carries on from there.
    fn grab(&mut self, world: &World, wall: usize, place: Pos2) {
        self.position = place;
        self.velocity = Vec2::ZERO;
        self.on_wall = true;
        self.wall_below = world.perches[wall].wall_end - self.position.y;
        self.edge_y = edge_of(&world.perches[wall]);
        // Both hands are high at this moment of a climb, just like when he catches hold.
        self.stride = 0.35;
        self.arrive_on(wall);
    }

    fn arrive_on(&mut self, perch: usize) {
        self.perch = perch;
        self.mind.arrived_at(perch);
    }

    /// Follows the arc of the rope, and lets go at the right moment.
    fn swing(&mut self, swing: Swing, leap: Leap, dt: f32) {
        let turning = swing.direction() * swing.speed_at(self.rope_angle) / swing.length;
        self.rope_angle += turning * dt;
        self.position = swing.hands_at(self.rope_angle) + vec2(0.0, GRIP_HEIGHT);
        self.velocity = swing.velocity_at(self.rope_angle);
        if (self.rope_angle - swing.release_angle) * swing.direction() >= 0.0 {
            self.mind.spend(0.02);
            self.grabs_next = false;
            let depth = leap.land.y - self.position.y;
            let seconds = time_to_fall(depth, self.velocity.y);
            self.start(Action::Fly { leap, seconds });
        }
    }

    /// The hook comes back when he is done with it.
    fn update_rope(&mut self, dt: f32) {
        let in_use = matches!(
            self.action,
            Action::FlyToRope { .. }
                | Action::Swing { .. }
                | Action::ThrowRope { .. }
                | Action::Climb { .. }
        );
        if let Some(rope) = &mut self.rope
            && !in_use
        {
            rope.flown -= 5.0 * dt;
            if rope.flown <= 0.0 {
                self.rope = None;
            }
        }
    }

    /// Ducks when the ceiling is low, a little before he gets there.
    fn update_low(&mut self, dt: f32, world: &World) {
        let y = world.perches[self.perch].first.y;
        let ahead = self.facing * (15.0 + 0.3 * self.velocity.x.abs());
        let room_at = |x: f32| world.headroom(pos2(self.position.x + x, y));
        let room = room_at(ahead)
            .min(room_at(0.0))
            .min(room_at(-18.0 * self.facing));
        let on_top = !self.on_wall && world.perches[self.perch].is_top();
        let wanted = if on_top {
            ((STANDING_ROOM - room) / 25.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.low = approach(self.low, wanted, 4.0 * dt);
        let too_tight = ((CRAWLING_ROOM - room) / 8.0).clamp(0.0, 1.0) * wanted;
        self.flat = approach(self.flat, too_tight, 4.0 * dt);
        let fast_enough = ((self.velocity.x.abs() - 75.0) / 50.0).clamp(0.0, 1.0);
        self.slide = approach(self.slide, fast_enough, 5.0 * dt);
    }

    /// He looks at the next target before he has finished this move. That replaces
    /// stopping to think.
    fn update_gaze(&mut self, dt: f32) {
        let next = self.plan.iter().take(2).find_map(|step| match step {
            Step::Jump(leap) => Some(leap.land - vec2(0.0, 40.0)),
            Step::Swing(swing, _) => Some(swing.hook),
            _ => None,
        });
        let is_free = !matches!(self.action, Action::Act(..) | Action::Trick { .. });
        let wanted = match next {
            Some(target) if is_free && !self.on_wall => {
                let eyes = self.position - vec2(0.0, 55.0);
                let way = target - eyes;
                0.6 * (-way.y).atan2(way.x.abs().max(20.0)).clamp(-0.9, 1.1)
            }
            _ => 0.0,
        };
        self.gaze += (wanted - self.gaze) * fade(9.0, dt);
    }

    /// The spot on the edge that he holds when he hangs with his feet here.
    fn hook_above(&self, perch: &Perch, hang: Pos2) -> Pos2 {
        let height = if perch.is_under() {
            BAR_HEIGHT + 4.0
        } else {
            HAND_HEIGHT
        };
        hang + vec2(self.facing * (WALL_GAP - 2.0), -height)
    }

    /// Climbing down is for short ways. A longer way down is much more fun as a slide.
    fn slides_down(&self, to_y: f32) -> bool {
        let left = to_y - self.position.y;
        left > 60.0 || (left > 1.0 && self.velocity.y > CLIMB_SPEED)
    }

    /// Heaves himself up first, and then forward over the edge. Returns true when
    /// he stands on top.
    fn pull_up(&mut self, world: &World, to: usize, from: Pos2, progress: f32) -> bool {
        let top = world.perches[to].first.y;
        self.position = self.over_the_edge(from, top, progress);
        if progress < 1.0 {
            return false;
        }
        self.on_wall = false;
        // Strong arms throw him over the edge, straight into his next steps.
        self.velocity = vec2(self.facing * 130.0 * self.mind.energy, 0.0);
        self.position.y = world.perches[to].first.y;
        self.arrive_on(to);
        self.mind.spend(0.02);
        self.tell_mind(Event::GotUp, world);
        true
    }

    /// Between hanging from an edge (0.0) and standing on top (1.0): first up, and
    /// then forward.
    fn over_the_edge(&self, hang: Pos2, top: f32, progress: f32) -> Pos2 {
        let up = ease(progress / 0.75);
        let over = ease((progress - 0.35) / 0.65);
        hang + vec2(self.facing * over * (WALL_GAP + 12.0), -up * (hang.y - top))
    }

    fn land(&mut self, world: &World, landing: Landing, impact: f32) {
        if landing == Landing::Roll && self.start_trick(world, Trick::Roll) {
            return;
        }
        let depth = (impact / 620.0).clamp(0.2, 1.0);
        let seconds = if landing == Landing::Stick {
            self.velocity.x *= 0.15;
            0.12 + 0.4 * depth * (1.2 - self.mind.energy)
        } else {
            0.05 + 0.2 * depth
        };
        self.start(Action::Land {
            landing,
            depth,
            seconds,
        });
    }

    /// Starts a trick on the ground, if there is room for it.
    fn start_trick(&mut self, world: &World, trick: Trick) -> bool {
        let ground = &world.perches[self.perch];
        let end = self.position.x + self.facing * (length_of(trick) + 8.0);
        let on_ground = end > ground.first.x && end < ground.last.x;
        let room = world
            .headroom(pos2(end, ground.first.y))
            .min(world.headroom(self.position));
        if !on_ground || room < STANDING_ROOM + 8.0 {
            return false;
        }
        let speed = self.velocity.x.abs().clamp(170.0, 235.0);
        self.velocity.x = self.facing * speed;
        self.mind.spend(0.006);
        self.start(Action::Trick {
            trick,
            seconds: length_of(trick) / speed,
        });
        true
    }

    fn stay_on_top(&mut self, world: &World) {
        // While he climbs over an edge he is between two perches.
        if matches!(
            self.action,
            Action::PullUp { .. } | Action::LowerDown { .. }
        ) {
            return;
        }
        let ground = &world.perches[self.perch];
        self.position.x = self.position.x.clamp(ground.first.x, ground.last.x);
    }

    fn update_feelings(&mut self, dt: f32, world: &World) {
        self.climbing_for = match self.action {
            Action::Climb { .. } | Action::Cross { .. } => self.climbing_for + dt,
            _ if self.on_wall => self.climbing_for,
            Action::Hang { .. } | Action::PullUp { .. } | Action::Reach { .. } => self.climbing_for,
            _ => 0.0,
        };
        // On a long climb he stops once to look how far he has come.
        if self.climbing_for > LONG_CLIMB && self.rope.is_none() {
            let rest_of_the_way = match self.action {
                Action::Climb { to_y } => Some(Step::ClimbTo(to_y)),
                Action::Cross { x } => Some(Step::CrossTo(x)),
                _ => None,
            };
            if let Some(step) = rest_of_the_way {
                // Once is enough until he has stood on his feet again.
                self.climbing_for = f32::NEG_INFINITY;
                self.plan.push_front(step);
                self.tell_mind(Event::LongHaul, world);
                self.start_next_step(world);
            }
        }
        let resting = matches!(self.action, Action::Act(gesture, _) if gesture.is_restful());
        let effort = if self.on_wall {
            0.6
        } else {
            (self.velocity.x.abs() / 290.0).min(1.0)
        };
        self.mind.feel(dt, effort, resting);
    }

    /// The small things that never stop: breathing, blinking, turning, swaying.
    fn update_details(&mut self, dt: f32, speed_before: f32) {
        let breaths_per_second = 0.25 + 1.3 * self.mind.breathless;
        self.breath = (self.breath + breaths_per_second * dt) % 1.0;

        self.next_blink -= dt;
        if self.next_blink < -0.12 {
            // Mostly a few seconds apart, but sometimes a quick double blink.
            let double = fastrand::f32() < 0.15;
            self.next_blink = if double {
                0.12
            } else {
                random_between(1.5, 5.5)
            };
        }
        // A blink would hide the best part.
        let stares = match self.action {
            Action::Slip { .. } | Action::Fallen { .. } | Action::Act(Gesture::LookAtYou, _) => {
                true
            }
            Action::Fly { leap, .. } => leap.landing == Landing::Bottom,
            _ => false,
        };
        if stares {
            self.next_blink = self.next_blink.max(0.3);
        }
        let napping = matches!(self.action, Action::Act(Gesture::Nap, _));
        self.eyes_closed = napping || self.next_blink < 0.0;

        // In the air his whole body has to turn, which takes a little longer.
        let in_the_air = matches!(self.action, Action::Fly { .. });
        let turning_speed = if in_the_air { 11.0 } else { 13.0 };
        self.turn = approach(self.turn, self.facing, turning_speed * dt);

        let shows_off = matches!(
            self.omen,
            Omen::LooksAtYou | Omen::WillFall(Why::ShowingOff)
        );
        let looks_at_you = shows_off && matches!(self.action, Action::Move { .. });
        self.glance = approach(self.glance, f32::from(looks_at_you), 6.0 * dt);

        let on_foot = matches!(self.action, Action::Move { .. } | Action::Stand { .. });
        let push = (self.velocity.x - speed_before) / dt * self.facing;
        let wanted_sway = if on_foot {
            // In a hurry his head is faster than his feet.
            let hurry = if self.omen == Omen::WillFall(Why::Hurrying) {
                0.3
            } else {
                0.0
            };
            (push / 2600.0).clamp(-0.38, 0.3) + hurry
        } else {
            0.0
        };
        self.sway += (wanted_sway - self.sway) * fade(10.0, dt);

        let speed = self.velocity.x.abs();
        let slides = matches!(self.action, Action::Climb { to_y } if self.slides_down(to_y));
        let strides_per_second = if slides {
            0.0
        } else if matches!(self.action, Action::Cross { .. }) {
            speed / BAR_STRIDE
        } else if self.on_wall {
            -self.velocity.y / CLIMB_STRIDE
        } else {
            speed / (stride_length(speed) * (1.0 - self.low) + CRAWL_STRIDE * self.low)
        };
        self.stride = (self.stride + strides_per_second * dt).rem_euclid(1.0);
    }

    fn update_pose(&mut self, dt: f32) {
        self.leftover = self.leftover.plus(self.leftover, -fade(11.0, dt));
        let mut pose = Pose::of(self).plus(self.leftover, 1.0);
        pose.hold_the_edge(self);
        pose.turn_legs_slowly(&self.pose, 40.0 * dt);
        self.pose = pose;
        // When one pose flows into another, a foot could dip into the floor.
        let on_the_floor = match self.action {
            Action::Act(gesture, _) => gesture != Gesture::SitOnEdge,
            Action::Stand { .. }
            | Action::Move { .. }
            | Action::WindUp { .. }
            | Action::Land { .. }
            | Action::Fallen { .. }
            | Action::Trick { .. } => !self.on_wall,
            _ => false,
        };
        if on_the_floor {
            self.legs_below -= self.legs_below * fade(11.0, dt);
            self.pose = self.pose.no_deeper_than(self.legs_below);
        } else {
            self.legs_below = self.pose.depth_in_the_ground().max(0.0);
        }
    }
}

/// Moves `value` towards `target`, but by no more than `most`.
fn approach(value: f32, target: f32, most: f32) -> f32 {
    value + (target - value).clamp(-most, most)
}

/// How much of a gap to close this frame, so motion looks the same at any frame rate.
fn fade(speed: f32, dt: f32) -> f32 {
    1.0 - (-speed * dt).exp()
}

/// The top edge of a wall. A bar has none, so there it is endlessly far up.
fn edge_of(perch: &Perch) -> f32 {
    if perch.is_under() {
        f32::NEG_INFINITY
    } else {
        perch.first.y.min(perch.last.y) - HAND_HEIGHT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever he does, he must look like a body and not like a bundle of sticks.
    fn check_body(run: &Run) {
        // Look at the pose from the side, where nothing is made narrower.
        let body = run.pose.skeleton(Pos2::ZERO, 1.0);
        for (limb, half, bends) in [
            (body.near_leg, 15.0, 1.0),
            (body.far_leg, 15.0, 1.0),
            (body.near_arm, 12.5, -1.0),
            (body.far_arm, 12.5, -1.0),
        ] {
            let (upper, lower) = (limb[1] - limb[0], limb[2] - limb[1]);
            let stretch = (upper.length() - half).abs() + (lower.length() - half).abs();
            assert!(stretch < 0.5, "a limb is {stretch} too long or too short");
            // Knees bend backwards and elbows bend forwards.
            let bend = (upper.x * lower.y - upper.y * lower.x) / (half * half) * bends;
            assert!(bend > -0.45, "a joint bends {bend} the wrong way");
        }
    }

    #[test]
    fn his_hands_stay_on_the_edge_when_he_pulls_himself_up() {
        fastrand::seed(3);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        let mut run = Run::new(&world, 0.8);
        (run.facing, run.turn) = (1.0, 1.0);
        let from = run.position;
        run.edge_y = from.y - HAND_HEIGHT;
        let edge = pos2(from.x + WALL_GAP, run.edge_y);
        run.action = Action::PullUp {
            to: 0,
            from,
            seconds: 1.0,
        };
        for step in 0..=70 {
            run.action_time = step as f32 / 100.0;
            run.position = run.over_the_edge(from, run.edge_y, run.action_time);
            run.pose = Pose::of(&run);
            let body = run.skeleton();
            for hand in [body.near_arm[2], body.far_arm[2]] {
                assert!(hand.distance(edge) < 5.0, "{hand} doesn't hold {edge}");
            }
        }
    }

    /// Lets Run live for half an hour, much faster than real time.
    #[test]
    fn a_long_life_is_varied_and_stays_in_the_world() {
        fastrand::seed(7);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        let mut run = Run::new(&world, 0.5);
        let mut longest = 0.0_f32;
        let mut visited = vec![false; world.perches.len()];
        let (mut moving, mut climbing, mut resting, mut frames) = (0, 0, 0, 0);

        for _ in 0..30 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            assert!(run.position.x > 0.0 && run.position.x < world.size.x);
            assert!(run.position.y > 0.0 && run.position.y < world.size.y);
            longest = run.scarf.longest_link().max(longest);
            assert!(run.velocity.y < 480.0, "falling this fast would hurt");

            check_body(&run);

            visited[run.perch] = true;
            frames += 1;
            match run.action {
                Action::Act(gesture, _) if gesture.is_restful() => resting += 1,
                Action::Climb { .. } | Action::PullUp { .. } => climbing += 1,
                Action::Act(..) | Action::Stand { .. } => {}
                _ => moving += 1,
            }
        }

        let seen = visited.iter().filter(|seen| **seen).count();
        let share = |count: i32| count as f32 / frames as f32;
        println!(
            "saw {seen} of {}, moving {:.2}, climbing {:.2}, resting {:.2}",
            visited.len(),
            share(moving),
            share(climbing),
            share(resting)
        );
        assert!(
            longest < 8.0,
            "the scarf must not stretch, but it is {longest}"
        );
        assert!(seen > world.boxes.len(), "he should get around");
        assert!(share(moving) > 0.35, "he is restless");
        assert!(share(resting) > 0.05, "but not tireless");
    }

    /// Hands that hold must stay on the edge, and nothing on the ground may float.
    fn check_contact(run: &Run) {
        let body = run.skeleton();
        match run.action {
            Action::Hang {
                hold,
                grip: Grip::Edge,
                ..
            } if run.action_time > 0.4 => {
                let edge = pos2(run.position.x + run.facing * WALL_GAP, run.edge_y);
                let gap = body.near_arm[2].distance(edge);
                assert!(gap < 1.5, "{hold:?}: his hand is {gap} away from the edge");
            }
            Action::Climb { .. } => {
                for hand in [body.near_arm[2], body.far_arm[2]] {
                    let above = run.edge_y - hand.y;
                    assert!(above < 1.0, "his hand is {above} above the edge");
                }
            }
            // A cheer is made of little jumps.
            Action::Act(Gesture::Cheer, _) => {}
            Action::Fallen { .. } | Action::Act(..) if run.action_time > 0.4 => {
                let limbs = [body.near_leg, body.far_leg, body.near_arm, body.far_arm];
                let lowest = limbs.as_flattened().iter().map(|point| point.y);
                let gap = run.position.y - lowest.fold(f32::MIN, f32::max);
                assert!(gap < 3.0, "he floats {gap} above the ground");
            }
            _ => {}
        }
    }

    /// He shows off, falls, looks whether you have seen it, and tries again.
    #[test]
    fn he_falls_and_tries_again() {
        fastrand::seed(5);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        let mut run = Run::new(&world, 0.5);
        let (mut falls, mut looks, mut cheers, mut was) = (0, 0, 0, false);
        let mut seconds_since_fall = f32::INFINITY;
        let mut closest = f32::INFINITY;
        for _ in 0..60 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            check_contact(&run);
            seconds_since_fall += 1.0 / 120.0;
            let is = matches!(
                run.action,
                Action::Fallen { .. } | Action::Act(Gesture::LookAtYou | Gesture::Cheer, _)
            );
            if is && !was {
                match run.action {
                    Action::Fallen { .. } => {
                        closest = closest.min(seconds_since_fall);
                        falls += 1;
                        seconds_since_fall = 0.0;
                    }
                    Action::Act(Gesture::Cheer, _) => cheers += 1,
                    _ if seconds_since_fall < 5.0 => looks += 1,
                    _ => {}
                }
            }
            was = is;
        }
        println!("{falls} falls, {looks} looks, {cheers} cheers, {closest} seconds apart");
        assert!((20..100).contains(&falls), "{falls} falls in an hour");
        assert!(looks * 2 > falls, "he should mind that you saw it");
        assert!(cheers > 5, "it should work out in the end");
        assert!(closest > 15.0, "a fall isn't funny if it never stops");
    }
}
