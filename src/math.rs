//! Fórmulas LaTeX: imagem com o RaTeX (compatível com KaTeX) e versão em texto para os cartões.

use ratex_layout::{layout, to_display_list, LayoutOptions};
use ratex_render::{render_to_png, RenderOptions};
use ratex_types::{Color, MathStyle};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

pub struct Formula {
    pub image: Image,
    /// Medidas em pixels lógicos.
    pub width: f32,
    pub height: f32,
    pub baseline: f32,
}

const INK: Color = Color { r: 0.21, g: 0.21, b: 0.19, a: 1.0 };
const PADDING: f32 = 1.0;

/// `None` quando o LaTeX não é entendido.
pub fn render(latex: &str, display: bool, size: f32, scale: f32) -> Option<Formula> {
    // Conteúdo do usuário: um erro interno da biblioteca não pode fechar o app.
    std::panic::catch_unwind(|| {
        let nodes = ratex_parser::parse(latex.trim()).ok()?;
        let style = if display { MathStyle::Display } else { MathStyle::Text };
        let options = LayoutOptions { style, color: INK, ..Default::default() };
        let list = to_display_list(&layout(&nodes, &options));
        let png = render_to_png(
            &list,
            &RenderOptions {
                font_size: size,
                padding: PADDING,
                background_color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
                font_dir: String::new(),
                device_pixel_ratio: scale,
            },
        )
        .ok()?;
        let rgba = image::load_from_memory(&png).ok()?.into_rgba8();
        let (w, h) = rgba.dimensions();
        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), w, h);
        Some(Formula {
            image: Image::from_rgba8(buffer),
            width: w as f32 / scale,
            height: h as f32 / scale,
            baseline: PADDING + list.height as f32 * size,
        })
    })
    .ok()
    .flatten()
}

/// Aproximação em Unicode, só para o resumo dos cartões.
pub fn plain(latex: &str) -> String {
    let mut text = latex.to_owned();
    for (from, to) in [
        ("\\mathbb{N}", "ℕ"), ("\\mathbb{Z}", "ℤ"), ("\\mathbb{Q}", "ℚ"), ("\\mathbb{R}", "ℝ"), ("\\mathbb{C}", "ℂ"),
        ("\\alpha", "α"), ("\\beta", "β"), ("\\gamma", "γ"), ("\\delta", "δ"), ("\\Delta", "Δ"), ("\\varepsilon", "ε"),
        ("\\epsilon", "ε"), ("\\theta", "θ"), ("\\lambda", "λ"), ("\\mu", "μ"), ("\\pi", "π"), ("\\sigma", "σ"),
        ("\\infty", "∞"), ("\\leq", "≤"), ("\\geq", "≥"), ("\\le", "≤"), ("\\ge", "≥"), ("\\neq", "≠"), ("\\approx", "≈"),
        ("\\notin", "∉"), ("\\in", "∈"), ("\\subset", "⊂"), ("\\cup", "∪"), ("\\cap", "∩"), ("\\forall", "∀"),
        ("\\exists", "∃"), ("\\Rightarrow", "⇒"), ("\\to", "→"), ("\\times", "×"), ("\\cdot", "·"), ("\\pm", "±"),
        ("\\sqrt", "√"), ("\\sum", "∑"), ("\\int", "∫"), ("\\left", ""), ("\\right", ""), ("\\frac", ""),
        ("}{", "/"), ("^2", "²"), ("^3", "³"), ("_0", "₀"), ("_1", "₁"), ("_2", "₂"),
    ] {
        text = text.replace(from, to);
    }
    text.replace(['{', '}', '\\'], "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_comuns_viram_imagem() {
        for latex in [
            "\\mathbb{Q}",
            "\\frac{a}{b} + \\sqrt{x^2+1}",
            "|x - a| < \\varepsilon",
            "\\lim_{x \\to \\infty} \\frac{1}{x} = 0",
            "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}",
            "\\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}",
            "\\forall x \\in \\mathbb{R},\\ \\exists n \\in \\mathbb{N}: n > x",
            "\\int_a^b f(x)\\,dx",
        ] {
            let f = render(latex, true, 21.0, 2.0).unwrap_or_else(|| panic!("{latex}"));
            assert!(f.width > 5.0 && f.height > 5.0, "{latex}");
            assert!(f.baseline > 0.0 && f.baseline <= f.height + 1.0, "{latex}");
        }
        assert!(render("\\comandoinexistente{", false, 21.0, 2.0).is_none());
    }
}
