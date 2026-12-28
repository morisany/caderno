//! Armazenamento: cada nota é um arquivo `.md` comum.

use std::{fs, io, path::PathBuf, time::SystemTime};

#[derive(Clone)]
pub struct Note {
    pub id: String,
    pub body: String,
    pub modified: SystemTime,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// Abre a pasta; no primeiro uso cria duas notas de exemplo.
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        let first_run = !dir.exists();
        fs::create_dir_all(&dir)?;
        let store = Store { dir };
        if first_run {
            store.save("2", "Entregar o dever de Biologia.\n\n- [ ] Revisar o relatório\n- [ ] Enviar até 17:30\n\n#biologia #escola")?;
            store.save("1", "# Bem-vindo ao Caderno\n\nEscreva em **Markdown**, com *itálico*, `código` e listas.\n\n- [x] Instalar o app\n- [ ] Criar a primeira nota\n\n> Use hashtags para organizar.\n\n#lerDepois")?;
        }
        Ok(store)
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.md"))
    }

    /// Todas as notas, da mais recente para a mais antiga.
    pub fn list(&self) -> Vec<Note> {
        let mut notes: Vec<Note> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if path.extension()? != "md" {
                    return None;
                }
                Some(Note {
                    id: path.file_stem()?.to_str()?.to_owned(),
                    body: fs::read_to_string(&path).ok()?,
                    modified: e.metadata().ok()?.modified().ok()?,
                })
            })
            .collect();
        notes.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.id.cmp(&a.id)));
        notes
    }

    pub fn read(&self, id: &str) -> io::Result<String> {
        fs::read_to_string(self.path(id))
    }

    /// Gravação atômica: um fechamento no meio não corrompe a nota.
    pub fn save(&self, id: &str, body: &str) -> io::Result<()> {
        let tmp = self.dir.join(format!("{id}.tmp"));
        fs::write(&tmp, body)?;
        fs::rename(tmp, self.path(id))
    }

    pub fn delete(&self, id: &str) -> io::Result<()> {
        fs::remove_file(self.path(id))
    }

    pub fn new_id(&self) -> String {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
            .to_string()
    }
}
