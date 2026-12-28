//! Divide o Markdown em blocos e cada bloco em trechos com estilo.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind {
    Paragraph,
    H1,
    H2,
    H3,
    Bullet,
    Task,
    Done,
    Quote,
    Code,
    Rule,
    Math,
    Image,
    Numbered,
    Blank,
}

#[derive(Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    /// Linha de origem, usada para marcar tarefas.
    pub line: usize,
    /// Nível de recuo das listas.
    pub indent: usize,
    /// Número das listas ordenadas.
    pub marker: String,
    /// Largura pedida para uma imagem (`|300`).
    pub width: Option<u32>,
}

fn block(kind: Kind, text: impl Into<String>, line: usize) -> Block {
    Block { kind, text: text.into(), line, indent: 0, marker: String::new(), width: None }
}

fn classify(line: &str) -> (Kind, String, &str) {
    let t = line.trim_start();
    for (prefix, kind) in [
        ("###### ", Kind::H3),
        ("##### ", Kind::H3),
        ("#### ", Kind::H3),
        ("### ", Kind::H3),
        ("## ", Kind::H2),
        ("# ", Kind::H1),
        ("- [ ] ", Kind::Task),
        ("- [x] ", Kind::Done),
        ("- [X] ", Kind::Done),
        ("* [ ] ", Kind::Task),
        ("* [x] ", Kind::Done),
        ("- ", Kind::Bullet),
        ("* ", Kind::Bullet),
        ("+ ", Kind::Bullet),
        (">", Kind::Quote),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return (kind, String::new(), rest.trim_start());
        }
    }
    let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if (1..=9).contains(&digits) {
        if let Some(rest) = t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") ")) {
            return (Kind::Numbered, format!("{}.", &t[..digits]), rest);
        }
    }
    if matches!(t.trim_end(), "---" | "***" | "___") {
        return (Kind::Rule, String::new(), "");
    }
    (Kind::Paragraph, String::new(), t)
}

/// Quantas linhas o cabeçalho YAML (propriedades do Obsidian) ocupa.
fn front_matter(src: &str) -> usize {
    let mut lines = src.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return 0;
    }
    lines.position(|l| l.trim_end() == "---").map_or(0, |i| i + 2)
}

pub fn is_image(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg"))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(a), Some(b)) => {
                out.push((a * 16 + b) as u8);
                i += 3;
            }
            (b, ..) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn width_hint(part: &str) -> Option<u32> {
    part.split('x').next()?.trim().parse().ok().filter(|w| *w > 0)
}

/// Imagem no começo de `s`: (alvo, largura, bytes consumidos).
fn image_at(s: &str) -> Option<(String, Option<u32>, usize)> {
    if let Some(rest) = s.strip_prefix("![[") {
        let end = rest.find("]]")?;
        let mut parts = rest[..end].split('|');
        let target = parts.next()?.split('#').next()?.trim().trim_end_matches('\\');
        let width = parts.filter_map(width_hint).next();
        return is_image(target).then(|| (target.to_owned(), width, end + 5));
    }
    let rest = s.strip_prefix("![")?;
    let middle = rest.find("](")?;
    let alt = &rest[..middle];
    let url = &rest[middle + 2..];
    let mut depth = 0;
    let end = url.char_indices().find_map(|(i, c)| match c {
        '(' => {
            depth += 1;
            None
        }
        ')' if depth == 0 => Some(i),
        ')' => {
            depth -= 1;
            None
        }
        _ => None,
    })?;
    let mut target = url[..end].trim();
    if let Some((before, _)) = target.split_once(" \"") {
        target = before;
    }
    let target = percent_decode(target.trim_start_matches('<').trim_end_matches('>'));
    let width = alt.rsplit_once('|').and_then(|(_, w)| width_hint(w)).or_else(|| width_hint(alt).filter(|_| alt.chars().all(|c| c.is_ascii_digit())));
    let consumed = 2 + middle + 2 + end + 1;
    (!target.contains("://") && is_image(&target)).then_some((target, width, consumed))
}

/// Separa as imagens do texto ao redor, ignorando trechos de código.
fn push_line(out: &mut Vec<Block>, first: Block) {
    let text = first.text.clone();
    let bytes = text.as_bytes();
    let (mut last, mut i, mut code) = (0, 0, false);
    let mut pending = Some(first);
    let push_text = |out: &mut Vec<Block>, pending: &mut Option<Block>, part: &str, line: usize| {
        if let Some(mut b) = pending.take() {
            if !part.trim().is_empty() {
                b.text = part.trim().to_owned();
                out.push(b);
            }
        } else if !part.trim().is_empty() {
            out.push(block(Kind::Paragraph, part.trim(), line));
        }
    };
    let line = pending.as_ref().map_or(0, |b| b.line);
    while i < bytes.len() {
        if bytes[i] == b'`' {
            code = !code;
        } else if !code && bytes[i] == b'!' {
            if let Some((target, width, len)) = image_at(&text[i..]) {
                push_text(out, &mut pending, &text[last..i], line);
                out.push(Block { width, ..block(Kind::Image, target, line) });
                i += len;
                last = i;
                continue;
            }
        }
        i += 1;
    }
    if last == 0 {
        out.extend(pending);
    } else {
        push_text(out, &mut pending, &text[last..], line);
    }
}

/// `> [!note] Título` (destaques do Obsidian) vira um título em negrito.
fn callout(text: &str) -> String {
    let Some((kind, title)) = text.strip_prefix("[!").and_then(|r| r.split_once(']')) else { return text.into() };
    let title = title.trim_start_matches(['+', '-']).trim();
    if title.is_empty() {
        let mut chars = kind.chars();
        let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        format!("**{first}{}**", chars.as_str())
    } else {
        format!("**{title}**")
    }
}

pub fn parse(src: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut code: Option<(usize, Vec<&str>)> = None;
    let mut math: Option<(usize, String)> = None;
    let mut blank = false;
    for (n, line) in src.lines().enumerate().skip(front_matter(src)) {
        let t = line.trim_start();
        if let Some((start, lines)) = code.as_mut() {
            if t.starts_with("```") {
                out.push(block(Kind::Code, lines.join("\n"), *start));
                code = None;
            } else {
                lines.push(line);
            }
            continue;
        }
        if let Some((start, text)) = math.as_mut() {
            match line.trim_end().strip_suffix("$$") {
                Some(end) => {
                    text.push_str(end);
                    out.push(block(Kind::Math, text.trim(), *start));
                    math = None;
                }
                None => {
                    text.push_str(line);
                    text.push('\n');
                }
            }
            continue;
        }
        if t.is_empty() {
            blank = true;
            continue;
        }
        if blank && !out.is_empty() {
            out.push(block(Kind::Blank, "", n));
        }
        blank = false;

        if t.starts_with("```") {
            code = Some((n, Vec::new()));
        } else if let Some(rest) = t.strip_prefix("$$").map(str::trim_end).filter(|r| !r.contains("$$") || r.ends_with("$$")) {
            match rest.strip_suffix("$$") {
                Some(inner) => out.push(block(Kind::Math, inner.trim(), n)),
                None => math = Some((n, format!("{rest}\n"))),
            }
        } else if t.starts_with('|') {
            // Tabelas aparecem alinhadas, em fonte monoespaçada.
            match out.last_mut() {
                Some(b) if b.kind == Kind::Code && b.line + b.text.lines().count() == n => {
                    b.text.push('\n');
                    b.text.push_str(line);
                }
                _ => out.push(block(Kind::Code, line, n)),
            }
        } else {
            let (kind, marker, text) = classify(line);
            let spaces: usize = line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum();
            let text = if kind == Kind::Quote { callout(text) } else { text.to_owned() };
            push_line(&mut out, Block { indent: (spaces / 2).min(6), marker, ..block(kind, text, n) });
        }
    }
    if let Some((start, lines)) = code {
        out.push(block(Kind::Code, lines.join("\n"), start));
    }
    if let Some((start, text)) = math {
        out.push(block(Kind::Math, text.trim(), start));
    }
    out
}

/// Trecho de uma linha: texto comum ou fórmula.
#[derive(Debug, PartialEq)]
pub enum Span<'a> {
    Text(&'a str),
    Math(&'a str, bool),
}

/// Separa `$fórmulas$` seguindo as regras do Obsidian, para "R$ 10" não virar fórmula.
pub fn spans(text: &str) -> Vec<Span<'_>> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut last, mut i, mut code) = (0, 0, false);
    while i < b.len() {
        let mut found = None;
        match b[i] {
            b'`' => code = !code,
            b'\\' if !code => i += 1,
            b'$' if !code && b.get(i + 1) == Some(&b'$') => {
                if let Some(len) = text[i + 2..].find("$$").filter(|l| *l > 0) {
                    found = Some((i + 2, i + 2 + len, i + len + 4, true));
                } else {
                    i += 1;
                }
            }
            b'$' if !code && b.get(i + 1).is_some_and(|c| !c.is_ascii_whitespace()) => {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'$' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                let closes = j < b.len() && !b[j - 1].is_ascii_whitespace() && !b.get(j + 1).is_some_and(u8::is_ascii_digit);
                if closes {
                    found = Some((i + 1, j, j + 1, false));
                }
            }
            _ => {}
        }
        match found {
            Some((start, end, next, display)) => {
                if last < i {
                    out.push(Span::Text(&text[last..i]));
                }
                out.push(Span::Math(&text[start..end], display));
                i = next;
                last = next;
            }
            None => i += 1,
        }
    }
    if last < text.len() {
        out.push(Span::Text(&text[last..]));
    }
    out
}

/// Transforma `[[nota|apelido]]` em um link comum, fora de trechos de código.
pub fn wikilinks(text: &str) -> String {
    text.split('`')
        .enumerate()
        .map(|(i, part)| {
            if i % 2 == 1 {
                return part.to_owned();
            }
            let mut out = String::new();
            let mut rest = part;
            while let Some((before, after)) = rest.split_once("[[") {
                let Some((inner, tail)) = after.split_once("]]") else { break };
                let (target, alias) = inner.split_once('|').unwrap_or((inner, inner));
                let target = target.split('#').next().unwrap_or("").trim();
                match before.strip_suffix('!') {
                    // Outras notas e anexos incorporados: mostra o nome.
                    Some(b) => out.push_str(&format!("{b}📎 {alias}")),
                    None => out.push_str(&format!("{before}[{alias}](<wiki:{target}>)")),
                }
                rest = tail;
            }
            out + rest
        })
        .collect::<Vec<_>>()
        .join("`")
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub highlight: bool,
    pub link: String,
}

#[derive(Debug, PartialEq)]
pub enum Run {
    Text(String, Style),
    Math(String, bool),
}

const FORMULA: u32 = 0xE000;
const MARK: char = '\u{F8FF}';

/// Interpreta negrito, itálico, código, links, ==destaque== e fórmulas de uma linha.
pub fn runs(text: &str) -> Vec<Run> {
    // As fórmulas saem antes, para o Markdown não mexer em `_` e `\`.
    let mut formulas = Vec::new();
    let mut plain = String::new();
    for span in spans(text) {
        match span {
            Span::Text(t) => plain.push_str(t),
            Span::Math(latex, display) => {
                plain.extend(char::from_u32(FORMULA + formulas.len() as u32));
                formulas.push((latex.to_owned(), display));
            }
        }
    }
    let marked = wikilinks(&plain)
        .split('`')
        .enumerate()
        .map(|(i, p)| if i % 2 == 0 && p.matches("==").count() >= 2 { p.replace("==", &MARK.to_string()) } else { p.to_owned() })
        .collect::<Vec<_>>()
        .join("`");

    let mut out = Vec::new();
    let mut style = Style::default();
    let push = |out: &mut Vec<Run>, text: &str, style: &Style| {
        let mut current = String::new();
        for c in text.chars() {
            match (c as u32).checked_sub(FORMULA).and_then(|i| formulas.get(i as usize)) {
                Some((latex, display)) => {
                    if !current.is_empty() {
                        out.push(Run::Text(std::mem::take(&mut current), style.clone()));
                    }
                    out.push(Run::Math(latex.clone(), *display));
                }
                None => current.push(c),
            }
        }
        if !current.is_empty() {
            out.push(Run::Text(current, style.clone()));
        }
    };
    for event in Parser::new_ext(&marked, Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(Tag::Strong) => style.bold = true,
            Event::End(TagEnd::Strong) => style.bold = false,
            Event::Start(Tag::Emphasis) => style.italic = true,
            Event::End(TagEnd::Emphasis) => style.italic = false,
            Event::Start(Tag::Strikethrough) => style.strike = true,
            Event::End(TagEnd::Strikethrough) => style.strike = false,
            Event::Start(Tag::Link { dest_url, .. }) => style.link = dest_url.into_string(),
            Event::End(TagEnd::Link) => style.link.clear(),
            Event::Code(t) => push(&mut out, &t, &Style { code: true, ..style.clone() }),
            Event::SoftBreak | Event::HardBreak => push(&mut out, " ", &style),
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                for (i, part) in t.split(MARK).enumerate() {
                    if i > 0 {
                        style.highlight = !style.highlight;
                    }
                    push(&mut out, part, &style);
                }
            }
            _ => {}
        }
    }
    out
}

pub fn toggle_task(src: &str, line: usize) -> String {
    src.split('\n')
        .enumerate()
        .map(|(n, l)| {
            if n != line {
                l.to_owned()
            } else if l.trim_start().get(1..6) == Some(" [ ] ") {
                l.replacen("[ ]", "[x]", 1)
            } else {
                l.replacen("[x]", "[ ]", 1).replacen("[X]", "[ ]", 1)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn add_tag(found: &mut Vec<String>, raw: &str) {
    let tag: String = raw.chars().take_while(|c| c.is_alphanumeric() || "_-/".contains(*c)).collect();
    if tag.chars().any(char::is_alphabetic) && !found.contains(&tag) {
        found.push(tag);
    }
}

/// `#palavra` no texto e a propriedade `tags` do cabeçalho.
pub fn tags(src: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_tags = false;
    for line in src.lines().take(front_matter(src)) {
        let value = if let Some(v) = line.strip_prefix("tags:") {
            in_tags = true;
            v
        } else if in_tags && line.trim_start().starts_with("- ") {
            &line.trim_start()[2..]
        } else {
            in_tags = false;
            continue;
        };
        for tag in value.split([',', ' ', '[', ']', '"', '\'', '#']).filter(|t| !t.is_empty()) {
            add_tag(&mut found, tag);
        }
    }
    for block in parse(src).iter().filter(|b| !matches!(b.kind, Kind::Code | Kind::Math | Kind::Image)) {
        for span in spans(&block.text) {
            let Span::Text(text) = span else { continue };
            for word in text.split_whitespace() {
                if let Some(rest) = word.strip_prefix('#') {
                    add_tag(&mut found, rest);
                }
            }
        }
    }
    found
}

/// Texto limpo para o cartão da lista.
pub fn preview(src: &str) -> String {
    parse(src)
        .iter()
        .filter(|b| !matches!(b.kind, Kind::Image | Kind::Math | Kind::Blank | Kind::Rule))
        .filter(|b| !b.text.is_empty() && !b.text.split_whitespace().all(|w| w.starts_with('#')))
        .take(3)
        .map(|b| {
            if b.kind == Kind::Code {
                return b.text.lines().next().unwrap_or_default().to_owned();
            }
            runs(&b.text)
                .into_iter()
                .map(|r| match r {
                    Run::Text(t, _) => t,
                    Run::Math(latex, _) => crate::math::plain(&latex),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Kind> {
        parse(src).iter().map(|b| b.kind).collect()
    }

    #[test]
    fn blocos_tags_e_tarefas() {
        let src = "# Título\n\n- [ ] a #casa\n```\n#nao\n```";
        assert_eq!(kinds(src), [Kind::H1, Kind::Blank, Kind::Task, Kind::Code]);
        assert_eq!(tags(src), ["casa"]);
        assert!(toggle_task(src, 2).contains("- [x] a"));
        assert_eq!(toggle_task(&toggle_task(src, 2), 2), src);
    }

    #[test]
    fn coisas_do_obsidian() {
        let src = "---\ntags:\n  - aula/bio\n---\nVeja [[Célula|a célula]]\r\n  - [ ] x\r";
        assert_eq!(tags(src), ["aula/bio"]);
        assert!(preview(src).starts_with("Veja a célula"));
        let blocks = parse(src);
        assert_eq!((blocks[0].line, blocks[1].indent), (4, 1));
        assert_eq!(wikilinks(&blocks[0].text), "Veja [a célula](<wiki:Célula>)");
        assert!(toggle_task(src, 5).ends_with("- [x] x\r"));
    }

    #[test]
    fn matematica_sem_confundir_com_dinheiro() {
        assert_eq!(spans("em $\\mathbb{Q}$ : ok"), [Span::Text("em "), Span::Math("\\mathbb{Q}", false), Span::Text(" : ok")]);
        for money in ["R$ 50 e R$ 30", "R$50 e R$30", "custa \\$5$", "`$x$`"] {
            assert_eq!(spans(money), [Span::Text(money)], "{money}");
        }
        assert_eq!(kinds("$$\nx^2\n$$\n$$y$$"), [Kind::Math, Kind::Math]);
        assert_eq!(parse("$$\nx^2\n$$")[0].text, "x^2");
        assert_eq!(preview("Álgebra em $\\mathbb{R}$, $x^2$"), "Álgebra em ℝ, x²");
        let runs = runs("**a $x_1 + y_2$** ==b==");
        assert!(matches!(&runs[0], Run::Text(t, s) if t == "a " && s.bold));
        assert_eq!(runs[1], Run::Math("x_1 + y_2".into(), false));
        assert!(matches!(runs.last(), Some(Run::Text(t, s)) if t == "b" && s.highlight));
    }

    #[test]
    fn imagens() {
        let blocks = parse("veja ![[Pasted image 1.png|300]] aqui\n![](anexos/a%20b%20(1).jpg)\n![[Outra nota]]\n![x](http://a/b.png)");
        let got: Vec<_> = blocks.iter().map(|b| (b.kind, b.text.as_str(), b.width)).collect();
        assert_eq!(got[0], (Kind::Paragraph, "veja", None));
        assert_eq!(got[1], (Kind::Image, "Pasted image 1.png", Some(300)));
        assert_eq!(got[2], (Kind::Paragraph, "aqui", None));
        assert_eq!(got[3], (Kind::Image, "anexos/a b (1).jpg", None));
        assert_eq!(got[4].0, Kind::Paragraph);
        assert_eq!(got[5].0, Kind::Paragraph);
    }
}
