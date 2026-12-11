//! System tray icon and menu.

fn tray_icon_rgba() -> Vec<u8> {
    const GLYPH: [&str; 7] = [
        "X.....X", "XX...XX", "X.X.X.X", "X..X..X", "X.....X", "X.....X", "X.....X",
    ];
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let border = x < 2 || y < 2 || x >= 30 || y >= 30;
            let glyph_hit = (5..26).contains(&x)
                && (5..26).contains(&y)
                && GLYPH[((y - 5) / 3) as usize]
                    .chars()
                    .nth(((x - 5) / 3) as usize)
                    == Some('X');
            let (r, g, b) = if border {
                (96, 64, 128)
            } else if glyph_hit {
                (240, 240, 245)
            } else {
                (165, 115, 200)
            };
            rgba.extend([r, g, b, 255]);
        }
    }
    rgba
}

pub(crate) static TRAY_AVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Build the tray icon, swallowing panics from platform registration.
pub(crate) fn create_tray() -> Option<tray_icon::TrayIcon> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(build_tray)).ok()?
}

fn build_tray() -> Option<tray_icon::TrayIcon> {
    let menu = tray_icon::menu::Menu::new();
    let open_item = tray_icon::menu::MenuItem::with_id("open", "Open", true, None);
    let quit_item = tray_icon::menu::MenuItem::with_id("quit", "Quit", true, None);
    if menu.append(&open_item).is_err() || menu.append(&quit_item).is_err() {
        eprintln!("failed to build tray menu");
        return None;
    }
    let icon = match tray_icon::Icon::from_rgba(tray_icon_rgba(), 32, 32) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("failed to create tray icon: {e}");
            return None;
        }
    };
    match tray_icon::TrayIconBuilder::new()
        .with_id("mauvewyrm")
        .with_tooltip("Mauvewyrm - left-click toggles the window")
        .with_title("Mauvewyrm")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
    {
        Ok(tray) => Some(tray),
        Err(e) => {
            eprintln!("failed to create tray icon: {e}");
            None
        }
    }
}
