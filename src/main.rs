//! Rustless: a small, restless character with a life of his own.
//!
//! This file opens the window, keeps time, and lets him out only while nobody uses the
//! computer. The rest is split up like this:
//! `world` is where he lives, `mind` decides, `feelings` change his mind, `story` is what
//! happens to him, and `route` and `parkour` find his way. `run` is his body, `pose` and
//! `acting` work out how that body looks, `recorded` holds moves of real people, `rope`
//! lets him swing, and `scarf` trails behind him. `windows` finds the windows, `eyes` finds
//! what is in them, and `desktop` turns them into a world. `draw` paints it all, `topbar`
//! is the icon at the top of the screen, and `start` makes sure that there is only one Run.

mod acting;
mod desktop;
mod draw;
mod eyes;
mod feelings;
#[cfg(test)]
mod glitches;
mod mind;
mod parkour;
mod pose;
mod recorded;
mod rope;
mod route;
mod run;
mod scarf;
mod start;
mod story;
mod topbar;
mod windows;
mod world;

use desktop::Desktop;
use eframe::egui;
use run::Run;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use system_idle_time::get_idle_time;
use topbar::TopBar;
use world::World;

/// Run's life moves in equal small steps, however fast the screen is.
const TIME_STEP: f32 = 1.0 / 120.0;
/// Sixty pictures a second look smooth, and leave the computer time for other things.
const TIME_PER_PICTURE: Duration = Duration::from_micros(16_600);
/// While he is out, windows rarely move, so he looks for changes only now and then.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_secs(2);
const TIME_BETWEEN_PICTURES: Duration = Duration::from_secs(15);
/// The most he catches up on after he was hidden, in seconds.
const LONGEST_CATCH_UP: f32 = 600.0;

/// Choices from the command line.
#[derive(Clone, Copy)]
struct Options {
    style: f32,
    /// Run on the made-up busy screen instead of on the real windows.
    practice: bool,
    /// Print a line about him whenever something happens to him.
    diary: bool,
}

impl Options {
    fn new_run(self, world: &World) -> Run {
        let mut run = Run::new(world, self.style);
        run.mind.keeps_diary = self.diary;
        run
    }
}

struct App {
    top_bar: TopBar,
    options: Options,
    /// What the world was made from.
    desktop: Desktop,
    /// What his eyes saw last. Only places, never a picture.
    sight: Option<eyes::Sight>,
    last_picture: Instant,
    /// Has anybody touched the computer since then?
    was_touched: bool,
    world: World,
    /// A newer world that is still being built.
    next_world: Option<mpsc::Receiver<World>>,
    run: Run,
    is_out: bool,
    last_look: Instant,
    /// Up to here he has lived his life.
    lived_until: Instant,
    /// Real time that has passed but that Run hasn't lived through yet.
    waiting_time: f32,
}

impl App {
    fn new(size: egui::Vec2, options: Options, top_bar: TopBar) -> Self {
        let world = World::busy_screen(size);
        let run = options.new_run(&world);
        Self {
            top_bar,
            options,
            desktop: Desktop::default(),
            sight: None,
            last_picture: Instant::now(),
            was_touched: false,
            world,
            next_world: None,
            run,
            is_out: false,
            last_look: Instant::now(),
            lived_until: Instant::now(),
            waiting_time: 0.0,
        }
    }

    /// Makes the layer as big as the whole screen, with the top bar and the Dock.
    fn cover_screen(&mut self, ctx: &egui::Context) {
        let screen = ctx.input(|input| input.viewport().monitor_size);
        if let Some(screen) = screen
            && (screen - ctx.content_rect().size()).length() > 1.0
        {
            windows::go_everywhere();
            let corner = egui::ViewportCommand::OuterPosition(egui::Pos2::ZERO);
            ctx.send_viewport_cmd(corner);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(screen));
        }
    }

    /// Looks where the windows are. If anything has changed, he gets a new world.
    fn look_around(&mut self, ctx: &egui::Context, still_for: f32) {
        let since_last_look = self.last_look.elapsed().as_secs_f32();
        self.last_look = Instant::now();
        let layer = ctx.content_rect();
        let size = layer.size() / draw::SCALE;
        if size.x < 400.0 || size.y < 300.0 {
            return; // The layer hasn't got its real size yet.
        }
        if self.options.practice {
            if size != self.world.size {
                self.world = World::busy_screen(size);
                self.run = self.options.new_run(&self.world);
            }
            return;
        }

        // Everything is measured from the corner of the screen, and Run from his layer's.
        let corner = ctx.input(|input| input.viewport().inner_rect);
        let corner = corner.unwrap_or(layer).min.to_vec2();
        let to_his_units = |places: Vec<egui::Rect>| -> Vec<egui::Rect> {
            let places = places.into_iter();
            places
                .map(|place| place.translate(-corner) / draw::SCALE)
                .collect()
        };
        let found = windows::find_windows();
        let windows = to_his_units(found.places);
        // Looking is more work than asking, so he only does it when something may be new:
        // he has just come out, a window has moved, or you have touched something. And
        // while you type, the ground shouldn't change under him all the time.
        self.was_touched |= still_for < since_last_look;
        let rested = self.last_picture.elapsed() > TIME_BETWEEN_PICTURES;
        let may_be_new =
            !self.is_out || windows != self.desktop.windows || (self.was_touched && rested);
        if !self.top_bar.eyes_open() {
            self.sight = None;
        } else if may_be_new || self.sight.is_none() {
            self.last_picture = Instant::now();
            self.was_touched = false;
            self.sight = Some(eyes::look(&found.numbers, found.dock_number));
        }

        let sight = self.sight.clone().unwrap_or_default();
        let dock = found.dock.map(|dock| match sight.dock_sides {
            // His eyes know better than a sum.
            Some(sides) => egui::Rect::from_x_y_ranges(sides, dock.y_range()),
            None => dock,
        });
        let desktop = Desktop {
            size,
            windows,
            things: to_his_units(sight.things),
            sides: to_his_units(sight.sides),
            dock: to_his_units(dock.into_iter().collect()).pop(),
            top_bar: (found.top_bar - corner.y).max(0.0) / draw::SCALE,
        };
        if desktop != self.desktop {
            self.desktop = desktop.clone();
            let (sender, receiver) = mpsc::channel();
            self.next_world = Some(receiver);
            // A world full of things takes a moment. He must not freeze meanwhile, so
            // somebody else builds it.
            let builder = std::thread::spawn(move || {
                // If he has got an even newer world by then, nobody is listening.
                let _ = sender.send(desktop::world_from(&desktop));
            });
            if !self.is_out {
                // Nobody can see him yet, so he waits for it.
                let _ = builder.join();
                self.enter_next_world();
            }
        }
    }

    /// Goes over into the new world once it is ready.
    fn enter_next_world(&mut self) {
        let next = self.next_world.as_ref();
        if let Some(Ok(world)) = next.map(|next| next.try_recv()) {
            self.run.move_to(&self.world, &world);
            self.world = world;
            self.next_world = None;
        }
    }

    /// Lets him live until this moment. Even while he is hidden he never stops running:
    /// when he comes out, he quickly lives through the time that you have missed.
    fn catch_up(&mut self) {
        let passed = self.lived_until.elapsed().as_secs_f32();
        self.lived_until = Instant::now();
        self.waiting_time = (self.waiting_time + passed).min(LONGEST_CATCH_UP);
        while self.waiting_time >= TIME_STEP {
            self.run.update(TIME_STEP, &self.world);
            self.waiting_time -= TIME_STEP;
        }
    }
}

impl eframe::App for App {
    /// Called once for every frame on the screen.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.top_bar.handle_clicks() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // He is only out while nobody touches the mouse or the keyboard. One touch, and
        // the count starts at zero again. If the system can't tell, he stays hidden. When
        // he may always be out, there is nothing to wait for.
        let still_for = get_idle_time().map_or(0.0, |time| time.as_secs_f32());
        let wait = self.top_bar.settings.wait - still_for;
        if wait > 0.0 {
            self.is_out = false;
            let next_peek = Duration::from_secs_f32(wait.clamp(0.05, 0.5));
            ui.ctx().request_repaint_after(next_peek);
            return;
        }

        let waited = self.last_look.elapsed() > TIME_BETWEEN_LOOKS;
        if !self.is_out || (waited && self.run.is_on_his_feet()) {
            self.cover_screen(ui.ctx());
            self.look_around(ui.ctx(), still_for);
            self.is_out = true;
        }
        if self.run.is_on_his_feet() {
            self.enter_next_world();
        }
        self.catch_up();
        draw::scene(ui.painter(), &self.world, &self.run);
        ui.ctx().request_repaint_after(TIME_PER_PICTURE);
    }

    /// An invisible background, so that only Run and his platforms can be seen.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// Reads `--style 0.5` from the command line. That is also what he does without it.
fn style_from_command_line() -> f32 {
    let words: Vec<String> = std::env::args().collect();
    let Some(flag) = words.iter().position(|word| word == "--style") else {
        return 0.5;
    };
    match words
        .get(flag + 1)
        .and_then(|number| number.parse::<f32>().ok())
    {
        Some(style) => style.clamp(0.0, 1.0),
        None => {
            eprintln!("--style needs a number from 0.0 (parkour) to 1.0 (free running)");
            std::process::exit(1);
        }
    }
}

fn main() -> eframe::Result {
    start::replace_the_old_one();
    let is_asked_for = |option: &str| std::env::args().any(|word| word == option);
    let options = Options {
        style: style_from_command_line(),
        practice: is_asked_for("--practice"),
        diary: is_asked_for("--diary"),
    };
    // A see-through layer that fills the desktop and floats above other windows.
    // Clicks pass straight through it to whatever is underneath.
    let start_size = egui::vec2(960.0, 600.0);
    let layer = egui::ViewportBuilder::default()
        .with_inner_size(start_size)
        .with_decorations(false)
        .with_has_shadow(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_active(false);
    let mut native = eframe::NativeOptions {
        viewport: layer,
        ..Default::default()
    };
    // He lives in the top bar, so he needs no icon in the Dock.
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        native.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activation_policy(ActivationPolicy::Accessory);
        }));
    }
    let start = move |_: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        Ok(Box::new(App::new(start_size, options, TopBar::new()?)))
    };
    eframe::run_native("Rustless", native, Box::new(start))
}
