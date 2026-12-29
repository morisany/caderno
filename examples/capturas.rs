//! Gera imagens da interface sem precisar de tela: cargo run --example capturas
//! Os arquivos .ppm saem na pasta atual (ou na pasta passada como argumento).
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, WindowAdapter, WindowEvent};
use slint::ComponentHandle;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

type Event = Box<dyn FnOnce() + Send>;

struct Queue(Mutex<Sender<Event>>);
impl EventLoopProxy for Queue {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, event: Event) -> Result<(), slint::EventLoopError> {
        let _ = self.0.lock().unwrap().send(event);
        Ok(())
    }
}

struct Headless(Rc<MinimalSoftwareWindow>, Sender<Event>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Queue(Mutex::new(self.1.clone()))))
    }
}

struct Screen {
    window: Rc<MinimalSoftwareWindow>,
    events: Receiver<Event>,
    out: std::path::PathBuf,
}

impl Screen {
    fn shot(&self, name: &str) {
        // Duas voltas: a primeira desenha e inicia animações, a segunda as termina.
        for _ in 0..3 {
            slint::platform::update_timers_and_animations();
            while let Ok(event) = self.events.try_recv() {
                event();
            }
            let _ = self.window.window().take_snapshot();
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        slint::platform::update_timers_and_animations();
        let buf = self.window.window().take_snapshot().unwrap();
        let mut out = format!("P6 {} {} 255\n", buf.width(), buf.height()).into_bytes();
        for p in buf.as_slice() {
            out.extend([p.r, p.g, p.b]);
        }
        std::fs::write(self.out.join(format!("{name}.ppm")), out).unwrap();
    }
}

fn main() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let (sender, events) = channel();
    slint::platform::set_platform(Box::new(Headless(window.clone(), sender))).unwrap();
    let out = std::env::args().nth(1).map_or_else(|| ".".into(), std::path::PathBuf::from);
    let screen = Screen { window: window.clone(), events, out };

    let base = std::env::temp_dir().join(format!("caderno-demo-{}", std::process::id()));
    let root = base.join("Cofre");
    for dir in ["Escola/Ciências/Provas", "Trabalho"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::create_dir_all(base.join("DCIM")).unwrap();
    for (i, color) in [[90u8, 140, 170], [170, 110, 90], [110, 150, 100], [200, 170, 90]].iter().enumerate() {
        let picture = image::RgbImage::from_fn(640, 360, |x, y| {
            let k = 1.0 - (x + y) as f32 / 2000.0;
            image::Rgb(color.map(|c| (c as f32 * k + if (x / 80 + y / 80) % 2 == 0 { 20.0 } else { 0.0 }) as u8))
        });
        picture.save(base.join("DCIM").join(format!("foto{i}.png"))).unwrap();
    }
    std::fs::copy(base.join("DCIM/foto0.png"), root.join("Pasted image 2026.png")).unwrap();

    std::fs::write(
        root.join("Ideias.md"),
        "---\ntags: [ideias]\n---\n# Ideias para o caderno\n\nVer [[Biologia|a aula]] de **hoje** e revisar o ==resumo== com *calma*, sem ~~pressa~~. Uma linha mais comprida para conferir a quebra sobre as pautas.\n\n- [ ] Ler o capítulo\n- [x] Separar o material\n  - item recuado\n1. primeiro\n2. segundo\n\n> Uma citação curta.\n\n| a | b |\n|---|---|\n| 1 | 2 |",
    )
    .unwrap();
    std::fs::write(
        root.join("Matemática.md"),
        "## Conjuntos\nOs racionais $\\mathbb{Q}$ e os reais $\\mathbb{R}$. A razão $\\frac{a}{b}$ com $b \\neq 0$ custa R$ 10.\n\n$$x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}$$\n\n$$\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}$$\n\n### Foto da aula\n![[Pasted image 2026.png|260]]\n\n![[sumiu.png]]\nFim da nota #matemática",
    )
    .unwrap();
    std::fs::write(root.join("Escola/Ciências/Biologia.md"), "Células #escola").unwrap();
    std::fs::write(root.join("Escola/Ciências/Física.md"), "Movimento uniforme #escola").unwrap();
    std::fs::write(base.join("cofre.txt"), root.display().to_string()).unwrap();

    let ui = caderno::build(caderno::Platform {
        config: base.join("cofre.txt"),
        storage: base.clone(),
        has_access: Box::new(|| true),
        request_access: Box::new(|| {}),
        tick: Box::new(|| {}),
    })
    .unwrap();
    window.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 2.0 });
    window.set_size(slint::PhysicalSize::new(780, 1600));
    ui.show().unwrap();
    screen.shot("lista");
    ui.invoke_toggle_folder("Escola".into());
    ui.invoke_toggle_folder("Escola/Ciências".into());
    ui.invoke_toggle_folder("Escola/Ciências/Provas".into());
    screen.shot("arvore");
    ui.invoke_toggle_folder("Escola".into());
    ui.set_drawer(true);
    screen.shot("gaveta");
    ui.set_drawer(false);
    ui.invoke_open_note("Matemática.md".into());
    screen.shot("matematica");
    ui.set_editing(true);
    screen.shot("editor");
    ui.set_cursor_offset(-1);
    ui.invoke_open_gallery();
    screen.shot("galeria");
    ui.invoke_pick_image(base.join("DCIM/foto1.png").display().to_string().into());
    screen.shot("inserida");
    ui.invoke_preview();
    screen.shot("com-foto");
    ui.invoke_close_note();
    ui.invoke_open_note("Ideias.md".into());
    screen.shot("nota");
    ui.invoke_close_note();
    ui.invoke_change_vault();
    screen.shot("cofre");
    let _ = std::fs::remove_dir_all(base);
}
