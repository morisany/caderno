//! Quebra as linhas do texto em cima das pautas, com fórmulas no meio das frases.

use crate::{markdown::{Run, Style}, math, Piece};
use std::sync::LazyLock;
use ttf_parser::Face;

/// Distância entre pautas.
pub const GRID: f32 = 30.0;
/// Linha de base do texto dentro de cada pauta (igual à do editor).
pub const BASE: f32 = 20.93;
pub const BODY: f32 = 19.0;
const ASCENT: f32 = 1.024;
const LINE: f32 = 1.424;
const MONO_ADVANCE: f32 = 0.6;

static FACES: LazyLock<[Face<'static>; 4]> = LazyLock::new(|| {
    let face = |data: &'static [u8]| Face::parse(data, 0).expect("fonte embutida");
    [
        face(include_bytes!("../ui/fonts/CadernoSans-Regular.ttf")),
        face(include_bytes!("../ui/fonts/CadernoSans-Bold.ttf")),
        face(include_bytes!("../ui/fonts/CadernoSans-Italic.ttf")),
        face(include_bytes!("../ui/fonts/CadernoSans-BoldItalic.ttf")),
    ]
});

fn measure(text: &str, style: &Style, size: f32) -> f32 {
    if style.code {
        return text.chars().count() as f32 * MONO_ADVANCE * size;
    }
    let face = &FACES[usize::from(style.bold) + 2 * usize::from(style.italic)];
    text.chars()
        .map(|c| match face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)) {
            Some(advance) => advance as f32 / face.units_per_em() as f32,
            // Seletores de variação e junções de emoji não ocupam espaço.
            None if matches!(c as u32, 0xFE00..=0xFE0F | 0x200D) => 0.0,
            None if c as u32 >= 0x2600 => 1.25,
            None => 0.6,
        })
        .sum::<f32>()
        * size
}

struct Item {
    piece: Piece,
    style: Style,
    /// Há um espaço antes?
    space: bool,
    /// Para fórmulas: distância do topo à linha de base.
    baseline: f32,
}

fn text_item(text: &str, style: &Style, size: f32, space: bool) -> Item {
    let size = if style.code { size * 0.84 } else { size };
    let piece = Piece {
        w: measure(text, style, size),
        h: if style.code { size * 1.25 } else { size * LINE },
        text: text.into(),
        size,
        bold: style.bold,
        italic: style.italic,
        strike: style.strike,
        code: style.code,
        highlight: style.highlight,
        link: style.link.as_str().into(),
        ..Default::default()
    };
    Item { piece, style: style.clone(), space, baseline: size * if style.code { 0.95 } else { ASCENT } }
}

fn items(runs: Vec<Run>, size: f32, width: f32, scale: f32, bold: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let mut space = false;
    for run in runs {
        match run {
            Run::Text(text, mut style) => {
                style.bold |= bold;
                let mut rest = text.as_str();
                while !rest.is_empty() {
                    let word = rest.trim_start();
                    space |= word.len() < rest.len();
                    let end = word.find(char::is_whitespace).unwrap_or(word.len());
                    let mut word_left = &word[..end];
                    rest = &word[end..];
                    // Palavras maiores que a folha são cortadas.
                    while !word_left.is_empty() {
                        let mut cut = word_left.len();
                        while measure(&word_left[..cut], &style, size) > width {
                            let Some((i, _)) = word_left[..cut].char_indices().last().filter(|(i, _)| *i > 0) else { break };
                            cut = i;
                        }
                        items.push(text_item(&word_left[..cut], &style, size, space));
                        word_left = &word_left[cut..];
                        space = false;
                    }
                }
            }
            Run::Math(latex, display) => {
                match math::render(&latex, display, size * 1.12, scale) {
                    Some(f) => {
                        // Fórmulas largas demais encolhem para caber.
                        let k = (width / f.width).min(1.0);
                        let piece = Piece { w: f.width * k, h: f.height * k, picture: f.image, is_math: true, ..Default::default() };
                        items.push(Item { piece, style: Style::default(), space, baseline: f.baseline * k });
                    }
                    None => {
                        let style = Style { code: true, ..Default::default() };
                        items.push(text_item(&format!("${latex}$"), &style, size, space));
                    }
                }
                space = false;
            }
        }
    }
    items
}

/// Devolve os pedaços posicionados e a altura total, múltipla da pauta.
pub fn layout(runs: Vec<Run>, size: f32, width: f32, scale: f32, bold: bool) -> (Vec<Piece>, f32) {
    let width = width.max(60.0);
    let gap = measure(" ", &Style::default(), size);

    // Agrupa o que não tem espaço no meio, como "$x$," e quebra em linhas.
    let mut groups: Vec<Vec<Item>> = Vec::new();
    for item in items(runs, size, width, scale, bold) {
        match groups.last_mut() {
            Some(group) if !item.space => group.push(item),
            _ => groups.push(vec![item]),
        }
    }
    let mut lines: Vec<Vec<Item>> = vec![Vec::new()];
    let mut x = 0.0;
    for group in groups {
        let total: f32 = group.iter().map(|i| i.piece.w).sum();
        let space = if x > 0.0 { gap } else { 0.0 };
        if x > 0.0 && x + space + total > width {
            lines.push(Vec::new());
            x = 0.0;
        } else {
            x += space;
        }
        for mut item in group {
            if x > 0.0 && x + item.piece.w > width + 0.5 {
                lines.push(Vec::new());
                x = 0.0;
            }
            item.piece.x = x;
            x += item.piece.w;
            lines.last_mut().unwrap().push(item);
        }
    }

    let mut pieces: Vec<Piece> = Vec::new();
    let mut top = 0.0;
    for line in lines {
        // Linhas com fórmulas altas ocupam pautas inteiras a mais.
        let formulas = line.iter().filter(|i| i.piece.is_math);
        let above = formulas.clone().map(|i| i.baseline).fold(0.0, f32::max);
        let below = formulas.map(|i| i.piece.h - i.baseline).fold(0.0, f32::max);
        let extra = |need: f32, have: f32| ((need - have - 3.0) / GRID).ceil().max(0.0) * GRID;
        let extra_top = extra(above, BASE);
        let extra_bottom = extra(below, GRID - BASE);
        let baseline = top + extra_top + BASE;
        let mut merged: Option<(Piece, Style)> = None;
        for mut item in line {
            item.piece.y = baseline - item.baseline;
            // Junta palavras vizinhas de mesmo estilo em um único texto.
            let joins = merged.as_ref().is_some_and(|(_, style)| !item.piece.is_math && *style == item.style);
            if joins {
                let (piece, _) = merged.as_mut().unwrap();
                let space = if item.space { " " } else { "" };
                piece.text = format!("{}{space}{}", piece.text, item.piece.text).into();
                piece.w = item.piece.x + item.piece.w - piece.x;
                continue;
            }
            pieces.extend(merged.take().map(|m| m.0));
            if item.piece.is_math {
                pieces.push(item.piece);
            } else {
                merged = Some((item.piece, item.style));
            }
        }
        pieces.extend(merged.map(|m| m.0));
        top += extra_top + GRID + extra_bottom;
    }
    (pieces, top)
}

/// Blocos de código: linhas monoespaçadas cortadas na largura da folha.
pub fn code(text: &str, width: f32) -> (Vec<Piece>, f32) {
    let style = Style { code: true, ..Default::default() };
    let size = BODY * 0.78;
    let columns = ((width - 8.0) / (size * MONO_ADVANCE)).floor().max(8.0) as usize;
    let mut pieces = Vec::new();
    let mut row = 0;
    for line in text.lines().chain(text.is_empty().then_some("")) {
        let chars: Vec<char> = line.replace('\t', "    ").chars().collect();
        for chunk in chars.chunks(columns).chain(chars.is_empty().then_some(&[][..])) {
            let text: String = chunk.iter().collect();
            pieces.push(Piece {
                x: 4.0,
                y: row as f32 * 20.0 + 5.0,
                w: measure(&text, &style, size),
                h: size * 1.25,
                text: text.into(),
                size,
                code: true,
                ..Default::default()
            });
            row += 1;
        }
    }
    (pieces, ((row as f32 * 20.0 + 10.0) / GRID).ceil() * GRID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::runs;

    #[test]
    fn quebra_dentro_da_largura_e_nas_pautas() {
        let text = "Seja $\\frac{\\frac{a}{b}}{c}$ um número real, e **negrito** com umapalavragigantescaquenaocabenalinhadejeitonenhummesmo.";
        let (pieces, height) = layout(runs(text), BODY, 200.0, 2.0, false);
        assert!(pieces.iter().all(|p| p.x + p.w <= 201.0));
        assert!(pieces.iter().any(|p| p.is_math));
        assert_eq!(height % GRID, 0.0);
        assert!(height >= 4.0 * GRID);
        let (one, height) = layout(runs("duas palavras"), BODY, 300.0, 2.0, false);
        assert_eq!((one.len(), height), (1, GRID));
    }
}
