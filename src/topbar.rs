//! The small icon in the top bar of the screen, and its menu.
//!
//! From here you can choose how long Run waits before he comes out, or send him home.

use crate::eyes;
use crate::start::{Settings, ask_about_eyes, is_app};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// How long nobody may touch the computer before he comes out, in seconds. With no wait
/// at all he never hides, so he can be filmed.
const WAITS: [(&str, f32); 5] = [
    ("After 3 seconds (for testing)", 3.0),
    ("After 1 minute", 60.0),
    ("After 2 minutes", 120.0),
    ("After 5 minutes", 300.0),
    ("Always, even while you work", 0.0),
];

/// The icon is a square with this many dots on each side.
const ICON_SIZE: u32 = 44;

pub struct TopBar {
    /// The icon disappears when this is dropped, so keep it for as long as he lives.
    _icon: TrayIcon,
    choices: Vec<CheckMenuItem>,
    quit: MenuItem,
    look: CheckMenuItem,
    pub settings: Settings,
    /// Can he look at the screen now, or only ask where the windows are?
    pub eyes_open: bool,
}

impl TopBar {
    pub fn new() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let settings = Settings::load().unwrap_or_else(|| {
            // His very first time here.
            let settings = Settings {
                wait: WAITS[0].1,
                eyes: is_app() && ask_about_eyes(),
            };
            // From Terminal he hasn't asked yet, so the app still has to.
            if is_app() {
                settings.save();
            }
            if settings.eyes {
                eyes::ask_to_look();
            }
            settings
        });
        let eyes_open = is_app() && settings.eyes && eyes::may_look();

        let menu = Menu::new();
        menu.append(&MenuItem::new("Run comes out", false, None))?;
        let mut choices = vec![];
        for (text, wait) in WAITS {
            let choice = CheckMenuItem::new(text, true, wait == settings.wait, None);
            menu.append(&choice)?;
            choices.push(choice);
        }
        let text = if is_app() {
            "Climb on text and icons too"
        } else {
            "Climb on text and icons too (only in Rustless.app)"
        };
        let look = CheckMenuItem::new(text, is_app(), eyes_open, None);
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&look)?;
        let quit = MenuItem::new("Quit Rustless", true, None);
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit)?;

        // A template icon turns black or white by itself, to suit the top bar.
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(Icon::from_rgba(draw_icon(), ICON_SIZE, ICON_SIZE)?)
            .with_tooltip("Run")
            .build()?;
        Ok(Self {
            _icon: icon,
            choices,
            quit,
            look,
            settings,
            eyes_open,
        })
    }

    /// Does what was clicked in the menu. Returns true when it is time to quit.
    pub fn handle_clicks(&mut self) -> bool {
        while let Ok(click) = MenuEvent::receiver().try_recv() {
            if click.id == *self.quit.id() {
                return true;
            }
            if click.id == *self.look.id() {
                // macOS only asks for permission after a click like this one.
                self.settings.eyes = !self.eyes_open;
                self.eyes_open = self.settings.eyes && eyes::ask_to_look();
            }
            let chosen = self.choices.iter().position(|c| *c.id() == click.id);
            if let Some(chosen) = chosen {
                self.settings.wait = WAITS[chosen].1;
                for (i, choice) in self.choices.iter().enumerate() {
                    choice.set_checked(i == chosen);
                }
            }
            self.look.set_checked(self.eyes_open);
            // Without a file, the app knows that it still has to ask about his eyes.
            if is_app() || Settings::load().is_some() {
                self.settings.save();
            }
        }
        false
    }
}

/// A tiny running figure: a head, and lines for his body, arms, legs and scarf.
/// Every dot has four numbers: red, green, blue, and how solid it is.
fn draw_icon() -> Vec<u8> {
    let head = (28.0, 9.0);
    let lines = [
        // Body.
        ((25.0, 16.0), (21.0, 26.0)),
        // The arm in front and the arm behind.
        ((25.0, 17.0), (31.0, 22.0)),
        ((31.0, 22.0), (36.0, 18.0)),
        ((25.0, 17.0), (17.0, 19.0)),
        ((17.0, 19.0), (14.0, 25.0)),
        // The leg in front and the leg behind.
        ((21.0, 26.0), (29.0, 30.0)),
        ((29.0, 30.0), (27.0, 39.0)),
        ((21.0, 26.0), (17.0, 34.0)),
        ((17.0, 34.0), (8.0, 35.0)),
        // Scarf.
        ((24.0, 14.0), (15.0, 11.0)),
        ((15.0, 11.0), (6.0, 14.0)),
    ];

    let mut dots = vec![];
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dot = (x as f32 + 0.5, y as f32 + 0.5);
            // How far is this dot from the nearest bit of ink?
            let mut gap = distance(dot, head, head) - 6.0;
            for (start, end) in lines {
                gap = gap.min(distance(dot, start, end) - 2.0);
            }
            let solid = (0.5 - gap).clamp(0.0, 1.0);
            dots.extend([0, 0, 0, (solid * 255.0) as u8]);
        }
    }
    dots
}

/// The distance from a point to the nearest place on a line.
fn distance(point: (f32, f32), start: (f32, f32), end: (f32, f32)) -> f32 {
    let (px, py) = (point.0 - start.0, point.1 - start.1);
    let (lx, ly) = (end.0 - start.0, end.1 - start.1);
    let length = (lx * lx + ly * ly).max(0.01);
    let along = ((px * lx + py * ly) / length).clamp(0.0, 1.0);
    (px - lx * along).hypot(py - ly * along)
}
