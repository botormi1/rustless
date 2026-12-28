//! Asks the system where the open windows are. Only their places and sizes: never what
//! is in them, what they are called, or a picture of the screen.

use eframe::egui::Rect;

/// Anything smaller than this, in points, is a helper window that nobody notices.
const SMALLEST_WINDOW: f32 = 80.0;

/// The windows on the screen, from the one in front to the one at the back.
#[cfg(target_os = "macos")]
pub fn find_windows() -> Vec<Rect> {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::geometry::CGRect;
    use core_graphics::window as system;
    use eframe::egui::{pos2, vec2};

    let on_screen =
        system::kCGWindowListOptionOnScreenOnly | system::kCGWindowListExcludeDesktopElements;
    let Some(list) = system::copy_window_info(on_screen, system::kCGNullWindowID) else {
        return vec![];
    };

    let mut windows = vec![];
    for item in list.iter() {
        // SAFETY: macOS promises that every item in this list is such a dictionary.
        let window: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(*item as CFDictionaryRef) };
        let number = |name: &'static str| {
            let value = window.find(CFString::from_static_string(name))?;
            value.downcast::<CFNumber>()?.to_f64()
        };
        // Normal windows are on layer 0. Menus, the Dock and Run himself are above it.
        let normal = number("kCGWindowLayer") == Some(0.0);
        let can_be_seen = number("kCGWindowAlpha").is_some_and(|alpha| alpha > 0.1);
        let bounds = window
            .find(CFString::from_static_string("kCGWindowBounds"))
            .and_then(|value| value.downcast::<CFDictionary>())
            .and_then(|bounds| CGRect::from_dict_representation(&bounds));
        if let Some(bounds) = bounds
            && normal
            && can_be_seen
        {
            let corner = pos2(bounds.origin.x as f32, bounds.origin.y as f32);
            let size = vec2(bounds.size.width as f32, bounds.size.height as f32);
            if size.min_elem() > SMALLEST_WINDOW {
                windows.push(Rect::from_min_size(corner, size));
            }
        }
    }
    windows
}

/// Windows and Linux come later. Until then he makes up all of his ledges there.
#[cfg(not(target_os = "macos"))]
pub fn find_windows() -> Vec<Rect> {
    vec![]
}
