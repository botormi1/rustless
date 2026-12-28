//! Run's scarf: a short chain of points that trails behind him.
//! Nobody animates it. It only follows his neck and falls, which shows his speed.

use eframe::egui::{Pos2, Vec2, vec2};

const LINKS: usize = 10;
const LINK_LENGTH: f32 = 5.4;
/// The part of its movement that cloth keeps from one time step to the next.
const AIR_DRAG: f32 = 0.9;

pub struct Scarf {
    pub points: Vec<Pos2>,
    before: Vec<Pos2>,
    time: f32,
}

impl Scarf {
    pub fn new(neck: Pos2) -> Self {
        Self {
            points: vec![neck; LINKS],
            before: vec![neck; LINKS],
            time: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32, neck: Pos2, floor: f32) {
        self.time += dt;
        for i in 1..LINKS {
            // The distance moved since last time is the speed, so no speed is stored.
            let movement = (self.points[i] - self.before[i]) * AIR_DRAG;
            let flutter = (self.time * 9.0 - i as f32 * 0.9).sin() * movement.length() * 60.0;
            self.before[i] = self.points[i];
            self.points[i] += movement + vec2(0.0, 700.0 + flutter) * dt * dt;
        }

        // Pull every link back to its proper length, starting at the neck.
        self.points[0] = neck;
        for i in 1..LINKS {
            let link: Vec2 = self.points[i] - self.points[i - 1];
            // Cloth can only be pulled, never pushed, so a short link stays as it is.
            if link.length() > LINK_LENGTH {
                self.points[i] = self.points[i - 1] + link.normalized() * LINK_LENGTH;
            }
            // When a floor appears under the scarf, it is pulled up onto it bit by bit.
            let below = (self.points[i].y - (floor - 1.5)).clamp(0.0, 2.0);
            self.points[i].y -= below;
        }
    }

    #[cfg(test)]
    pub fn longest_link(&self) -> f32 {
        let lengths = self.points.windows(2).map(|pair| pair[0].distance(pair[1]));
        lengths.fold(0.0, f32::max)
    }
}
