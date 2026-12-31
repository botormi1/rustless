//! What happens before Run comes out: he makes sure that he is the only one, remembers
//! what you have chosen, and asks one question the first time.

use std::path::PathBuf;
use std::process::Command;

/// What he remembers until the next time.
#[derive(Clone, Copy)]
pub struct Settings {
    /// How long nobody may touch the computer before he comes out, in seconds.
    pub wait: f32,
    /// Do you want him to look at the screen? macOS has to allow it as well.
    pub eyes: bool,
}

impl Settings {
    /// Nothing, when he has never been here before.
    pub fn load() -> Option<Self> {
        let text = std::fs::read_to_string(file()?).ok()?;
        let (wait, eyes) = text.trim().split_once(' ')?;
        Some(Self {
            wait: wait.parse().ok()?,
            eyes: eyes == "eyes-open",
        })
    }

    /// If this fails, he only forgets, so there is nothing to worry about.
    pub fn save(self) {
        let eyes = if self.eyes {
            "eyes-open"
        } else {
            "eyes-closed"
        };
        if let Some(file) = file() {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, format!("{} {eyes}\n", self.wait));
        }
    }
}

fn file() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let folder = format!("Library/Application Support/{}", own_name()?);
    Some(home.join(folder).join("settings.txt"))
}

/// The name of this program, which is "rustless" unless somebody has renamed it.
fn own_name() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    Some(program.file_name()?.to_str()?.to_string())
}

/// Is this Rustless.app? Started from Terminal, macOS would give the permission to look at
/// the screen to Terminal, and so to everything else that is started there.
pub fn is_app() -> bool {
    let program = std::env::current_exe().unwrap_or_default();
    program.to_string_lossy().contains(".app/Contents/MacOS/")
}

/// There is only one Run. If another one is still here, even a frozen one, he has to go.
#[cfg(unix)]
pub fn replace_the_old_one() {
    let Some(name) = own_name() else {
        return;
    };
    let me = std::process::id().to_string();
    let Ok(found) = Command::new("/usr/bin/pgrep").args(["-x", &name]).output() else {
        return;
    };
    for number in String::from_utf8_lossy(&found.stdout).split_whitespace() {
        if number != me {
            // A frozen program doesn't listen to anything gentler.
            let _ = Command::new("/bin/kill").args(["-9", number]).status();
        }
    }
}

#[cfg(not(unix))]
pub fn replace_the_old_one() {}

/// Asks whether he may look at the screen. macOS only asks its own question after a yes.
#[cfg(target_os = "macos")]
pub fn ask_about_eyes() -> bool {
    const QUESTION: &str = r#"display dialog "May Run climb inside your apps, on their buttons, boxes and text?

For that he has to look at the screen, so macOS will ask you to allow screen recording. He only looks for places to stand on, and he forgets every picture at once. Nothing is saved or sent. Without it he only climbs on the edges of your windows.

macOS may show its settings. Switch on Rustless there, and then let it start him again." with title "Rustless" buttons {"Not now", "Yes, let him look"} default button 1"#;
    let answer = Command::new("/usr/bin/osascript")
        .args(["-e", QUESTION])
        .output();
    answer.is_ok_and(|answer| String::from_utf8_lossy(&answer.stdout).contains("Yes"))
}

/// Shows the page of the macOS settings where you can let him look.
pub fn open_privacy_settings() {
    const PAGE: &str =
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";
    let _ = Command::new("/usr/bin/open").arg(PAGE).status();
}

#[cfg(not(target_os = "macos"))]
pub fn ask_about_eyes() -> bool {
    false
}
