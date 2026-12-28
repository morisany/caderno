//! Divide o Markdown em blocos; o negrito, itálico etc. ficam com o Slint.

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
}

#[derive(Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    /// Linha de origem, usada para marcar tarefas.
    pub line: usize,
    /// Nível de recuo das listas.
    pub indent: usize,
}

fn classify(line: &str) -> (Kind, &str) {
    let t = line.trim_start();
    for (prefix, kind) in [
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
        ("> ", Kind::Quote),
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return (kind, rest);
        }
    }
    if matches!(t.trim_end(), "---" | "***") {
        return (Kind::Rule, "");
    }
    (Kind::Paragraph, t)
}

/// Quantas linhas o cabeçalho YAML (propriedades do Obsidian) ocupa.
fn front_matter(src: &str) -> usize {
    let mut lines = src.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return 0;
    }
    lines.position(|l| l.trim_end() == "---").map_or(0, |i| i + 2)
}

fn block(kind: Kind, text: String, line: usize) -> Block {
    Block { kind, text, line, indent: 0 }
}

pub fn parse(src: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut code: Option<(usize, Vec<&str>)> = None;
    for (n, line) in src.lines().enumerate().skip(front_matter(src)) {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some((start, lines)) => out.push(block(Kind::Code, lines.join("\n"), start)),
                None => code = Some((n, Vec::new())),
            }
        } else if let Some((_, lines)) = code.as_mut() {
            lines.push(line);
        } else if line.trim_start().starts_with('|') {
            // Tabelas aparecem alinhadas, em fonte monoespaçada.
            match out.last_mut() {
                Some(b) if b.kind == Kind::Code && b.line + b.text.lines().count() == n => {
                    b.text.push('\n');
                    b.text.push_str(line);
                }
                _ => out.push(block(Kind::Code, line.into(), n)),
            }
        } else if !line.trim().is_empty() {
            let (kind, text) = classify(line);
            let spaces: usize = line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum();
            out.push(Block { kind, text: text.to_owned(), line: n, indent: (spaces / 2).min(6) });
        }
    }
    if let Some((start, lines)) = code {
        out.push(block(Kind::Code, lines.join("\n"), start));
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
                    // Anexos incorporados: mostra só o nome.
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
    for block in parse(src).iter().filter(|b| b.kind != Kind::Code) {
        for word in block.text.split_whitespace() {
            if let Some(rest) = word.strip_prefix('#') {
                add_tag(&mut found, rest);
            }
        }
    }
    found
}

/// `[[nota|apelido]]` vira só `apelido`.
fn aliases(text: &str) -> String {
    let mut parts = text.split("[[");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.split_once("]]") {
            Some((inner, tail)) => {
                out.push_str(inner.rsplit('|').next().unwrap_or(inner));
                out.push_str(tail);
            }
            None => out.push_str(part),
        }
    }
    out
}

/// Texto limpo para o cartão da lista.
pub fn preview(src: &str) -> String {
    parse(src)
        .iter()
        .filter(|b| !b.text.is_empty() && !b.text.split_whitespace().all(|w| w.starts_with('#')))
        .take(3)
        .map(|b| aliases(&b.text).replace("**", "").replace(['*', '`'], ""))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocos_tags_e_tarefas() {
        let src = "# Título\n\n- [ ] a #casa\n```\n#nao\n```";
        let kinds: Vec<_> = parse(src).iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [Kind::H1, Kind::Task, Kind::Code]);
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
        assert!(slint::StyledText::from_markdown(&wikilinks(&blocks[0].text)).is_ok());
        assert!(toggle_task(src, 5).ends_with("- [x] x\r"));
    }
}
