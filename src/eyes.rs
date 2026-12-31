//! Run's eyes. This is the only file that ever gets a picture of the screen.
//!
//! What happens here, every time he looks:
//! 1. macOS makes a picture of the open windows and the desktop icons, in memory.
//! 2. The picture becomes a rough map. All that the map knows about a whole patch of
//!    12 by 4 dots is one yes or no: is there something here?
//! 3. He also follows straight edges, like the side of a box or the line between two
//!    panels. An edge only counts when it is much longer than a letter is wide.
//! 4. The picture is thrown away before `look` returns.
//!
//! Only the places of ledges leave this file. Nothing is ever saved, logged or sent, and
//! `Picture` and `RoughMap` are private, so no other file can get hold of them.

use eframe::egui::{Pos2, Rangef, Rect, pos2};

/// One patch of the map, in points. A letter is about as big, so a line of text becomes
/// a plain bar that nobody can read.
const PATCH_WIDTH: usize = 12;
const PATCH_HEIGHT: usize = 4;
/// How much brighter than its darkest dot a patch has to be to count as something.
const CONTRAST: u8 = 40;
/// The spaces between words, in patches. He runs across those.
const SPACE: usize = 2;
/// Anything shorter is too small to stand on, also in patches.
const SHORTEST: usize = 3;

/// The shortest straight edge that counts, in points. No letter is anywhere near as long.
const SHORTEST_EDGE: usize = 60;
/// How much brighter or darker the other side of an edge has to be. In dark windows a box
/// is only a tiny bit brighter than what is around it.
const FAINTEST_EDGE: i16 = 3;

/// A picture that is only borrowed, and only for as long as it takes to make the map.
struct Picture<'a> {
    width: usize,
    height: usize,
    bytes_per_row: usize,
    /// Four numbers for every dot: blue, green, red, and how solid it is.
    dots: &'a [u8],
}

impl Picture<'_> {
    /// How bright and how solid every dot in a row is, in one number for each.
    fn row(&self, y: usize) -> impl Iterator<Item = i16> {
        let start = y * self.bytes_per_row;
        let dots = self.dots[start..start + self.width * 4].as_chunks::<4>().0;
        dots.iter().map(|dot| {
            let [blue, green, red, solid] = dot.map(i16::from);
            (blue + 2 * green + red) / 4 + solid
        })
    }

    /// Follows all straight edges, first those that lie flat and then those that stand.
    fn edges(&self) -> (Vec<Rect>, Vec<Rect>) {
        let (mut flat, mut upright) = (vec![], vec![]);
        let mut above: Vec<i16> = vec![];
        let mut standing = vec![Edge::default(); self.width];
        for y in 0..self.height {
            let row: Vec<i16> = self.row(y).collect();
            let mut lying = Edge::default();
            for x in 0..self.width {
                let down = above.get(x).map_or(0, |above| row[x] - above);
                if let Some(start) = lying.follow(down, x) {
                    flat.push(Rect::from_min_max(point(start, y), point(x, y)));
                }
                let across = if x > 0 { row[x] - row[x - 1] } else { 0 };
                if let Some(start) = standing[x].follow(across, y) {
                    upright.push(Rect::from_min_max(point(x, start), point(x, y)));
                }
            }
            if let Some(start) = lying.follow(0, self.width) {
                flat.push(Rect::from_min_max(point(start, y), point(self.width, y)));
            }
            above = row;
        }
        for (x, edge) in standing.iter_mut().enumerate() {
            if let Some(start) = edge.follow(0, self.height) {
                upright.push(Rect::from_min_max(point(x, start), point(x, self.height)));
            }
        }
        (flat, upright)
    }
}

fn point(x: usize, y: usize) -> Pos2 {
    pos2(x as f32, y as f32)
}

/// A straight edge while he follows it.
#[derive(Clone, Default)]
struct Edge {
    start: usize,
    /// 1 when it gets brighter there, -1 when it gets darker, and 0 without any edge.
    kind: i16,
}

impl Edge {
    /// Takes one more dot. When an edge ends here and was long enough, this returns where
    /// it began.
    fn follow(&mut self, change: i16, at: usize) -> Option<usize> {
        let kind = if change.abs() >= FAINTEST_EDGE {
            change.signum()
        } else {
            0
        };
        if kind == self.kind {
            return None;
        }
        let ended = std::mem::replace(self, Edge { start: at, kind });
        (ended.kind != 0 && at - ended.start >= SHORTEST_EDGE).then_some(ended.start)
    }
}

struct RoughMap {
    columns: usize,
    rows: usize,
    is_something: Vec<bool>,
}

impl RoughMap {
    fn of(picture: &Picture) -> Self {
        let columns = picture.width / PATCH_WIDTH;
        let rows = picture.height / PATCH_HEIGHT;
        let mut is_something = vec![];
        for row in 0..rows {
            for column in 0..columns {
                let (mut darkest, mut brightest) = (u8::MAX, 0);
                for y in row * PATCH_HEIGHT..(row + 1) * PATCH_HEIGHT {
                    let start = y * picture.bytes_per_row + column * PATCH_WIDTH * 4;
                    let dots = &picture.dots[start..start + PATCH_WIDTH * 4];
                    for dot in dots.as_chunks::<4>().0 {
                        // Half of it is how bright the dot is, and half how solid.
                        let light = dot[0] / 8 + dot[1] / 4 + dot[2] / 8 + dot[3] / 2;
                        darkest = darkest.min(light);
                        brightest = brightest.max(light);
                    }
                }
                is_something.push(brightest - darkest > CONTRAST / 2);
            }
        }
        Self {
            columns,
            rows,
            is_something,
        }
    }

    fn at(&self, column: usize, row: usize) -> bool {
        self.is_something[row * self.columns + column]
    }

    /// Small letters start lower than tall ones. This goes on to both sides for as long as
    /// something starts within the height of a letter, so that he gets the whole line.
    fn whole_line(&self, mut start: usize, mut end: usize, row: usize) -> (usize, usize) {
        let rows = row..(row + 3).min(self.rows);
        let is_here = |c: usize| c < self.columns && rows.clone().any(|row| self.at(c, row));
        // Two patches side by side, because a single one can be the side of a window.
        let goes_on = |c: usize| is_here(c) && is_here(c + 1);
        while let Some(next) = (end..=end + SPACE).find(|c| goes_on(*c)) {
            end = next + 2;
        }
        while let Some(next) = (2..=SPACE + 2)
            .filter_map(|gap| start.checked_sub(gap))
            .find(|c| goes_on(*c))
        {
            start = next;
        }
        (start, end)
    }

    /// Finds the upper edges of things: something, with mostly nothing right above it.
    fn ledges(&self) -> Vec<Rect> {
        let mut ledges = vec![];
        for row in 1..self.rows {
            let mut column = 0;
            while column < self.columns {
                if !self.at(column, row) {
                    column += 1;
                    continue;
                }
                // Follow it to the right, over the spaces between words.
                let start = column;
                let mut end = column + 1;
                while column < self.columns && column <= end + SPACE {
                    if self.at(column, row) {
                        end = column + 1;
                    }
                    column += 1;
                }
                // A lone patch at either end is the side of a window and not a word.
                let is_here = |c: usize| c < self.columns && self.at(c, row);
                let is_lone = |c: usize| !is_here(c + 1) && !(c > 0 && is_here(c - 1));
                let start = (start..end).find(|c| is_here(*c) && !is_lone(*c));
                let end = (0..end).rev().find(|c| is_here(*c) && !is_lone(*c));
                let (Some(start), Some(end)) = (start, end.map(|c| c + 1)) else {
                    continue;
                };
                let (start, end) = self.whole_line(start, end, row);
                let covered = (start..end).filter(|c| self.at(*c, row - 1)).count();
                if end >= start + SHORTEST && covered * 2 < end - start {
                    ledges.push(Rect::from_min_max(
                        pos2((start * PATCH_WIDTH) as f32, (row * PATCH_HEIGHT) as f32),
                        pos2(
                            (end * PATCH_WIDTH) as f32,
                            ((row + 1) * PATCH_HEIGHT) as f32,
                        ),
                    ));
                }
            }
        }
        ledges
    }
}

/// Is he allowed to look? This only asks macOS and never shows a question.
#[cfg(target_os = "macos")]
pub fn may_look() -> bool {
    core_graphics::access::ScreenCaptureAccess.preflight()
}

/// Lets macOS ask you whether he may look. It only does that the first time.
#[cfg(target_os = "macos")]
pub fn ask_to_look() -> bool {
    core_graphics::access::ScreenCaptureAccess.request()
}

/// What he remembers after a look: only places, in points.
#[derive(Clone, Default)]
pub struct Sight {
    /// Where things begin that he can stand on.
    pub things: Vec<Rect>,
    /// Straight lines that stand upright: the sides of boxes, and lines between panels.
    pub sides: Vec<Rect>,
    /// The left and the right end of the Dock.
    pub dock_sides: Option<Rangef>,
}

/// Looks at the screen once. The numbers are those of the windows to look at.
#[cfg(target_os = "macos")]
pub fn look(windows: &[u32], dock: Option<u32>) -> Sight {
    let dock: Vec<u32> = dock.into_iter().collect();
    let sight = with_picture(windows, see).unwrap_or_default();
    let dock_sides = with_picture(&dock, find_sides).flatten();
    Sight {
        dock_sides,
        ..sight
    }
}

/// Boxes and lines first, because they are the best to climb on, and then text and icons.
fn see(picture: &Picture) -> Sight {
    let (mut things, sides) = picture.edges();
    things.extend(join_lines(RoughMap::of(picture).ledges()));
    Sight {
        things,
        sides,
        dock_sides: None,
    }
}

/// Tall letters start a little higher than small ones, so a line of text comes in bits.
/// This puts them together again.
fn join_lines(bits: Vec<Rect>) -> Vec<Rect> {
    let mut lines: Vec<Rect> = vec![];
    for bit in bits {
        let is_near = |line: &&mut Rect| {
            bit.top() - line.top() < 2.5 * PATCH_HEIGHT as f32
                && bit.left() - line.right() < 4.0 * PATCH_WIDTH as f32
                && line.left() - bit.right() < 4.0 * PATCH_WIDTH as f32
        };
        // They come from top to bottom, so only the last few can be near.
        match lines.iter_mut().rev().take(40).find(is_near) {
            Some(line) => {
                line.min.x = line.min.x.min(bit.min.x);
                line.max.x = line.max.x.max(bit.max.x);
            }
            None => lines.push(bit),
        }
    }
    lines
}

/// Looks at a made-up screen, for tests.
#[cfg(test)]
pub fn look_at(dots: &[u8], width: usize) -> Sight {
    see(&Picture {
        width,
        height: dots.len() / width / 4,
        bytes_per_row: width * 4,
        dots,
    })
}

/// The first and the last solid dot, in a row through the middle of the Dock.
fn find_sides(picture: &Picture) -> Option<Rangef> {
    let start = picture.height.checked_sub(30)? * picture.bytes_per_row;
    let row = &picture.dots[start..start + picture.width * 4];
    let is_solid = |x: &usize| row[x * 4 + 3] > 60;
    let left = (0..picture.width).find(is_solid)?;
    let right = (0..picture.width).rev().find(is_solid)?;
    Some(Rangef::new(left as f32, right as f32 + 1.0))
}

/// Takes a picture, lets `find` use it, and throws it away.
#[cfg(target_os = "macos")]
fn with_picture<T>(windows: &[u32], find: impl Fn(&Picture) -> T) -> Option<T> {
    use core_foundation::array::CFArray;
    use core_graphics::display::CGDisplay;
    use core_graphics::window::kCGWindowImageNominalResolution as ONE_DOT_PER_POINT;

    if windows.is_empty() || !may_look() {
        return None;
    }
    // macOS wants the numbers in the place where a list normally has pointers.
    let numbers: Vec<_> = windows.iter().map(|n| *n as usize as *const _).collect();
    let numbers = CFArray::<*const std::ffi::c_void>::from_copyable(&numbers);
    let screen = CGDisplay::main().bounds();
    let image = CGDisplay::screenshot_from_windows(screen, numbers, ONE_DOT_PER_POINT)?;
    if image.bits_per_pixel() != 32 {
        return None;
    }
    let dots = image.data();
    let picture = Picture {
        width: image.width(),
        height: image.height(),
        bytes_per_row: image.bytes_per_row(),
        dots: dots.bytes(),
    };
    Some(find(&picture))
    // `image` and `dots` end here, and the picture is gone.
}

#[cfg(not(target_os = "macos"))]
pub fn may_look() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn ask_to_look() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn look(_windows: &[u32], _dock: Option<u32>) -> Sight {
    Sight::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 360;
    const HEIGHT: usize = 120;

    /// Very simple letters, five dots wide and seven high, drawn as rows of bits.
    fn letter(letter: char) -> [u8; 7] {
        match letter {
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'H' => [17, 17, 17, 31, 17, 17, 17],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'O' => [14, 17, 17, 17, 17, 17, 14],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'T' => [31, 4, 4, 4, 4, 4, 4],
            _ => [0; 7],
        }
    }

    /// A made-up screen with one line of text, in letters of about 7 by 9 points.
    fn screen_with(text: &str) -> Vec<u8> {
        let mut dots = [30, 30, 30, 255].repeat(WIDTH * HEIGHT);
        for (i, sign) in text.chars().enumerate() {
            for (y, bits) in letter(sign).iter().enumerate() {
                for x in 0..5 {
                    if bits >> (4 - x) & 1 == 1 {
                        let place = ((40 + y) * WIDTH + 24 + i * 6 + x) * 4;
                        dots[place..place + 3].fill(230);
                    }
                }
            }
        }
        dots
    }

    fn map_of(dots: &[u8]) -> RoughMap {
        RoughMap::of(&Picture {
            width: WIDTH,
            height: HEIGHT,
            bytes_per_row: WIDTH * 4,
            dots,
        })
    }

    #[test]
    fn a_line_of_text_is_a_ledge() {
        let ledges = map_of(&screen_with("HELLO LOTTE HAS A HAT")).ledges();
        assert_eq!(ledges.len(), 1);
        assert_eq!(ledges[0].top(), 40.0);
        assert_eq!(ledges[0].left(), 24.0);
        assert_eq!(ledges[0].right(), 24.0 + 21.0 * 6.0 + 6.0);
    }

    /// Different words of the same length look exactly the same to him.
    #[test]
    fn he_cannot_read() {
        let one = map_of(&screen_with("HELLO LOTTE"));
        for text in ["STATE HOTEL", "LEASE TOAST", "SHALL ELATE"] {
            assert!(one.is_something == map_of(&screen_with(text)).is_something);
        }
    }

    /// The map can't hold more than one yes or no for each patch of 48 dots.
    #[test]
    fn the_map_is_rough() {
        let map = map_of(&screen_with("HELLO"));
        assert_eq!(map.is_something.len(), WIDTH * HEIGHT / 48);
    }

    /// A box that is only a tiny bit brighter than the dark window around it.
    #[test]
    fn he_finds_a_faint_box() {
        let mut dots = [25, 25, 25, 255].repeat(WIDTH * HEIGHT);
        for y in 30..100 {
            for x in 50..250 {
                dots[(y * WIDTH + x) * 4..][..3].fill(29);
            }
        }
        let sight = look_at(&dots, WIDTH);
        let line =
            |x1: f32, y1: f32, x2: f32, y2: f32| Rect::from_min_max(pos2(x1, y1), pos2(x2, y2));
        assert_eq!(
            sight.things,
            [
                line(50.0, 30.0, 250.0, 30.0),
                line(50.0, 100.0, 250.0, 100.0)
            ]
        );
        assert_eq!(
            sight.sides,
            [
                line(50.0, 30.0, 50.0, 100.0),
                line(250.0, 30.0, 250.0, 100.0)
            ]
        );
    }

    /// The finer look must not tell him anything about letters.
    #[test]
    fn letters_have_no_long_edges() {
        for text in ["HELLO LOTTE HAS A HAT", "EEEEEEEEEEEEEEEEEEEEEE"] {
            let dots = screen_with(text);
            assert_eq!(look_at(&dots, WIDTH).sides, []);
            let lines = join_lines(map_of(&dots).ledges());
            assert_eq!(look_at(&dots, WIDTH).things, lines);
        }
    }

    #[test]
    fn an_empty_screen_has_no_ledges() {
        assert!(map_of(&screen_with("")).ledges().is_empty());
    }

    /// Nobody else takes pictures, and here nobody saves, prints or sends them.
    #[test]
    fn pictures_stay_in_this_file() {
        for file in std::fs::read_dir("src").unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            let code = code.split("#[cfg(test)]").next().unwrap();
            let forbidden: &[&str] = if path.ends_with("eyes.rs") {
                &["std::fs", "std::net", "std::process", "print", "unsafe"]
            } else {
                &["screenshot", "CGDisplay", "ScreenCaptureAccess", "std::net"]
            };
            for word in forbidden {
                assert!(!code.contains(word), "{word} in {path:?}");
            }
        }
    }
}
