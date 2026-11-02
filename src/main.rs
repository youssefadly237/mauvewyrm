mod k;
mod m;

use gpui::AppContext;
use gpui::{Application, IntoElement, ParentElement, Render, Styled, Window, WindowOptions};

struct RootView;

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        gpui::div()
            .size_full()
            .flex()
            .bg(gpui::rgb(0x1a1a2e))
            .text_color(gpui::rgb(0xf5f5f5))
            .items_center()
            .justify_center()
            .child(format!(
                "Mauvewyrm \nSupported devices in mind\n- {}\n- {}",
                k::k681::MODEL,
                m::m725::MODEL
            ))
    }
}

fn main() {
    let app = Application::new();
    app.run(|cx: &mut gpui::App| {
        cx.open_window(WindowOptions::default(), |_window, cx| {
            cx.new(|_cx| RootView)
        })
        .unwrap();
    });
}
