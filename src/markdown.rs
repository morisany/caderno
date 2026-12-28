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

pub fn parse(src: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut code: Option<(usize, Vec<&str>)> = None;
    for (n, line) in src.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some((start, lines)) => out.push(Block { kind: Kind::Code, text: lines.join("\n"), line: start }),
                None => code = Some((n, Vec::new())),
            }
        } else if let Some((_, lines)) = code.as_mut() {
            lines.push(line);
        } else if !line.trim().is_empty() {
            let (kind, text) = classify(line);
            out.push(Block { kind, text: text.to_owned(), line: n });
        }
    }
    if let Some((start, lines)) = code {
        out.push(Block { kind: Kind::Code, text: lines.join("\n"), line: start });
    }
    out
}

pub fn toggle_task(src: &str, line: usize) -> String {
    src.split('\n')
        .enumerate()
        .map(|(n, l)| {
            if n != line {
                l.to_owned()
            } else if l.trim_start().starts_with("- [ ] ") {
                l.replacen("[ ]", "[x]", 1)
            } else {
                l.replacen("[x]", "[ ]", 1).replacen("[X]", "[ ]", 1)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `#palavra` fora de blocos de código. `# Título` não conta.
pub fn tags(src: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for block in parse(src).iter().filter(|b| b.kind != Kind::Code) {
        for word in block.text.split_whitespace() {
            let Some(rest) = word.strip_prefix('#') else { continue };
            let tag: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
            if tag.chars().any(char::is_alphabetic) && !found.contains(&tag) {
                found.push(tag);
            }
        }
    }
    found
}

/// Texto limpo para o cartão da lista.
pub fn preview(src: &str) -> String {
    parse(src)
        .iter()
        .filter(|b| !b.text.is_empty() && !b.text.split_whitespace().all(|w| w.starts_with('#')))
        .take(3)
        .map(|b| b.text.replace("**", "").replace(['*', '`'], ""))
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
}
