mod flow;
mod markdown;
mod math;
mod pictures;
mod vault;
#[cfg(target_os = "android")]
mod android;

use chrono::{DateTime, Datelike, Local};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::SystemTime,
};
use vault::{File, Open, Vault};

slint::include_modules!();

const MONTHS: [&str; 12] = ["JAN", "FEV", "MAR", "ABR", "MAI", "JUN", "JUL", "AGO", "SET", "OUT", "NOV", "DEZ"];
const MAX_ROWS: usize = 2000;

/// O que muda entre Android e computador.
pub struct Platform {
    /// Onde guardar a escolha do cofre.
    pub config: PathBuf,
    /// Topo da navegação ao escolher o cofre.
    pub storage: PathBuf,
    pub has_access: Box<dyn Fn() -> bool>,
    pub request_access: Box<dyn Fn()>,
    /// Chamado a cada segundo.
    pub tick: Box<dyn Fn()>,
}

#[derive(Default)]
struct State {
    vault: Option<Vault>,
    // pasta selecionada na árvore: é onde "+ Nota" e "+ Pasta" criam
    folder: String,
    // pastas abertas na árvore
    expanded: HashSet<String>,
    picking: PathBuf,
    open: Option<Open>,
    // resumo e tags de cada nota, válidos enquanto a data não mudar
    cache: HashMap<String, (SystemTime, String, Vec<String>)>,
    pictures: pictures::Cache,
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

/// Uma linha da lista.
#[derive(Debug, PartialEq)]
enum Item {
    Folder { rel: String, open: bool },
    Note { rel: String, modified: SystemTime },
    Empty,
}

/// A árvore na ordem em que aparece: cada pasta (com o conteúdo logo abaixo, se
/// aberta) e depois as notas, com a profundidade de cada linha.
fn tree(vault: &Vault, dir: &str, depth: usize, expanded: &HashSet<String>, out: &mut Vec<(usize, Item)>) -> io::Result<()> {
    let (folders, notes) = vault.entries(dir)?;
    if depth > 0 && folders.is_empty() && notes.is_empty() {
        out.push((depth, Item::Empty));
    }
    for rel in folders {
        let open = expanded.contains(&rel);
        out.push((depth, Item::Folder { rel: rel.clone(), open }));
        if open && out.len() < MAX_ROWS {
            // Uma subpasta ilegível aparece sem conteúdo, sem derrubar a lista toda.
            let _ = tree(vault, &rel, depth + 1, expanded, out);
        }
    }
    out.extend(notes.into_iter().map(|f| (depth, Item::Note { rel: f.rel, modified: f.modified })));
    Ok(())
}

/// Posiciona as linhas e devolve a altura total.
fn rows(items: Vec<(usize, Item)>, cache: &HashMap<String, (SystemTime, String, Vec<String>)>) -> (Vec<Row>, f32) {
    let mut y = 0.0;
    // profundidade da linha anterior, se era uma folha
    let mut sheet_above = None;
    let rows = items
        .into_iter()
        .take(MAX_ROWS)
        .map(|(depth, item)| {
            let mut row = Row { depth: depth.min(6) as i32, y, ..Default::default() };
            let mut sheet = None;
            match item {
                Item::Folder { rel, open } => {
                    row.name = rel.rsplit('/').next().unwrap_or_default().into();
                    row.id = rel.into();
                    row.open = open;
                    row.height = 58.0;
                }
                Item::Note { rel, modified } => {
                    let preview = cache.get(&rel).map_or("", |c| c.1.as_str());
                    row.kind = 1;
                    row.card = card(&File { rel, modified }, preview);
                    row.id = row.card.id.clone();
                    row.ringed = sheet_above == Some(depth);
                    row.height = 226.0;
                    sheet = Some(depth);
                }
                Item::Empty => {
                    row.kind = 2;
                    row.height = 34.0;
                }
            }
            sheet_above = sheet;
            y += row.height;
            row
        })
        .collect();
    (rows, y)
}

fn refresh(ui: &App, state: &mut State) {
    let State { vault, folder, expanded, cache, .. } = state;
    let Some(vault) = vault else { return };
    // Uma pasta pode ter sido apagada por outro app.
    expanded.retain(|f| vault.path(f).is_dir());
    while !folder.is_empty() && !vault.path(folder).is_dir() {
        *folder = vault::parent(folder).to_owned();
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
    let mut items = Vec::new();
    if active.is_empty() {
        if let Err(e) = tree(vault, "", 0, expanded, &mut items) {
            show_error(ui, "Não foi possível ler a pasta", e);
        }
    } else {
        // Filtrando por tag, procura no cofre todo e mostra só as folhas.
        items.extend(
            all.into_iter()
                .filter(|f| cache[&f.rel].2.contains(&active))
                .map(|f| (0, Item::Note { rel: f.rel, modified: f.modified })),
        );
    }
    let (rows, height) = rows(items, cache);
    ui.set_folder(folder.as_str().into());
    ui.set_place(match (active.as_str(), folder.rsplit('/').next()) {
        ("", Some(name)) if !name.is_empty() => name.into(),
        ("", _) => "Caderno".into(),
        (tag, _) => format!("#{tag}").into(),
    });
    ui.set_rows(model(rows));
    ui.set_rows_height(height);
    ui.set_tags(model(tags.into_iter().map(SharedString::from).collect()));
}

/// Deslizar para os lados abre e fecha a gaveta de tags.
/// `false` deixa o toque com a interface.
pub fn swipe_starts(ui: &App, dx: f32) -> bool {
    let free = ui.get_screen() == 2 && !ui.get_note_open() && !ui.get_gallery_open() && !ui.get_new_folder_open();
    let wanted = free && (dx > 0.0) != ui.get_drawer();
    if wanted {
        ui.set_drawer_drag(dx);
    }
    wanted
}

pub fn swipe_moves(ui: &App, dx: f32) {
    ui.set_drawer_drag(dx);
}

pub fn swipe_ends(ui: &App, dx: f32) {
    if dx > 50.0 {
        ui.set_drawer(true);
    } else if dx < -50.0 {
        ui.set_drawer(false);
    }
    ui.set_drawer_drag(0.0);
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
    state.expanded.clear();
    state.cache.clear();
    state.pictures.clear();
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

/// Monta os blocos da visualização, já posicionados sobre as pautas.
fn render(ui: &App, state: &mut State, body: &str) {
    use markdown::Kind;
    const G: f32 = flow::GRID;
    let width = ui.get_content_width().max(200.0);
    let scale = ui.window().scale_factor();
    let note = state.open.as_ref().map(|o| o.rel.clone()).unwrap_or_default();
    let State { vault, pictures, .. } = state;
    let mut files = None;
    let mut top = 0.0;
    let mut blocks = Vec::new();
    for b in markdown::parse(body) {
        let marker = match b.kind {
            Kind::Bullet => 20.0,
            Kind::Numbered => 26.0,
            Kind::Task | Kind::Done => 32.0,
            Kind::Quote => 12.0,
            _ => 0.0,
        };
        let left = b.indent as f32 * 14.0 + marker;
        let space = width - left;
        let mut out = Block { kind: b.kind as i32, line: b.line as i32, marker: b.marker.as_str().into(), left, y: top, height: G, ..Default::default() };
        // Texto comum (ou aviso) quebrado sobre as pautas.
        let text = |runs: Vec<markdown::Run>, size: f32, bold: bool| {
            let (mut pieces, height) = flow::layout(runs, size, space, scale, bold);
            for piece in &mut pieces {
                piece.x += left;
            }
            (model(pieces), height)
        };
        let code = |source: &str| {
            let (mut pieces, height) = flow::code(source, space);
            for piece in &mut pieces {
                piece.x += left;
            }
            (model(pieces), height)
        };
        match b.kind {
            Kind::Blank | Kind::Rule => {}
            Kind::Code => (out.pieces, out.height) = code(&b.text),
            Kind::Math => match math::render(&b.text, true, 22.0, scale) {
                Some(f) => {
                    let k = (space / f.width).min(1.0);
                    out.picture = f.image;
                    out.picture_width = f.width * k;
                    out.picture_height = f.height * k;
                    out.picture_x = (width - f.width * k) / 2.0;
                    out.height = ((f.height * k + 8.0) / G).ceil() * G;
                }
                None => {
                    out.kind = Kind::Code as i32;
                    (out.pieces, out.height) = code(&b.text);
                }
            },
            Kind::Image => {
                let path = vault.as_ref().and_then(|v| v.find_file(&note, &b.text, &mut files));
                match path.and_then(|p| pictures.load(&p, (width * scale) as u32)) {
                    Some(picture) => {
                        let limit = width - 14.0;
                        let shown = b.width.map_or(picture.width, |w| w as f32).min(limit).max(24.0);
                        out.picture_width = shown;
                        out.picture_height = shown * picture.height / picture.width.max(1.0);
                        out.picture_x = (width - shown) / 2.0;
                        out.picture = picture.image;
                        out.height = ((out.picture_height + 20.0) / G).ceil() * G;
                    }
                    None => {
                        let missing = format!("📎 {} (imagem não encontrada)", b.text);
                        let style = markdown::Style { italic: true, ..Default::default() };
                        (out.pieces, out.height) = text(vec![markdown::Run::Text(missing, style)], flow::BODY, false);
                    }
                }
            }
            kind => {
                let size = match kind {
                    Kind::H1 => 26.0,
                    Kind::H2 => 23.0,
                    Kind::H3 => 20.5,
                    _ => flow::BODY,
                };
                let heading = matches!(kind, Kind::H1 | Kind::H2 | Kind::H3);
                let mut runs = markdown::runs(&b.text);
                if kind == Kind::Done {
                    for run in &mut runs {
                        if let markdown::Run::Text(_, style) = run {
                            style.strike = true;
                        }
                    }
                }
                (out.pieces, out.height) = text(runs, size, heading);
            }
        }
        top += out.height;
        blocks.push(out);
    }
    ui.set_blocks(model(blocks));
    ui.set_blocks_height(top);
}

fn open_note(ui: &App, state: &mut State, rel: &str, editing: bool) {
    let Some(vault) = &state.vault else { return };
    match Open::load(vault, rel) {
        Ok((open, body)) => {
            state.open = Some(open);
            ui.set_error("".into());
            ui.set_note_title(vault::title(rel).into());
            ui.set_cursor_offset(-1);
            render(ui, state, &body);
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

/// Coloca `![[imagem]]` em uma linha própria e devolve a posição do cursor.
/// Sem cursor posicionado (o Android informa 0 ao abrir o editor), vai para o fim.
fn insert_embed(body: &str, offset: i32, link: &str) -> (String, usize) {
    let mut at = usize::try_from(offset).ok().filter(|o| *o > 0).map_or(body.len(), |o| o.min(body.len()));
    while !body.is_char_boundary(at) {
        at -= 1;
    }
    let (before, after) = body.split_at(at);
    let mut text = before.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("![[{link}]]"));
    let cursor = text.len() + 1;
    if !after.starts_with('\n') {
        text.push('\n');
    }
    text.push_str(after);
    (text, cursor)
}

/// Procura as imagens e gera as miniaturas fora da thread da interface.
fn load_gallery(ui: &App, roots: Vec<PathBuf>, generation: Arc<AtomicUsize>) {
    let mine = generation.fetch_add(1, Ordering::SeqCst) + 1;
    ui.set_thumbs(model(Vec::new()));
    ui.set_gallery_loading(true);
    ui.set_gallery_open(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let current = {
            let generation = generation.clone();
            move || generation.load(Ordering::SeqCst) == mine
        };
        let paths = pictures::recent(&roots, 60);
        let names: Vec<String> = paths.iter().filter_map(|p| p.to_str().map(str::to_owned)).collect();
        let still = current.clone();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if still() {
                ui.set_gallery_loading(false);
                ui.set_thumbs(model(names.into_iter().map(|p| Thumb { path: p.into(), ..Default::default() }).collect()));
            }
        });
        for (row, path) in paths.iter().filter(|p| p.to_str().is_some()).enumerate() {
            if !current() {
                return;
            }
            let Some(buffer) = pictures::thumbnail(path, 240) else { continue };
            let still = current.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let thumbs = ui.get_thumbs();
                if let Some(mut thumb) = thumbs.row_data(row).filter(|_| still()) {
                    thumb.picture = slint::Image::from_rgba8(buffer);
                    thumb.ready = true;
                    thumbs.set_row_data(row, thumb);
                }
            });
        }
    });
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
                let _ = (&$pf, &$st);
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
        let body = ui.get_body();
        render(&ui, st, &body);
        ui.set_editing(false);
    });

    on!(on_toggle_task, |ui, st, pf, line| {
        let body = markdown::toggle_task(&ui.get_body(), line as usize);
        save(&ui, st, &body);
        render(&ui, st, &body);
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
    on!(on_toggle_folder, |ui, st, pf, rel| {
        ui.set_error("".into());
        let rel = rel.to_string();
        if st.expanded.remove(&rel) {
            // Fechou a pasta selecionada (ou uma acima dela): sobe um nível.
            if st.folder == rel || st.folder.starts_with(&format!("{rel}/")) {
                st.folder = vault::parent(&rel).to_owned();
            }
        } else {
            st.expanded.insert(rel.clone());
            st.folder = rel;
        }
        refresh(&ui, st);
    });
    on!(on_folder_up, |ui, st, pf| {
        st.expanded.remove(&st.folder);
        st.folder = vault::parent(&st.folder).to_owned();
        refresh(&ui, st);
    });
    on!(on_create_folder, |ui, st, pf, name| {
        let Some(vault) = &st.vault else { return };
        match vault.create_folder(&st.folder, &name) {
            Ok(rel) => {
                st.expanded.insert(rel.clone());
                st.folder = rel;
                ui.set_error("".into());
            }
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

    on!(on_relayout, |ui, st, pf| {
        if ui.get_note_open() && !ui.get_editing() {
            let body = ui.get_body();
            render(&ui, st, &body);
        }
    });

    let generation = Arc::new(AtomicUsize::new(0));
    let latest = generation.clone();
    on!(on_open_gallery, |ui, st, pf| {
        let Some(vault) = &st.vault else { return };
        let mut roots: Vec<PathBuf> = ["DCIM", "Pictures", "Download"].iter().map(|d| pf.storage.join(d)).collect();
        roots.push(vault.root.clone());
        load_gallery(&ui, roots, latest.clone());
    });
    let latest = generation.clone();
    on!(on_close_gallery, |ui, st, pf| {
        latest.fetch_add(1, Ordering::SeqCst);
        ui.set_gallery_open(false);
        ui.set_thumbs(model(Vec::new()));
    });
    on!(on_pick_image, |ui, st, pf, path| {
        generation.fetch_add(1, Ordering::SeqCst);
        ui.set_gallery_open(false);
        ui.set_thumbs(model(Vec::new()));
        let (Some(vault), Some(open)) = (&st.vault, &st.open) else { return };
        match vault.attach(&open.rel, Path::new(path.as_str())) {
            Ok(link) => {
                let (body, cursor) = insert_embed(&ui.get_body(), ui.get_cursor_offset(), &link);
                save(&ui, st, &body);
                ui.set_body(body.into());
                ui.set_pending_cursor(cursor as i32);
            }
            Err(e) => show_error(&ui, "Não foi possível copiar a imagem", e),
        }
    });

    // Detecta quando a permissão é dada nas configurações do Android.
    let timer = Rc::new(slint::Timer::default());
    let weak = ui.as_weak();
    let keep = timer.clone();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
        let _ = &keep;
        let Some(ui) = weak.upgrade() else { return };
        (platform.tick)();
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
        tick: Box::new(|| {}),
    })?
    .run()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let config = app.internal_data_path().expect("sem pasta interna").join("cofre.txt");
    slint::android::init(app.clone()).expect("falha ao iniciar o Slint");
    let asker = app.clone();
    let painter = app.clone();
    let platform = Platform {
        config,
        storage: "/storage/emulated/0".into(),
        has_access: Box::new(move || android::has_access(&app)),
        request_access: Box::new(move || android::request_access(&asker)),
        // A superfície pode ser recriada, por isso o pedido se repete.
        tick: Box::new(move || android::prefer_high_frame_rate(&painter)),
    };
    let ui = build(platform).expect("falha ao montar a interface");
    let weak = ui.as_weak();
    i_slint_backend_android_activity::set_swipe_handler(move |swipe| {
        use i_slint_backend_android_activity::Swipe;
        let Some(ui) = weak.upgrade() else { return false };
        match swipe {
            Swipe::Start(dx) => return swipe_starts(&ui, dx),
            Swipe::Move(dx) => swipe_moves(&ui, dx),
            Swipe::End(dx) => swipe_ends(&ui, dx),
        }
        true
    });
    ui.run().expect("falha no app");
}

#[cfg(test)]
mod tests {
    #[test]
    fn imagem_entra_em_linha_propria() {
        assert_eq!(super::insert_embed("ab", 1, "f.png"), ("a\n![[f.png]]\nb".into(), 13));
        assert_eq!(super::insert_embed("a\n", -1, "f.png").0, "a\n![[f.png]]\n");
        assert_eq!(super::insert_embed("é", 1, "f.png").0, "![[f.png]]\né");
        assert_eq!(super::insert_embed("a", 0, "f.png").0, "a\n![[f.png]]\n");
    }

    #[test]
    fn pastas_abrem_em_arvore() {
        use super::Item;
        let root = std::env::temp_dir().join(format!("caderno-arvore-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Escola/Biologia")).unwrap();
        std::fs::create_dir_all(root.join("Vazia")).unwrap();
        std::fs::write(root.join("Escola/Biologia/Celulas.md"), "").unwrap();
        std::fs::write(root.join("Solta.md"), "").unwrap();
        let vault = crate::vault::Vault { root: root.clone() };
        let lines = |open: &[&str]| {
            let expanded = open.iter().map(|s| s.to_string()).collect();
            let mut items = Vec::new();
            super::tree(&vault, "", 0, &expanded, &mut items).unwrap();
            items
                .into_iter()
                .map(|(depth, item)| match item {
                    Item::Folder { rel, open } => format!("{depth} {}{rel}", if open { "- " } else { "+ " }),
                    Item::Note { rel, .. } => format!("{depth} {rel}"),
                    Item::Empty => format!("{depth} vazia"),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(lines(&[]), ["0 + Escola", "0 + Vazia", "0 Solta.md"]);
        assert_eq!(
            lines(&["Escola", "Escola/Biologia", "Vazia"]),
            ["0 - Escola", "1 - Escola/Biologia", "2 Escola/Biologia/Celulas.md", "0 - Vazia", "1 vazia", "0 Solta.md"]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
