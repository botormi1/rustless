//! Recorded moves: how real people move, from the motion capture library of
//! Carnegie Mellon University (mocap.cs.cmu.edu), which is free for everybody to use.
//!
//! Each file in `moves` is a short scene, seen from the side and scaled to Run's body.
//! A line is one moment. Lengths are in tenths of a unit and angles in hundredths.

use crate::pose::{Pose, arm_from_shoulder};
use eframe::egui::{Vec2, vec2};
use std::sync::LazyLock;

const FRAMES_PER_SECOND: f32 = 30.0;

/// A move that was once made by a person.
pub struct Recording {
    frames: Vec<Vec<f32>>,
}

/// Reads a file from `moves` when it is needed for the first time.
macro_rules! recording {
    ($name:literal) => {
        LazyLock::new(|| Recording::read(include_str!(concat!("moves/", $name, ".txt"))))
    };
}

pub static RUN: LazyLock<Recording> = recording!("run");
pub static WALK: LazyLock<Recording> = recording!("walk");
pub static WAIT: LazyLock<Recording> = recording!("wait");
pub static WATCH: LazyLock<Recording> = recording!("watch");
pub static YAWN: LazyLock<Recording> = recording!("yawn");
pub static HAPPY: LazyLock<Recording> = recording!("happy");
pub static LAUGH: LazyLock<Recording> = recording!("laugh");
pub static WAVE: LazyLock<Recording> = recording!("wave");
pub static DANGLE: LazyLock<Recording> = recording!("dangle");
pub static CHIN: LazyLock<Recording> = recording!("chin");

impl Recording {
    fn read(text: &str) -> Self {
        let numbers = |line: &str| -> Vec<f32> {
            let words = line.split_whitespace();
            words.map(|word| word.parse().unwrap()).collect()
        };
        let lines = text.lines().filter(|line| !line.starts_with('#'));
        Self {
            frames: lines.map(numbers).collect(),
        }
    }

    /// Plays the scene, then plays it backwards, and so on. People who wait or sit
    /// go back and forth anyway, so this never shows a cut.
    pub fn at_time(&self, time: f32) -> Pose {
        let end = (self.frames.len() - 1) as f32;
        let frame = (time * FRAMES_PER_SECOND) % (2.0 * end);
        self.pose(if frame > end {
            2.0 * end - frame
        } else {
            frame
        })
    }

    /// For steps, which go round and round: 0.0 is the start and 1.0 is the start again.
    pub fn at_phase(&self, phase: f32) -> Pose {
        self.pose(phase.rem_euclid(1.0) * self.frames.len() as f32)
    }

    /// The pose at a frame, or somewhere between two frames.
    fn pose(&self, frame: f32) -> Pose {
        let before = &self.frames[frame as usize % self.frames.len()];
        let after = &self.frames[(frame as usize + 1) % self.frames.len()];
        let number = |i: usize| before[i] + (after[i] - before[i]) * frame.fract();
        let point = |i: usize| -> Vec2 { vec2(number(i), number(i + 1)) / 10.0 };
        let lean = number(2) / 100.0;
        Pose {
            hip: point(0),
            lean,
            nod: number(3) / 100.0,
            look: number(4) / 100.0,
            near_foot: point(5),
            far_foot: point(7),
            near_arm: arm_from_shoulder(point(9)),
            far_arm: arm_from_shoulder(point(11)),
            ..Pose::default()
        }
    }
}
