//! Run himself: his body, and how it carries out the plans his mind makes.

use crate::mind::{Gesture, Mind, Step};
use crate::pose::{Pose, Skeleton};
use crate::scarf::Scarf;
use crate::world::{GRAVITY, World, launch, random_between};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const ACCELERATION: f32 = 750.0;
const BRAKING: f32 = 950.0;
const ROLL_DISTANCE: f32 = 92.0;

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
        to: usize,
        land_x: f32,
        flip: bool,
        seconds: f32,
    },
    Fly {
        to: usize,
        flip: bool,
        seconds: f32,
    },
    Land {
        depth: f32,
        seconds: f32,
    },
    Roll {
        seconds: f32,
    },
    Act(Gesture, f32),
}

pub struct Run {
    /// The point on the ground between his feet.
    pub position: Pos2,
    pub velocity: Vec2,
    /// 1.0 when he faces right, -1.0 when he faces left.
    pub facing: f32,
    /// Follows `facing` smoothly, so that he visibly turns around.
    pub turn: f32,
    pub platform: usize,
    pub action: Action,
    pub action_time: f32,
    /// How far through a pair of steps his legs are, from 0.0 to 1.0.
    pub stride: f32,
    /// Leaning into speeding up and out of slowing down.
    pub sway: f32,
    pub breath: f32,
    pub eyes_closed: bool,
    pub mind: Mind,
    pub scarf: Scarf,
    plan: VecDeque<Step>,
    next_blink: f32,
    pose: Pose,
    /// What is left of the previous pose. It fades, so poses flow into each other.
    leftover: Pose,
}

impl Run {
    pub fn new(world: &World) -> Self {
        let position = pos2(200.0, world.platforms[0].y);
        Self {
            position,
            velocity: Vec2::ZERO,
            facing: 1.0,
            turn: 1.0,
            platform: 0,
            action: Action::Stand { seconds: 1.0 },
            action_time: 0.0,
            stride: 0.0,
            sway: 0.0,
            breath: 0.0,
            eyes_closed: false,
            mind: Mind::new(world),
            scarf: Scarf::new(position - vec2(0.0, 50.0)),
            plan: VecDeque::new(),
            next_blink: 2.0,
            pose: Pose::default(),
            leftover: Pose::default(),
        }
    }

    /// Moves his whole life forward by `dt` seconds.
    pub fn update(&mut self, dt: f32, world: &World) {
        self.action_time += dt;
        let speed_before = self.velocity.x;

        if self.carry_on(dt, world) {
            self.start_next_step(world);
        }
        if !matches!(self.action, Action::Fly { .. }) {
            self.stay_on_platform(world);
        }

        self.update_feelings(dt);
        self.update_details(dt, speed_before);
        self.update_pose(dt);
        // In the air there is no floor for the scarf to rest on.
        let floor = match self.action {
            Action::Fly { .. } => f32::INFINITY,
            _ => world.platforms[self.platform].y,
        };
        self.scarf.update(dt, self.skeleton().neck, floor);
    }

    pub fn skeleton(&self) -> Skeleton {
        self.pose.skeleton(self.position, self.turn)
    }

    /// Continues the current action. Returns true when it is finished.
    fn carry_on(&mut self, dt: f32, world: &World) -> bool {
        match self.action {
            Action::Move { x, speed } => self.move_towards(x, speed, dt),
            Action::WindUp {
                to,
                land_x,
                flip,
                seconds,
            } => {
                self.position.x += self.velocity.x * dt;
                if self.action_time >= seconds {
                    self.take_off(world, to, land_x, flip);
                }
                false
            }
            Action::Fly { to, .. } => {
                self.velocity.y += GRAVITY * dt;
                self.position += self.velocity * dt;
                let floor = world.platforms[to].y;
                if self.velocity.y > 0.0 && self.position.y >= floor {
                    self.touch_down(world, to);
                }
                false
            }
            Action::Roll { seconds } => {
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
            Action::Stand { seconds } | Action::Land { seconds, .. } | Action::Act(_, seconds) => {
                self.velocity.x = approach(self.velocity.x, 0.0, BRAKING * dt);
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
        }
    }

    /// Looks at the next step of the plan and starts doing it.
    fn start_next_step(&mut self, world: &World) {
        let Some(step) = self.plan.pop_front() else {
            // Nothing left to do: make a new plan, after a moment's thought.
            self.plan = self
                .mind
                .decide(world, self.platform, self.position.x)
                .into();
            let thinking = random_between(0.0, 0.7) * random_between(0.2, 1.0);
            self.start(Action::Stand { seconds: thinking });
            return;
        };

        match step {
            Step::MoveTo { x, speed } => {
                if (x - self.position.x).abs() > 3.0 {
                    self.facing = (x - self.position.x).signum();
                    self.start(Action::Move { x, speed });
                }
            }
            Step::Face(direction) => self.facing = direction,
            Step::Jump { to, land_x, flip } => {
                let distance = land_x - self.position.x;
                if distance.abs() > 3.0 {
                    self.facing = distance.signum();
                }
                let seconds = self.wind_up_time();
                self.start(Action::WindUp {
                    to,
                    land_x,
                    flip,
                    seconds,
                });
            }
            Step::Roll => self.start_roll(world),
            Step::Act(gesture, seconds) => self.start(Action::Act(gesture, seconds)),
        }
    }

    fn start(&mut self, action: Action) {
        self.action = action;
        self.action_time = 0.0;
        // Keep the difference between the old pose and the new one, and let it fade.
        self.leftover = self.pose.plus(Pose::of(self), -1.0);
        // A whole turn looks the same as no turn, so don't unwind it after a roll.
        self.leftover.spin -= TAU * (self.leftover.spin / TAU).round();
    }

    fn move_towards(&mut self, x: f32, speed: f32, dt: f32) -> bool {
        let distance = (x - self.position.x) * self.facing;
        let forward_speed = self.velocity.x * self.facing;
        let runs_through = self.keeps_speed_at(x);

        let wanted = if runs_through {
            speed
        } else {
            // The fastest speed he can still stop from in time.
            speed.min((2.0 * 0.7 * BRAKING * distance.max(0.0)).sqrt())
        };
        let change = if wanted > forward_speed {
            ACCELERATION
        } else {
            BRAKING
        };
        self.velocity.x = self.facing * approach(forward_speed, wanted, change * dt);
        self.position.x += self.velocity.x * dt;

        // Before a running jump he has to start winding up a little early.
        let early = if runs_through {
            forward_speed * self.wind_up_time()
        } else {
            1.5
        };
        distance <= early.max(1.5)
    }

    /// He only brakes when the next step isn't a jump or a roll in the same direction.
    fn keeps_speed_at(&self, x: f32) -> bool {
        match self.plan.front() {
            Some(Step::Jump { land_x, .. }) => (land_x - x) * self.facing > 0.0,
            Some(Step::Roll) => true,
            _ => false,
        }
    }

    /// A standing jump needs a deep crouch, a running jump only a quick dip.
    fn wind_up_time(&self) -> f32 {
        if self.velocity.x.abs() > 100.0 {
            0.1
        } else {
            0.3
        }
    }

    fn take_off(&mut self, world: &World, to: usize, land_x: f32, flip: bool) {
        let landing = pos2(land_x, world.platforms[to].y);
        let (velocity, mut seconds) = launch(self.position, landing);
        self.velocity = velocity;
        if to == self.platform {
            // A hop on the spot: vary the height, and go higher for a flip.
            let height = if flip {
                62.0
            } else {
                random_between(10.0, 40.0)
            };
            self.velocity.y = -(2.0 * GRAVITY * height).sqrt();
            seconds = -2.0 * self.velocity.y / GRAVITY;
        }
        self.mind.spend(0.025);
        self.start(Action::Fly { to, flip, seconds });
    }

    fn touch_down(&mut self, world: &World, to: usize) {
        let impact = self.velocity.y;
        self.position.y = world.platforms[to].y;
        self.velocity.y = 0.0;
        if to != self.platform {
            self.platform = to;
            self.mind.arrived_at(to);
        }

        // Rolling out of a hard, fast landing is what skilled runners do.
        let rolls_out = impact > 430.0 && self.velocity.x.abs() > 90.0;
        if rolls_out && self.has_room_to_roll(world) {
            self.start_roll(world);
        } else {
            let depth = (impact / 620.0).clamp(0.25, 1.0);
            self.start(Action::Land {
                depth,
                seconds: 0.12 + 0.3 * depth,
            });
        }
    }

    fn has_room_to_roll(&self, world: &World) -> bool {
        let platform = &world.platforms[self.platform];
        let end = self.position.x + self.facing * (ROLL_DISTANCE + 15.0);
        end > platform.left && end < platform.right
    }

    fn start_roll(&mut self, world: &World) {
        if !self.has_room_to_roll(world) {
            // No room this way. Turn round if he is still, or let it go.
            if self.velocity.x.abs() > 20.0 {
                return;
            }
            self.facing = -self.facing;
            if !self.has_room_to_roll(world) {
                return;
            }
        }
        let speed = self.velocity.x.abs().clamp(150.0, 230.0);
        self.velocity.x = self.facing * speed;
        self.mind.spend(0.015);
        self.start(Action::Roll {
            seconds: ROLL_DISTANCE / speed,
        });
    }

    fn stay_on_platform(&mut self, world: &World) {
        let platform = &world.platforms[self.platform];
        self.position.x = self
            .position
            .x
            .clamp(platform.left + 2.0, platform.right - 2.0);
    }

    fn update_feelings(&mut self, dt: f32) {
        let resting = matches!(self.action, Action::Act(gesture, _) if gesture.is_restful());
        let effort = (self.velocity.x.abs() / 290.0).min(1.0);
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
        let napping = matches!(self.action, Action::Act(Gesture::Nap, _));
        self.eyes_closed = napping || self.next_blink < 0.0;

        self.turn = approach(self.turn, self.facing, 11.0 * dt);

        let on_foot = matches!(self.action, Action::Move { .. } | Action::Stand { .. });
        let push = (self.velocity.x - speed_before) / dt * self.facing;
        let wanted_sway = if on_foot {
            (push / 2600.0).clamp(-0.38, 0.3)
        } else {
            0.0
        };
        self.sway += (wanted_sway - self.sway) * fade(10.0, dt);

        let speed = self.velocity.x.abs();
        self.stride = (self.stride + speed * dt / crate::pose::stride_length(speed)) % 1.0;
    }

    fn update_pose(&mut self, dt: f32) {
        self.leftover = self.leftover.plus(self.leftover, -fade(13.0, dt));
        self.pose = Pose::of(self).plus(self.leftover, 1.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets Run live for half an hour, much faster than real time.
    #[test]
    fn a_long_life_is_varied_and_stays_in_the_world() {
        fastrand::seed(7);
        let world = World::scattered(vec2(1500.0, 850.0));
        let mut run = Run::new(&world);
        let mut visited = vec![false; world.platforms.len()];
        let (mut moving, mut resting, mut frames) = (0, 0, 0);

        for _ in 0..30 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            assert!(run.position.is_finite());
            assert!(run.scarf.longest_link() < 6.0, "the scarf must not stretch");
            assert!(run.position.x > 0.0 && run.position.x < world.size.x);
            assert!(run.position.y > 0.0 && run.position.y < world.size.y);

            visited[run.platform] = true;
            frames += 1;
            match run.action {
                Action::Act(gesture, _) if gesture.is_restful() => resting += 1,
                Action::Act(..) | Action::Stand { .. } => {}
                _ => moving += 1,
            }
        }

        assert!(visited.iter().all(|seen| *seen), "he should get everywhere");
        let share = |count: i32| count as f32 / frames as f32;
        println!("moving {:.2}, resting {:.2}", share(moving), share(resting));
        assert!(share(moving) > 0.35, "he is restless");
        assert!(share(resting) > 0.1, "but not tireless");
    }
}
