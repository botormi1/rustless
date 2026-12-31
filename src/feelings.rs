//! What Run feels, and why.
//!
//! Something happens to him, that causes a feeling, and the feeling changes how he moves
//! and what he chooses. Nothing in here is decided by dice.

/// Why he makes a gesture. Every gesture needs one, so he can't do anything for no reason.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reason {
    /// He fell on his nose and hopes that nobody saw it.
    Fell,
    /// He is showing you how easy this is.
    ShowingOff,
    /// It worked at last, after he had failed.
    AtLast,
    /// That was nearly a fall.
    NearlyFell,
    /// He stopped right before a jump.
    LostHisNerve,
    /// It is a long way down.
    DeepDrop,
    /// He has been climbing for a long time.
    LongHaul,
    Tired,
    Late,
    /// The flag has moved, and he looks for it.
    WhereIsIt,
    /// The window under him has moved.
    GroundMoved,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Pride,
    Embarrassed,
    /// In a hurry, and thinking of nothing else.
    Worried,
    Cross,
    Startled,
    LetDown,
}

#[derive(Clone, Copy)]
struct Feeling {
    kind: Kind,
    /// From 0.0 (gone) to 1.0 (nothing else matters).
    strength: f32,
}

pub struct Feelings {
    felt: Vec<Feeling>,
    /// How much he thinks of himself, from 0.0 to 1.0. Success feeds it, and a fall
    /// brings it down. Too much of it makes him careless.
    pub ego: f32,
    /// Where his ego settles when nothing happens.
    usual_ego: f32,
    /// Always rises, from 0.0 to 1.0 in about a minute and a half.
    pub late: f32,
}

/// Below this a feeling no longer shows.
const NOTICEABLE: f32 = 0.15;
/// Above this he can't resist showing off.
pub const VAIN: f32 = 0.7;

impl Feelings {
    pub fn new(style: f32) -> Self {
        let usual_ego = 0.35 + 0.5 * style;
        Self {
            felt: vec![],
            ego: usual_ego,
            usual_ego,
            late: 0.3,
        }
    }

    pub fn add(&mut self, kind: Kind, strength: f32) {
        // Pride and shame drive each other out.
        let is_sad = |kind| matches!(kind, Kind::Embarrassed | Kind::LetDown | Kind::Cross);
        self.felt.retain(|old| {
            let opposite = match kind {
                Kind::Pride => is_sad(old.kind),
                _ => is_sad(kind) && old.kind == Kind::Pride,
            };
            old.kind != kind && !opposite
        });
        self.felt.push(Feeling { kind, strength });
    }

    pub fn change_ego(&mut self, by: f32) {
        self.ego = (self.ego + by).clamp(0.0, 1.0);
    }

    /// The strongest feeling is the one that shows.
    pub fn leading(&self) -> Option<Kind> {
        let strong = self.felt.iter().filter(|f| f.strength > NOTICEABLE);
        let strongest = strong.max_by(|a, b| a.strength.total_cmp(&b.strength));
        strongest.map(|feeling| feeling.kind)
    }

    /// Every feeling fades, and his ego settles again.
    pub fn fade(&mut self, dt: f32) {
        for feeling in &mut self.felt {
            let per_second = match feeling.kind {
                Kind::Startled => 0.4,
                Kind::Pride | Kind::Worried => 0.05,
                _ => 0.07,
            };
            feeling.strength -= per_second * dt;
        }
        self.felt.retain(|feeling| feeling.strength > 0.0);
        self.late = (self.late + dt / 90.0).min(1.0);
        self.ego += (self.usual_ego - self.ego) * (0.015 * dt);
    }

    /// How much he feels like playing. Nobody does a cartwheel while he is ashamed.
    pub fn playful(&self) -> f32 {
        match self.leading() {
            None | Some(Kind::Pride) => self.ego,
            _ => 0.0,
        }
    }
}
