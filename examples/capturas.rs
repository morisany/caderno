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
    let base = std::env::temp_dir().join(format!("caderno-demo-{}", std::process::id()));
    let root = base.join("Cofre");
    std::fs::create_dir_all(root.join("Escola")).unwrap();
    std::fs::create_dir_all(root.join("Trabalho")).unwrap();
    std::fs::write(root.join("Ideias.md"), "---\ntags: [ideias]\n---\n# Ideias\n\nVer [[Biologia|a aula]] de **hoje**.\n\n- [ ] Ler\n  - item recuado\n\n| a | b |\n|---|---|\n| 1 | 2 |").unwrap();
    std::fs::write(root.join("Escola/Biologia.md"), "Células #escola").unwrap();
    std::fs::write(base.join("cofre.txt"), root.display().to_string()).unwrap();
    let ui = caderno::build(caderno::Platform {
        config: base.join("cofre.txt"),
        storage: base.clone(),
        has_access: Box::new(|| true),
        request_access: Box::new(|| {}),
    })
    .unwrap();
    ui.window().set_size(slint::PhysicalSize::new(390, 720));
    ui.show().unwrap();
    shot(&window, "lista");
    ui.invoke_open_note("Ideias.md".into());
    shot(&window, "nota");
    ui.invoke_open_link("wiki:Biologia".into());
    ui.set_editing(true);
    shot(&window, "editor");
    ui.invoke_close_note();
    ui.invoke_change_vault();
    shot(&window, "cofre");
}
