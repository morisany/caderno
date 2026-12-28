//! O cofre: uma pasta comum com arquivos `.md` e subpastas, como no Obsidian.
//! Caminhos são sempre relativos à raiz. Pastas ocultas (`.obsidian`, `.trash`) são ignoradas.

use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    time::SystemTime,
};

pub struct File {
    pub rel: String,
    pub modified: SystemTime,
}

pub struct Vault {
    pub root: PathBuf,
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.into()
    } else {
        format!("{dir}/{name}")
    }
}

pub fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(p, _)| p)
}

pub fn title(rel: &str) -> &str {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.strip_suffix(".md").unwrap_or(name)
}

/// Remove caracteres que o Android ou o Obsidian não aceitam em nomes.
pub fn sanitize(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !r#"/\:*?"<>|#^[]"#.contains(*c) && !c.is_control()).collect();
    clean.trim().trim_start_matches('.').trim().to_owned()
}

impl Vault {
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// Subpastas e notas de uma pasta.
    pub fn entries(&self, dir: &str) -> io::Result<(Vec<String>, Vec<File>)> {
        let mut folders = Vec::new();
        let mut notes = Vec::new();
        for entry in fs::read_dir(self.path(dir))?.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let rel = join(dir, &name);
            if kind.is_dir() {
                folders.push(rel);
            } else if kind.is_file() && name.ends_with(".md") {
                let modified = entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                notes.push(File { rel, modified });
            }
        }
        folders.sort_by_key(|f| f.to_lowercase());
        notes.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.rel.cmp(&b.rel)));
        Ok((folders, notes))
    }

    /// Todas as notas do cofre, da mais recente para a mais antiga.
    pub fn all_notes(&self) -> Vec<File> {
        let mut pending = vec![String::new()];
        let mut all = Vec::new();
        while let Some(dir) = pending.pop() {
            if let Ok((folders, notes)) = self.entries(&dir) {
                pending.extend(folders);
                all.extend(notes);
            }
        }
        all.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.rel.cmp(&b.rel)));
        all
    }

    pub fn read(&self, rel: &str) -> io::Result<String> {
        fs::read_to_string(self.path(rel))
    }

    /// Gravação atômica: um fechamento no meio não corrompe a nota.
    pub fn save(&self, rel: &str, body: &str) -> io::Result<()> {
        let path = self.path(rel);
        let tmp = path.with_extension("md.tmp");
        let mut file = fs::File::create(&tmp)?;
        file.write_all(body.as_bytes())?;
        file.sync_all()?;
        fs::rename(tmp, path)
    }

    /// Primeiro nome livre: `base.md`, `base 1.md`, `base 2.md`…
    pub fn free_name(&self, dir: &str, base: &str) -> String {
        (0..)
            .map(|n| if n == 0 { format!("{base}.md") } else { format!("{base} {n}.md") })
            .map(|name| join(dir, &name))
            .find(|rel| !self.path(rel).exists())
            .unwrap()
    }

    pub fn create_note(&self, dir: &str) -> io::Result<String> {
        let rel = self.free_name(dir, "Sem título");
        fs::OpenOptions::new().write(true).create_new(true).open(self.path(&rel))?;
        Ok(rel)
    }

    pub fn create_folder(&self, dir: &str, name: &str) -> io::Result<String> {
        let name = sanitize(name);
        if name.is_empty() {
            return Err(io::Error::other("nome inválido"));
        }
        let rel = join(dir, &name);
        fs::create_dir(self.path(&rel))?;
        Ok(rel)
    }

    /// Renomeia sem nunca sobrescrever outra nota.
    pub fn rename(&self, rel: &str, new_title: &str) -> io::Result<String> {
        let name = sanitize(new_title);
        if name.is_empty() || name == title(rel) {
            return Ok(rel.into());
        }
        let new = join(parent(rel), &format!("{name}.md"));
        // O armazenamento do Android não diferencia maiúsculas.
        let only_case = new.to_lowercase() == rel.to_lowercase();
        if !only_case && self.path(&new).exists() {
            return Err(io::Error::other("já existe uma nota com esse nome"));
        }
        fs::rename(self.path(rel), self.path(&new))?;
        Ok(new)
    }

    /// Move para `.trash`, a lixeira do cofre usada pelo Obsidian.
    pub fn trash(&self, rel: &str) -> io::Result<()> {
        fs::create_dir_all(self.path(".trash"))?;
        let target = self.free_name(".trash", title(rel));
        fs::rename(self.path(rel), self.path(&target))
    }

    /// Acha a nota apontada por um `[[link]]`.
    pub fn resolve(&self, target: &str) -> Option<String> {
        let wanted = target.trim_end_matches(".md").to_lowercase();
        let all = self.all_notes();
        let stem = |f: &File| f.rel.trim_end_matches(".md").to_lowercase();
        all.iter()
            .find(|f| stem(f) == wanted)
            .or_else(|| all.iter().find(|f| stem(f).ends_with(&format!("/{wanted}"))))
            .map(|f| f.rel.clone())
    }
}

/// Uma nota aberta. Guarda o que foi lido para não apagar mudanças feitas por outro app.
pub struct Open {
    pub rel: String,
    base: String,
}

impl Open {
    pub fn load(vault: &Vault, rel: &str) -> io::Result<(Self, String)> {
        let body = vault.read(rel)?;
        Ok((Open { rel: rel.into(), base: body.clone() }, body))
    }

    /// Devolve `true` se o arquivo mudou por fora e o texto foi para uma cópia.
    pub fn save(&mut self, vault: &Vault, body: &str) -> io::Result<bool> {
        let conflict = match vault.read(&self.rel) {
            Ok(disk) => disk != self.base && disk != body,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        if conflict {
            let copy = format!("{} (conflito)", title(&self.rel));
            self.rel = vault.free_name(parent(&self.rel), &copy);
        }
        vault.save(&self.rel, body)?;
        self.base = body.into();
        Ok(conflict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastas_lixeira_e_conflito() {
        let root = std::env::temp_dir().join(format!("cofre-teste-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".obsidian")).unwrap();
        let vault = Vault { root: root.clone() };
        let dir = vault.create_folder("", "Escola").unwrap();
        let rel = vault.create_note(&dir).unwrap();
        assert_eq!(vault.entries("").unwrap().0, ["Escola"]);
        assert_eq!(vault.all_notes().len(), 1);

        let (mut open, _) = Open::load(&vault, &rel).unwrap();
        assert!(!open.save(&vault, "meu").unwrap());
        vault.save(&rel, "de fora").unwrap();
        assert!(open.save(&vault, "meu 2").unwrap());
        assert_eq!(vault.read(&rel).unwrap(), "de fora");
        assert_eq!(vault.read(&open.rel).unwrap(), "meu 2");

        let other = vault.rename(&open.rel, "Biologia").unwrap();
        assert!(vault.rename(&other, "Sem título").is_err());
        assert_eq!(vault.resolve("biologia").unwrap(), "Escola/Biologia.md");
        vault.trash(&other).unwrap();
        assert!(root.join(".trash/Biologia.md").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
