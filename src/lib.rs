mod markdown;
mod vault;
#[cfg(target_os = "android")]
mod android;

use chrono::{DateTime, Datelike, Local};
use slint::{ComponentHandle, ModelRc, SharedString, StyledText, VecModel};
use std::{cell::RefCell, collections::HashMap, fs, io, path::PathBuf, rc::Rc, time::SystemTime};
use vault::{File, Open, Vault};

slint::include_modules!();

const MONTHS: [&str; 12] = ["JAN", "FEV", "MAR", "ABR", "MAI", "JUN", "JUL", "AGO", "SET", "OUT", "NOV", "DEZ"];
const MAX_CARDS: usize = 300;

/// O que muda entre Android e computador.
pub struct Platform {
    /// Onde guardar a escolha do cofre.
    pub config: PathBuf,
    /// Topo da navegação ao escolher o cofre.
    pub storage: PathBuf,
    pub has_access: Box<dyn Fn() -> bool>,
    pub request_access: Box<dyn Fn()>,
}

#[derive(Default)]
struct State {
    vault: Option<Vault>,
    folder: String,
    picking: PathBuf,
    open: Option<Open>,
    // resumo e tags de cada nota, válidos enquanto a data não mudar
    cache: HashMap<String, (SystemTime, String, Vec<String>)>,
}

fn edited(time: SystemTime) -> String {
    let then: DateTime<Local> = time.into();
    match (Local::now().date_naive() - then.date_naive()).num_days() {
        0 => format!("Editada hoje às {}", then.format("%H:%M")),
        1 => "Editada ontem".into(),
        n @ 2..=6 => format!("Editada há {n} dias"),
        _ => format!("Editada em {}", then.format("%d/%m/%Y")),
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn folder_item(id: String, name: &str) -> Folder {
    Folder { id: id.into(), name: name.into() }
}

fn show_error(ui: &App, what: &str, error: io::Error) {
    ui.set_error(format!("{what}: {error}").into());
}

fn card(file: &File, preview: &str) -> Card {
    let date: DateTime<Local> = file.modified.into();
    Card {
        id: file.rel.as_str().into(),
        title: vault::title(&file.rel).into(),
        month: MONTHS[date.month0() as usize].into(),
        day: date.day().to_string().into(),
        year: date.year().to_string().into(),
        preview: preview.into(),
        meta: edited(file.modified).into(),
    }
}

fn refresh(ui: &App, state: &mut State) {
    let State { vault, folder, cache, .. } = state;
    let Some(vault) = vault else { return };
    // A pasta pode ter sido apagada por outro app.
    if !vault.path(folder).is_dir() {
        folder.clear();
    }
    let all = vault.all_notes();
    let mut tags: Vec<String> = Vec::new();
    for file in &all {
        if cache.get(&file.rel).is_none_or(|c| c.0 != file.modified) {
            let body = vault.read(&file.rel).unwrap_or_default();
            cache.insert(file.rel.clone(), (file.modified, markdown::preview(&body), markdown::tags(&body)));
        }
        tags.extend(cache[&file.rel].2.iter().cloned());
    }
    tags.sort_by_key(|t| (t.to_lowercase(), t.clone()));
    tags.dedup();

    let mut active = ui.get_active_tag().to_string();
    if !tags.contains(&active) {
        active.clear();
        ui.set_active_tag("".into());
    }
    // Filtrando por tag, procura no cofre todo.
    let shown: Vec<&File> = all
        .iter()
        .filter(|f| if active.is_empty() { vault::parent(&f.rel) == folder } else { cache[&f.rel].2.contains(&active) })
        .take(MAX_CARDS)
        .collect();
    let folders = match vault.entries(folder) {
        Ok((folders, _)) if active.is_empty() => folders,
        Ok(_) => Vec::new(),
        Err(e) => {
            show_error(ui, "Não foi possível ler a pasta", e);
            Vec::new()
        }
    };
    ui.set_folder(folder.as_str().into());
    ui.set_folders(model(folders.into_iter().map(|f| {
        let name = f.rsplit('/').next().unwrap_or_default().to_owned();
        folder_item(f, &name)
    }).collect()));
    ui.set_cards(model(shown.iter().map(|f| card(f, &cache[&f.rel].1)).collect()));
    ui.set_tags(model(tags.into_iter().map(SharedString::from).collect()));
}

fn show_picker(ui: &App, state: &mut State, path: PathBuf) {
    let mut folders: Vec<String> = fs::read_dir(&path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    folders.sort_by_key(|f| f.to_lowercase());
    ui.set_folders(model(folders.into_iter().map(|n| folder_item(n.clone(), &n)).collect()));
    ui.set_picker_path(path.display().to_string().into());
    ui.set_has_vault(state.vault.is_some());
    ui.set_screen(1);
    state.picking = path;
}

fn use_vault(ui: &App, state: &mut State, platform: &Platform, root: PathBuf) {
    if let Err(e) = fs::read_dir(&root).and_then(|_| fs::write(&platform.config, root.display().to_string())) {
        return show_error(ui, "Não foi possível usar a pasta", e);
    }
    state.vault = Some(Vault { root });
    state.folder.clear();
    state.cache.clear();
    ui.set_error("".into());
    ui.set_active_tag("".into());
    ui.set_screen(2);
    refresh(ui, state);
}

/// Primeira tela: permissão, depois o cofre salvo ou a escolha de um.
fn start(ui: &App, state: &mut State, platform: &Platform) {
    if !(platform.has_access)() {
        ui.set_screen(0);
        return;
    }
    match fs::read_to_string(&platform.config).map(|s| PathBuf::from(s.trim())) {
        Ok(root) if root.is_dir() => use_vault(ui, state, platform, root),
        _ => show_picker(ui, state, platform.storage.clone()),
    }
}

fn render(ui: &App, body: &str) {
    let blocks = markdown::parse(body)
        .into_iter()
        .map(|b| {
            let rich = if b.kind == markdown::Kind::Code {
                StyledText::from_plain_text(&b.text)
            } else {
                StyledText::from_markdown(&markdown::wikilinks(&b.text))
                    .unwrap_or_else(|_| StyledText::from_plain_text(&b.text))
            };
            Block { kind: b.kind as i32, text: rich, line: b.line as i32, indent: b.indent as i32 }
        })
        .collect();
    ui.set_blocks(model(blocks));
}

fn open_note(ui: &App, state: &mut State, rel: &str, editing: bool) {
    let Some(vault) = &state.vault else { return };
    match Open::load(vault, rel) {
        Ok((open, body)) => {
            state.open = Some(open);
            ui.set_error("".into());
            ui.set_note_title(vault::title(rel).into());
            render(ui, &body);
            ui.set_body(body.into());
            ui.set_editing(editing);
            ui.set_note_open(true);
        }
        Err(e) => show_error(ui, "Não foi possível abrir a nota", e),
    }
}

fn save(ui: &App, state: &mut State, body: &str) {
    let (Some(vault), Some(open)) = (&state.vault, &mut state.open) else { return };
    match open.save(vault, body) {
        Ok(false) => ui.set_error("".into()),
        Ok(true) => {
            ui.set_note_title(vault::title(&open.rel).into());
            ui.set_error("A nota mudou fora do app. Seu texto foi salvo numa cópia.".into());
        }
        Err(e) => show_error(ui, "Não foi possível salvar", e),
    }
}

fn rename(ui: &App, state: &mut State) {
    let (Some(vault), Some(open)) = (&state.vault, &mut state.open) else { return };
    match vault.rename(&open.rel, &ui.get_note_title()) {
        Ok(rel) => open.rel = rel,
        Err(e) => show_error(ui, "Não foi possível renomear", e),
    }
    ui.set_note_title(vault::title(&open.rel).into());
}

pub fn build(platform: Platform) -> Result<App, slint::PlatformError> {
    let ui = App::new()?;
    let platform = Rc::new(platform);
    let state = Rc::new(RefCell::new(State::default()));
    start(&ui, &mut state.borrow_mut(), &platform);

    macro_rules! on {
        ($setter:ident, |$ui:ident, $st:ident, $pf:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let state = state.clone();
            let $pf = platform.clone();
            ui.$setter(move |$($arg),*| {
                let Some($ui) = weak.upgrade() else { return };
                let $st = &mut *state.borrow_mut();
                let _ = &$pf;
                $body
            });
        }};
    }

    let asker = platform.clone();
    ui.on_grant(move || (asker.request_access)());
    on!(on_open_note, |ui, st, pf, rel| { open_note(&ui, st, &rel, false); });

    on!(on_new_note, |ui, st, pf| {
        let Some(vault) = &st.vault else { return };
        let tag = ui.get_active_tag();
        match vault.create_note(&st.folder) {
            Ok(rel) => {
                open_note(&ui, st, &rel, true);
                if !tag.is_empty() {
                    let body = format!("\n\n#{tag}");
                    save(&ui, st, &body);
                    ui.set_body(body.into());
                }
            }
            Err(e) => show_error(&ui, "Não foi possível criar a nota", e),
        }
    });

    on!(on_changed, |ui, st, pf, text| { save(&ui, st, &text); });

    on!(on_preview, |ui, st, pf| {
        rename(&ui, st);
        render(&ui, &ui.get_body());
        ui.set_editing(false);
    });

    on!(on_toggle_task, |ui, st, pf, line| {
        let body = markdown::toggle_task(&ui.get_body(), line as usize);
        save(&ui, st, &body);
        render(&ui, &body);
        ui.set_body(body.into());
    });

    on!(on_close_note, |ui, st, pf| {
        ui.set_error("".into());
        rename(&ui, st);
        st.open = None;
        ui.set_note_open(false);
        refresh(&ui, st);
    });

    on!(on_delete_note, |ui, st, pf| {
        let (Some(vault), Some(open)) = (&st.vault, &st.open) else { return };
        if let Err(e) = vault.trash(&open.rel) {
            return show_error(&ui, "Não foi possível excluir", e);
        }
        st.open = None;
        ui.set_note_open(false);
        refresh(&ui, st);
    });

    on!(on_open_link, |ui, st, pf, url| {
        let Some(target) = url.strip_prefix("wiki:") else { return };
        match st.vault.as_ref().and_then(|v| v.resolve(target)) {
            Some(rel) => {
                rename(&ui, st);
                open_note(&ui, st, &rel, false);
            }
            None => ui.set_error(format!("Nota não encontrada: {target}").into()),
        }
    });

    on!(on_filter, |ui, st, pf, tag| {
        ui.set_active_tag(tag);
        refresh(&ui, st);
    });
    on!(on_open_folder, |ui, st, pf, rel| {
        ui.set_error("".into());
        st.folder = rel.into();
        refresh(&ui, st);
    });
    on!(on_folder_up, |ui, st, pf| {
        st.folder = vault::parent(&st.folder).to_owned();
        refresh(&ui, st);
    });
    on!(on_create_folder, |ui, st, pf, name| {
        let Some(vault) = &st.vault else { return };
        match vault.create_folder(&st.folder, &name) {
            Ok(_) => ui.set_error("".into()),
            Err(e) => show_error(&ui, "Não foi possível criar a pasta", e),
        }
        ui.set_new_folder_open(false);
        refresh(&ui, st);
    });

    on!(on_change_vault, |ui, st, pf| {
        ui.set_name_input("".into());
        let here = st.vault.as_ref().and_then(|v| v.root.parent()).map(PathBuf::from);
        show_picker(&ui, st, here.unwrap_or_else(|| pf.storage.clone()));
    });
    on!(on_pick_enter, |ui, st, pf, name| {
        let path = st.picking.join(name.as_str());
        show_picker(&ui, st, path);
    });
    on!(on_pick_up, |ui, st, pf| {
        if st.picking != pf.storage {
            let path = st.picking.parent().map(PathBuf::from).unwrap_or_else(|| pf.storage.clone());
            show_picker(&ui, st, path);
        }
    });
    on!(on_pick_use, |ui, st, pf| {
        let path = st.picking.clone();
        use_vault(&ui, st, &pf, path);
    });
    on!(on_pick_create, |ui, st, pf, name| {
        let parent = Vault { root: st.picking.clone() };
        match parent.create_folder("", &name) {
            Ok(rel) => use_vault(&ui, st, &pf, parent.path(&rel)),
            Err(e) => show_error(&ui, "Não foi possível criar o cofre", e),
        }
    });
    on!(on_pick_cancel, |ui, st, pf| {
        ui.set_screen(2);
        ui.set_error("".into());
        refresh(&ui, st);
    });

    // Detecta quando a permissão é dada nas configurações do Android.
    let timer = Rc::new(slint::Timer::default());
    let weak = ui.as_weak();
    let keep = timer.clone();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
        let _ = &keep;
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_screen() == 0 && (platform.has_access)() {
            start(&ui, &mut state.borrow_mut(), &platform);
        }
    });

    Ok(ui)
}

/// No computador: `cargo run -- /caminho/para/pastas`
pub fn run_desktop(storage: PathBuf) -> Result<(), slint::PlatformError> {
    build(Platform {
        config: std::env::temp_dir().join("caderno-cofre.txt"),
        storage,
        has_access: Box::new(|| true),
        request_access: Box::new(|| {}),
    })?
    .run()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let config = app.internal_data_path().expect("sem pasta interna").join("cofre.txt");
    slint::android::init(app.clone()).expect("falha ao iniciar o Slint");
    let asker = app.clone();
    let platform = Platform {
        config,
        storage: "/storage/emulated/0".into(),
        has_access: Box::new(move || android::has_access(&app)),
        request_access: Box::new(move || android::request_access(&asker)),
    };
    build(platform).and_then(|ui| ui.run()).expect("falha no app");
}
