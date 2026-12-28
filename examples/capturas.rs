//! Gera PNGs da interface sem precisar de tela: cargo run --example capturas
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::ComponentHandle;
use std::rc::Rc;

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn shot(window: &MinimalSoftwareWindow, name: &str) {
    slint::platform::update_timers_and_animations();
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    let buf = window.window().take_snapshot().unwrap();
    let mut out = format!("P6 {} {} 255\n", buf.width(), buf.height()).into_bytes();
    for p in buf.as_slice() {
        out.extend([p.r, p.g, p.b]);
    }
    std::fs::write(format!("{name}.ppm"), out).unwrap();
}

fn main() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let dir = std::env::temp_dir().join(format!("caderno-demo-{}", std::process::id()));
    let ui = caderno::build(dir).unwrap();
    ui.window().set_size(slint::PhysicalSize::new(390, 720));
    ui.show().unwrap();
    shot(&window, "lista");
    ui.set_drawer(true);
    shot(&window, "tags");
    ui.set_drawer(false);
    ui.invoke_open_note("1".into());
    shot(&window, "nota");
    ui.set_editing(true);
    shot(&window, "editor");
}
