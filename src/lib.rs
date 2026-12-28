mod markdown;
mod notes;

use chrono::{DateTime, Datelike, Local};
use notes::{Note, Store};
use slint::{ComponentHandle, ModelRc, SharedString, StyledText, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::SystemTime};

slint::include_modules!();

const MONTHS: [&str; 12] = ["JAN", "FEV", "MAR", "ABR", "MAI", "JUN", "JUL", "AGO", "SET", "OUT", "NOV", "DEZ"];

fn edited(time: SystemTime) -> String {
    let then: DateTime<Local> = time.into();
    match (Local::now().date_naive() - then.date_naive()).num_days() {
        0 => format!("Editada hoje às {}", then.format("%H:%M")),
        1 => "Editada ontem".into(),
        n @ 2..=6 => format!("Editada há {n} dias"),
        _ => format!("Editada em {}", then.format("%d/%m/%Y")),
    }
}

fn card(note: &Note) -> Card {
    let date: DateTime<Local> = note.modified.into();
    let preview = markdown::preview(&note.body);
    Card {
        id: note.id.as_str().into(),
        month: MONTHS[date.month0() as usize].into(),
        day: date.day().to_string().into(),
        year: date.year().to_string().into(),
        preview: if preview.is_empty() { "Nota sem texto".into() } else { preview.into() },
        meta: edited(note.modified).into(),
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn refresh_list(ui: &App, store: &Store) {
    let all = store.list();
    let mut tags: Vec<String> = all.iter().flat_map(|n| markdown::tags(&n.body)).collect();
    tags.sort_by_key(|t| t.to_lowercase());
    tags.dedup();

    // Se a tag filtrada deixou de existir, volta a mostrar tudo.
    let mut active = ui.get_active_tag().to_string();
    if !tags.contains(&active) {
        active.clear();
        ui.set_active_tag("".into());
    }
    let cards = all
        .iter()
        .filter(|n| active.is_empty() || markdown::tags(&n.body).contains(&active))
        .map(card)
        .collect();
    ui.set_cards(model(cards));
    ui.set_tags(model(tags.into_iter().map(SharedString::from).collect()));
}

fn render(ui: &App, body: &str) {
    let blocks = markdown::parse(body)
        .into_iter()
        .map(|b| {
            // Código é literal; o resto passa pelo Markdown do Slint.
            let rich = if b.kind == markdown::Kind::Code {
                StyledText::from_plain_text(&b.text)
            } else {
                StyledText::from_markdown(&b.text).unwrap_or_else(|_| StyledText::from_plain_text(&b.text))
            };
            Block { kind: b.kind as i32, text: rich, line: b.line as i32 }
        })
        .collect();
    ui.set_blocks(model(blocks));
}

/// Monta a janela e liga os eventos. As notas ficam em `dir`.
pub fn build(dir: PathBuf) -> Result<App, slint::PlatformError> {
    let ui = App::new()?;
    let store = Store::open(dir).map_err(|e| slint::PlatformError::Other(e.to_string()))?;
    let store = Rc::new(store);
    // id da nota aberta
    let current = Rc::new(RefCell::new(String::new()));
    refresh_list(&ui, &store);

    macro_rules! on {
        ($setter:ident, |$ui:ident, $s:ident, $cur:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let $s = store.clone();
            let $cur = current.clone();
            ui.$setter(move |$($arg),*| {
                let Some($ui) = weak.upgrade() else { return };
                $body
            });
        }};
    }

    on!(on_open_note, |ui, store, current, id| {
        let Ok(body) = store.read(&id) else { return };
        *current.borrow_mut() = id.to_string();
        render(&ui, &body);
        ui.set_body(body.into());
        ui.set_editing(false);
        ui.set_note_open(true);
    });

    on!(on_new_note, |ui, store, current| {
        *current.borrow_mut() = store.new_id();
        let tag = ui.get_active_tag();
        let body = if tag.is_empty() { String::new() } else { format!("\n\n#{tag}") };
        ui.set_body(body.into());
        ui.set_editing(true);
        ui.set_note_open(true);
    });

    on!(on_changed, |ui, store, current, text| {
        let id = current.borrow();
        let result = store.save(&id, &text);
        ui.set_error(result.err().map(|e| format!("Não foi possível salvar: {e}")).unwrap_or_default().into());
    });

    on!(on_preview, |ui, _store, _current| {
        render(&ui, &ui.get_body());
        ui.set_editing(false);
    });

    on!(on_toggle_task, |ui, store, current, line| {
        let body = markdown::toggle_task(&ui.get_body(), line as usize);
        let _ = store.save(&current.borrow(), &body);
        render(&ui, &body);
        ui.set_body(body.into());
    });

    on!(on_close_note, |ui, store, current| {
        // Notas vazias são descartadas.
        if ui.get_body().trim().is_empty() {
            let _ = store.delete(&current.borrow());
        }
        ui.set_note_open(false);
        refresh_list(&ui, &store);
    });

    on!(on_delete_note, |ui, store, current| {
        let _ = store.delete(&current.borrow());
        ui.set_note_open(false);
        refresh_list(&ui, &store);
    });

    on!(on_filter, |ui, store, _current, tag| {
        ui.set_active_tag(tag);
        refresh_list(&ui, &store);
    });

    Ok(ui)
}

pub fn run(dir: PathBuf) -> Result<(), slint::PlatformError> {
    build(dir)?.run()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let dir = app.internal_data_path().expect("sem pasta interna").join("notas");
    slint::android::init(app).expect("falha ao iniciar o Slint");
    run(dir).expect("falha no app");
}
