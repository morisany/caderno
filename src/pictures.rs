//! Leitura de imagens: orientação das fotos, redução e miniaturas.

use image::{DynamicImage, ImageDecoder, ImageReader};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, time::SystemTime};

/// Abre já na posição certa (fotos de celular guardam a rotação à parte).
fn decode(path: &Path) -> Option<DynamicImage> {
    let mut decoder = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let orientation = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orientation) = orientation {
        picture.apply_orientation(orientation);
    }
    Some(picture)
}

pub fn buffer(picture: &DynamicImage) -> SharedPixelBuffer<Rgba8Pixel> {
    let rgba = picture.to_rgba8();
    SharedPixelBuffer::clone_from_slice(rgba.as_raw(), rgba.width(), rgba.height())
}

/// Imagem pronta para a tela e o tamanho original em pixels.
#[derive(Clone)]
pub struct Picture {
    pub image: Image,
    pub width: f32,
    pub height: f32,
}

#[derive(Default)]
pub struct Cache(HashMap<PathBuf, (SystemTime, Picture)>);

impl Cache {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// `max` limita a largura decodificada, para fotos grandes não pesarem na rolagem.
    pub fn load(&mut self, path: &Path, max: u32) -> Option<Picture> {
        let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
        if let Some((_, picture)) = self.0.get(path).filter(|c| c.0 == modified) {
            return Some(picture.clone());
        }
        let picture = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
            let image = Image::load_from_path(path).ok()?;
            let size = image.size();
            Picture { image, width: size.width as f32, height: size.height as f32 }
        } else {
            let mut picture = decode(path)?;
            let (width, height) = (picture.width() as f32, picture.height() as f32);
            if picture.width() > max {
                picture = picture.thumbnail(max, u32::MAX);
            }
            Picture { image: Image::from_rgba8(buffer(&picture)), width, height }
        };
        if self.0.len() >= 24 {
            self.0.clear();
        }
        self.0.insert(path.to_owned(), (modified, picture.clone()));
        Some(picture)
    }
}

/// Miniatura quadrada para a galeria.
pub fn thumbnail(path: &Path, size: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let picture = decode(path)?;
    let side = picture.width().min(picture.height()).max(1);
    let square = picture.crop_imm((picture.width() - side) / 2, (picture.height() - side) / 2, side, side);
    Some(buffer(&square.thumbnail(size, size)))
}

/// Imagens mais recentes dentro das pastas dadas.
pub fn recent(roots: &[PathBuf], limit: usize) -> Vec<PathBuf> {
    let mut pending: Vec<(PathBuf, u8)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    while let Some((dir, depth)) = pending.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|n| !n.starts_with('.')) else { continue };
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && depth < 4 {
                pending.push((entry.path(), depth + 1));
            } else if kind.is_file() && crate::markdown::is_image(name) && !name.to_ascii_lowercase().ends_with(".svg") {
                if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                    found.push((modified, entry.path()));
                }
            }
        }
    }
    found.sort_by(|a, b| b.cmp(a));
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().take(limit).map(|f| f.1).collect()
}
