//! Poses: where each part of Run's body should be, worked out afresh every frame.
//!
//! A pose is measured from the ground between his feet: `x` is forwards and `y` is
//! up. Angles are in radians: 0.0 hangs straight down (arms) or stands straight up
//! (body), and positive leans or reaches forwards.

use crate::mind::Gesture;
use crate::run::{Action, Run};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

const TORSO: f32 = 20.0;
const HALF_LEG: f32 = 15.0;
const HALF_ARM: f32 = 10.5;
/// Rolls and flips turn around this height.
const MIDDLE: f32 = 18.0;

#[derive(Clone, Copy, Default)]
pub struct Arm {
    pub shoulder: f32,
    pub elbow: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub hip: Vec2,
    pub lean: f32,
    pub nod: f32,
    /// Where he looks: 1.0 is ahead, -1.0 is over his shoulder.
    pub look: f32,
    pub spin: f32,
    pub near_foot: Vec2,
    pub far_foot: Vec2,
    pub near_arm: Arm,
    pub far_arm: Arm,
}

/// The finished figure, as points on the screen.
pub struct Skeleton {
    pub head: Pos2,
    pub eye: Pos2,
    pub neck: Pos2,
    pub hip: Pos2,
    /// Hip, knee, foot.
    pub near_leg: [Pos2; 3],
    pub far_leg: [Pos2; 3],
    /// Shoulder, elbow, hand.
    pub near_arm: [Pos2; 3],
    pub far_arm: [Pos2; 3],
}

impl Pose {
    /// The pose that belongs to what Run is doing at this moment.
    pub fn of(run: &Run) -> Pose {
        let time = run.action_time;
        let mut pose = match run.action {
            Action::Stand { .. } => standing(),
            Action::Move { .. } => striding(run.stride, run.velocity.x.abs()),
            Action::WindUp { seconds, .. } => winding_up(time / seconds),
            Action::Fly { flip, seconds, .. } => flying(run.velocity.y, time / seconds, flip),
            Action::Land { depth, seconds } => landing(depth, time / seconds),
            Action::Roll { seconds } => rolling(time / seconds),
            Action::Act(gesture, seconds) => acting(gesture, time, seconds),
        };
        pose.lean += run.sway;
        pose.breathe(run);
        pose
    }

    /// Breathing lifts the chest and shoulders, more when he is out of breath.
    fn breathe(&mut self, run: &Run) {
        let depth = 0.25 + run.mind.breathless;
        let breath = (run.breath * TAU).sin() * depth;
        self.hip.y += 0.7 * breath;
        self.lean -= 0.035 * breath;
        self.near_arm.shoulder += 0.06 * breath;
        self.far_arm.shoulder += 0.06 * breath;
        // Tired shoulders droop.
        let tired = 1.0 - run.mind.energy;
        self.lean += 0.12 * tired * tired;
        self.nod += 0.2 * tired * tired;
    }

    /// Adds `amount` of another pose to this one.
    pub fn plus(self, other: Pose, amount: f32) -> Pose {
        let add_arm = |a: Arm, b: Arm| Arm {
            shoulder: a.shoulder + b.shoulder * amount,
            elbow: a.elbow + b.elbow * amount,
        };
        Pose {
            hip: self.hip + other.hip * amount,
            lean: self.lean + other.lean * amount,
            nod: self.nod + other.nod * amount,
            look: self.look + other.look * amount,
            spin: self.spin + other.spin * amount,
            near_foot: self.near_foot + other.near_foot * amount,
            far_foot: self.far_foot + other.far_foot * amount,
            near_arm: add_arm(self.near_arm, other.near_arm),
            far_arm: add_arm(self.far_arm, other.far_arm),
        }
    }

    /// A pose part of the way from one to another.
    fn between(from: Pose, to: Pose, amount: f32) -> Pose {
        from.plus(from, -amount).plus(to, amount)
    }

    /// Turns the pose into points on the screen.
    pub fn skeleton(&self, feet: Pos2, turn: f32) -> Skeleton {
        let place = |point: Vec2| {
            let centre = vec2(0.0, MIDDLE);
            let point = centre + rotate_forwards(point - centre, self.spin);
            pos2(feet.x + point.x * turn, feet.y - point.y)
        };

        let shoulder = self.hip + upwards(self.lean) * TORSO;
        let head = shoulder + upwards(self.lean * 0.6 + self.nod) * 10.5;
        let eye = head + rotate_forwards(vec2(3.6 * self.look, 0.8), self.nod);

        let arm = |arm: Arm| {
            let elbow = shoulder - upwards(-arm.shoulder) * HALF_ARM;
            let hand = elbow - upwards(-arm.shoulder - arm.elbow) * HALF_ARM;
            [place(shoulder), place(elbow), place(hand)]
        };
        let leg = |foot: Vec2| {
            let (knee, foot) = bend_leg(self.hip, foot);
            [place(self.hip), place(knee), place(foot)]
        };

        Skeleton {
            head: place(head),
            eye: place(eye),
            neck: place(shoulder + upwards(self.lean) * 2.0),
            hip: place(self.hip),
            near_leg: leg(self.near_foot),
            far_leg: leg(self.far_foot),
            near_arm: arm(self.near_arm),
            far_arm: arm(self.far_arm),
        }
    }
}

/// How much ground a pair of steps covers. Matching this to the speed is what
/// keeps his feet from sliding.
pub fn stride_length(speed: f32) -> f32 {
    mix(36.0, 125.0, hurry(speed))
}

/// 0.0 for a slow walk, 1.0 for a sprint.
fn hurry(speed: f32) -> f32 {
    ((speed - 40.0) / 250.0).clamp(0.0, 1.0)
}

fn standing() -> Pose {
    Pose {
        hip: vec2(0.0, 29.2),
        lean: 0.03,
        look: 1.0,
        near_foot: vec2(4.5, 0.0),
        far_foot: vec2(-4.5, 0.0),
        near_arm: Arm {
            shoulder: -0.08,
            elbow: 0.25,
        },
        far_arm: Arm {
            shoulder: 0.12,
            elbow: 0.25,
        },
        ..Pose::default()
    }
}

/// Walking and running are one motion that changes smoothly with speed.
fn striding(stride: f32, speed: f32) -> Pose {
    let hurry = hurry(speed);
    // The share of each step that a foot spends on the ground.
    let on_ground = mix(0.6, 0.32, hurry);
    let reach = on_ground * stride_length(speed) / 2.0;
    let lift = mix(4.0, 15.0, hurry);

    let foot = |phase: f32| {
        let phase = phase.rem_euclid(1.0);
        if phase < on_ground {
            // On the ground: moves backwards exactly as fast as he moves forwards.
            vec2(mix(reach, -reach, phase / on_ground), 0.0)
        } else {
            let swing = (phase - on_ground) / (1.0 - on_ground);
            // The heel kicks up early and then the leg reaches forward.
            let height = (PI * swing.powf(0.75)).sin() * lift;
            vec2(mix(-reach, reach, smooth(swing)), height)
        }
    };

    // A runner sinks while a foot is down, but a walker rises over it.
    let bounce = -((stride - on_ground / 2.0) * 2.0 * TAU).cos() * mix(-0.8, 3.0, hurry);
    let swing = ((stride - on_ground / 2.0) * TAU + PI / 2.0).cos();
    let arm_swing = mix(0.35, 1.05, hurry);
    let elbow = mix(0.3, 1.5, hurry);

    Pose {
        hip: vec2(0.0, mix(28.6, 27.5, hurry) + bounce),
        lean: mix(0.05, 0.3, hurry),
        nod: -0.1 * hurry,
        look: 1.0,
        near_foot: foot(stride),
        far_foot: foot(stride + 0.5),
        near_arm: Arm {
            shoulder: swing * arm_swing,
            elbow: elbow + 0.3 * swing,
        },
        far_arm: Arm {
            shoulder: -swing * arm_swing,
            elbow: elbow - 0.3 * swing,
        },
        ..Pose::default()
    }
}

/// Anticipation: he sinks and swings his arms back before he jumps.
fn winding_up(progress: f32) -> Pose {
    let crouch = Pose {
        hip: vec2(-4.0, 17.0),
        lean: 0.65,
        nod: -0.35,
        look: 1.0,
        near_foot: vec2(3.5, 0.0),
        far_foot: vec2(-4.5, 0.0),
        near_arm: Arm {
            shoulder: -1.3,
            elbow: 0.2,
        },
        far_arm: Arm {
            shoulder: -1.0,
            elbow: 0.2,
        },
        ..Pose::default()
    };
    Pose::between(standing(), crouch, smooth(progress))
}

fn flying(fall_speed: f32, progress: f32, flip: bool) -> Pose {
    let rising = Pose {
        hip: vec2(0.0, 30.0),
        lean: 0.2,
        nod: -0.2,
        look: 1.0,
        near_foot: vec2(9.0, 13.0),
        far_foot: vec2(-11.0, 3.0),
        near_arm: Arm {
            shoulder: -0.9,
            elbow: 0.7,
        },
        far_arm: Arm {
            shoulder: 2.3,
            elbow: 0.3,
        },
        ..Pose::default()
    };
    // Small circles with the arms keep his balance on the way down.
    let wobble = (progress * 14.0).sin() * 0.25;
    let falling = Pose {
        hip: vec2(-1.0, 28.0),
        lean: 0.1,
        nod: 0.25,
        look: 1.0,
        near_foot: vec2(7.0, 1.5),
        far_foot: vec2(-3.0, 4.0),
        near_arm: Arm {
            shoulder: -1.7 + wobble,
            elbow: -0.2,
        },
        far_arm: Arm {
            shoulder: 1.8 + wobble,
            elbow: 0.3,
        },
        ..Pose::default()
    };
    let pose = Pose::between(rising, falling, smooth((fall_speed + 220.0) / 440.0));
    if !flip {
        return pose;
    }
    // Tuck in the middle of the flight and open up again to land.
    let tuck = smooth((progress * PI).sin() * 1.6);
    let mut pose = Pose::between(pose, tucked(), tuck);
    pose.spin = TAU * smooth(progress * 1.12 - 0.06);
    pose
}

/// Curled up into a ball: chin down, knees to his chest.
fn tucked() -> Pose {
    Pose {
        hip: vec2(-8.0, 13.0),
        lean: 0.85,
        nod: 2.1,
        look: 1.0,
        near_foot: vec2(8.0, 7.0),
        far_foot: vec2(4.0, 6.0),
        near_arm: Arm {
            shoulder: 0.1,
            elbow: 0.6,
        },
        far_arm: Arm {
            shoulder: 0.3,
            elbow: 0.6,
        },
        ..Pose::default()
    }
}

fn rolling(progress: f32) -> Pose {
    Pose {
        spin: TAU * progress.min(1.0),
        ..tucked()
    }
}

/// The harder he lands, the deeper he sinks before he straightens up.
fn landing(depth: f32, progress: f32) -> Pose {
    let squash = Pose {
        hip: vec2(-3.0, 15.0),
        lean: 0.6,
        nod: 0.1,
        look: 1.0,
        near_foot: vec2(6.0, 0.0),
        far_foot: vec2(-5.0, 0.0),
        near_arm: Arm {
            shoulder: 0.9,
            elbow: 0.3,
        },
        far_arm: Arm {
            shoulder: 0.5,
            elbow: 0.4,
        },
        ..Pose::default()
    };
    // Down fast, up slowly.
    let sink = if progress < 0.25 {
        smooth(progress / 0.25)
    } else {
        1.0 - smooth((progress - 0.25) / 0.75)
    };
    Pose::between(standing(), squash, sink * depth)
}

fn acting(gesture: Gesture, time: f32, seconds: f32) -> Pose {
    // Rises at the start and falls at the end, for gestures that come and go.
    let presence = smooth(time / 0.45) * smooth((seconds - time) / 0.4);
    let stand = standing();

    match gesture {
        Gesture::LookAround => {
            // Two rhythms that never line up, squeezed so that he looks, then holds.
            let wander = (time * 1.9).sin() + (time * 3.1 + 1.0).sin() * 0.5;
            let look = (wander * 3.0).clamp(-1.0, 1.0);
            let glance = Pose {
                look,
                nod: 0.12 * (time * 1.3).sin() - 0.08,
                lean: stand.lean + 0.06 * look,
                hip: stand.hip + vec2(0.8 * look, 0.0),
                ..stand
            };
            Pose::between(stand, glance, presence)
        }
        Gesture::PeekDown => {
            let peek = Pose {
                hip: vec2(-5.0, 26.0),
                lean: 0.75 + 0.06 * (time * 2.3).sin(),
                nod: 0.55,
                near_arm: Arm {
                    shoulder: -0.7,
                    elbow: 0.1,
                },
                far_arm: Arm {
                    shoulder: -0.4,
                    elbow: 0.1,
                },
                ..stand
            };
            Pose::between(stand, peek, presence)
        }
        Gesture::Stretch => {
            let stretch = Pose {
                hip: vec2(1.5, 29.7),
                lean: -0.16 + 0.05 * (time * 2.0).sin(),
                nod: -0.35,
                near_arm: Arm {
                    shoulder: 2.9,
                    elbow: 0.25,
                },
                far_arm: Arm {
                    shoulder: 3.1,
                    elbow: 0.3,
                },
                ..stand
            };
            Pose::between(stand, stretch, presence)
        }
        Gesture::TapFoot => {
            let tap = (time * 15.0).sin().max(0.0) * 3.5;
            let impatient = Pose {
                hip: vec2(-1.5, 28.3),
                lean: -0.05,
                near_foot: vec2(7.0, tap),
                // Hands on his hips.
                near_arm: Arm {
                    shoulder: -0.75,
                    elbow: 1.5,
                },
                far_arm: Arm {
                    shoulder: -0.55,
                    elbow: 1.4,
                },
                nod: 0.1 * (time * 1.7).sin(),
                ..stand
            };
            Pose::between(stand, impatient, presence)
        }
        Gesture::CatchBreath => {
            let bent = Pose {
                hip: vec2(-6.0, 25.5),
                lean: 0.95,
                nod: 0.15,
                near_foot: vec2(4.0, 0.0),
                far_foot: vec2(-2.0, 0.0),
                near_arm: Arm {
                    shoulder: -0.2,
                    elbow: 0.1,
                },
                far_arm: Arm {
                    shoulder: -0.05,
                    elbow: 0.1,
                },
                ..stand
            };
            Pose::between(stand, bent, presence)
        }
        Gesture::Sit => Pose {
            hip: vec2(-6.0, 4.0),
            lean: -0.3,
            nod: 0.08 * (time * 0.8).sin(),
            look: (1.4 * (time * 0.5).sin() + 0.8).clamp(-0.6, 1.0),
            near_foot: vec2(16.0, 0.0),
            far_foot: vec2(11.0, 0.0),
            near_arm: Arm {
                shoulder: -0.75,
                elbow: 0.1,
            },
            far_arm: Arm {
                shoulder: 0.9,
                elbow: 0.3,
            },
            ..Pose::default()
        },
        Gesture::SitOnEdge => Pose {
            hip: vec2(-4.0, 3.5),
            lean: 0.08 + 0.04 * (time * 0.9).sin(),
            nod: 0.15 + 0.12 * (time * 0.6).sin(),
            look: (1.5 * (time * 0.45).sin() + 1.0).clamp(-0.4, 1.0),
            // His legs hang below the edge and swing, each in its own time.
            near_foot: vec2(11.0 + 4.0 * (time * 2.6).sin(), -13.0),
            far_foot: vec2(11.0 + 3.5 * (time * 2.2 + 2.0).sin(), -13.5),
            near_arm: Arm {
                shoulder: -0.35,
                elbow: 0.15,
            },
            far_arm: Arm {
                shoulder: 0.35,
                elbow: 0.15,
            },
            ..Pose::default()
        },
        Gesture::Nap => {
            // His head sinks slowly, then jerks up a little, and sinks again.
            let drowsy = (time / 4.3).fract().powf(0.6);
            Pose {
                hip: vec2(-6.0, 4.0),
                lean: 0.45,
                nod: 0.3 + 0.45 * drowsy * smooth(time / 2.0),
                look: 1.0,
                near_foot: vec2(8.0, 0.0),
                far_foot: vec2(5.0, 0.0),
                near_arm: Arm {
                    shoulder: 0.8,
                    elbow: 0.5,
                },
                far_arm: Arm {
                    shoulder: 0.9,
                    elbow: 0.5,
                },
                ..Pose::default()
            }
        }
    }
}

/// Finds the knee between a hip and a foot. If the foot is too far away, the leg
/// is stretched straight and the foot comes along.
fn bend_leg(hip: Vec2, foot: Vec2) -> (Vec2, Vec2) {
    let leg = foot - hip;
    let distance = leg.length().clamp(1.0, 2.0 * HALF_LEG - 0.2);
    let direction = leg.normalized();
    let half = distance / 2.0;
    // Pythagoras: the thigh is the long side, half the distance is the bottom side.
    let knee_out = (HALF_LEG * HALF_LEG - half * half).sqrt();
    let forwards = vec2(-direction.y, direction.x);
    (
        hip + direction * half + forwards * knee_out,
        hip + direction * distance,
    )
}

/// A direction pointing up, tipped forwards by an angle.
fn upwards(lean: f32) -> Vec2 {
    vec2(lean.sin(), lean.cos())
}

fn rotate_forwards(point: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    vec2(point.x * cos + point.y * sin, point.y * cos - point.x * sin)
}

fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Goes from 0.0 to 1.0 with a gentle start and end.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
