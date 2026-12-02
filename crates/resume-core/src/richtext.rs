//! A tiny Markdown subset used for descriptions and the profile summary.
//!
//! Supported syntax:
//!
//! * blank line → new paragraph
//! * `- item`, `* item` or `• item` → bullet list
//! * `1. item` → numbered list
//! * `**bold**`, `*italic*`, `[label](https://url)`
//!
//! The output is a structured tree that is handed to Typst as JSON, so user
//! text is never interpreted as Typst markup and needs no escaping.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Paragraph { spans: Vec<Span> },
    List { ordered: bool, items: Vec<Vec<Span>> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Span {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

enum Pending {
    None,
    Paragraph(Vec<String>),
    List { ordered: bool, items: Vec<String> },
}

pub fn parse(input: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut pending = Pending::None;

    let flush = |pending: &mut Pending, blocks: &mut Vec<Block>| {
        match std::mem::replace(pending, Pending::None) {
            Pending::None => {}
            Pending::Paragraph(lines) => {
                blocks.push(Block::Paragraph { spans: parse_inline(&lines.join(" ")) })
            }
            Pending::List { ordered, items } => blocks.push(Block::List {
                ordered,
                items: items.iter().map(|i| parse_inline(i)).collect(),
            }),
        }
    };

    for raw in input.lines() {
        let line = raw.trim();
        if line.is_empty() {
            flush(&mut pending, &mut blocks);
            continue;
        }

        if let Some((ordered, item)) = list_item(line) {
            match &mut pending {
                Pending::List { ordered: o, items } if *o == ordered => items.push(item.into()),
                _ => {
                    flush(&mut pending, &mut blocks);
                    pending = Pending::List { ordered, items: vec![item.into()] };
                }
            }
            continue;
        }

        // An indented line right after a list item continues that item.
        let indented = raw.starts_with("  ") || raw.starts_with('\t');
        match &mut pending {
            Pending::List { items, .. } if indented => {
                let last = items.last_mut().expect("list has at least one item");
                last.push(' ');
                last.push_str(line);
            }
            Pending::Paragraph(lines) => lines.push(line.into()),
            _ => {
                flush(&mut pending, &mut blocks);
                pending = Pending::Paragraph(vec![line.into()]);
            }
        }
    }
    flush(&mut pending, &mut blocks);
    blocks
}

fn list_item(line: &str) -> Option<(bool, &str)> {
    for marker in ["- ", "* ", "• ", "· "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some((false, rest.trim()));
        }
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits <= 3 {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some((true, rest.trim()));
        }
    }
    None
}

/// Parse inline formatting into flat spans.
pub fn parse_inline(input: &str) -> Vec<Span> {
    let mut out = Vec::new();
    inline_into(input, false, false, &mut out);
    merge_adjacent(out)
}

fn inline_into(s: &str, bold: bool, italic: bool, out: &mut Vec<Span>) {
    let mut text = String::new();
    let mut i = 0;
    let push_text = |text: &mut String, out: &mut Vec<Span>| {
        if !text.is_empty() {
            out.push(Span { text: std::mem::take(text), bold, italic, link: None });
        }
    };

    while i < s.len() {
        let rest = &s[i..];

        if let Some(inner) = rest.strip_prefix("**") {
            // In `***`, the closing `**` is the last two stars, so an italic
            // span nested at the end keeps its own closing star.
            let close = inner.find("**").map(|e| {
                if inner[e + 2..].starts_with('*') { e + 1 } else { e }
            });
            if let Some(end) = close.filter(|&e| e > 0) {
                push_text(&mut text, out);
                inline_into(&inner[..end], true, italic, out);
                i += 2 + end + 2;
                continue;
            }
        } else if let Some(inner) = rest.strip_prefix('*') {
            let starts_word = inner.chars().next().is_some_and(|c| !c.is_whitespace());
            if starts_word {
                if let Some(end) = find_single_star(inner) {
                    push_text(&mut text, out);
                    inline_into(&inner[..end], bold, true, out);
                    i += 1 + end + 1;
                    continue;
                }
            }
        } else if rest.starts_with('[') {
            if let Some((label, url, len)) = parse_link(rest) {
                push_text(&mut text, out);
                let mut spans = Vec::new();
                inline_into(label, bold, italic, &mut spans);
                for mut span in spans {
                    span.link = Some(url.to_string());
                    out.push(span);
                }
                i += len;
                continue;
            }
        } else if let Some(escaped) = rest.strip_prefix('\\') {
            if let Some(c) = escaped.chars().next().filter(|c| "*[]\\".contains(*c)) {
                text.push(c);
                i += 1 + c.len_utf8();
                continue;
            }
        }

        let c = rest.chars().next().expect("non-empty");
        text.push(c);
        i += c.len_utf8();
    }
    push_text(&mut text, out);
}

/// Find a closing `*` that is not part of `**` and not preceded by a space.
fn find_single_star(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'*' {
            if bytes.get(i + 1) == Some(&b'*') {
                i += 2;
                continue;
            }
            if i > 0 && !bytes[i - 1].is_ascii_whitespace() {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn parse_link(s: &str) -> Option<(&str, &str, usize)> {
    let close = s.find("](")?;
    let label = &s[1..close];
    if label.is_empty() || label.contains('[') {
        return None;
    }
    let after = &s[close + 2..];
    let end = after.find(')')?;
    let url = after[..end].trim();
    if url.is_empty() || url.contains(char::is_whitespace) {
        return None;
    }
    Some((label, url, close + 2 + end + 1))
}

fn merge_adjacent(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match out.last_mut() {
            Some(last)
                if last.bold == span.bold
                    && last.italic == span.italic
                    && last.link == span.link =>
            {
                last.text.push_str(&span.text)
            }
            _ => out.push(span),
        }
    }
    out
}

/// Plain text without formatting markers (used for summaries and search).
pub fn to_plain(input: &str) -> String {
    parse(input)
        .into_iter()
        .map(|b| match b {
            Block::Paragraph { spans } => spans.into_iter().map(|s| s.text).collect::<String>(),
            Block::List { items, .. } => items
                .into_iter()
                .map(|i| i.into_iter().map(|s| s.text).collect::<String>())
                .collect::<Vec<_>>()
                .join("; "),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Span {
        Span { text: text.into(), ..Default::default() }
    }

    #[test]
    fn paragraphs_and_lists() {
        let blocks = parse("Responsibilities:\n- One\n- Two\n  continued\n\nOutro");
        assert_eq!(
            blocks,
            vec![
                Block::Paragraph { spans: vec![plain("Responsibilities:")] },
                Block::List {
                    ordered: false,
                    items: vec![vec![plain("One")], vec![plain("Two continued")]]
                },
                Block::Paragraph { spans: vec![plain("Outro")] },
            ]
        );
    }

    #[test]
    fn ordered_list() {
        let blocks = parse("1. First\n2) Second");
        assert_eq!(
            blocks,
            vec![Block::List {
                ordered: true,
                items: vec![vec![plain("First")], vec![plain("Second")]]
            }]
        );
    }

    #[test]
    fn inline_formatting() {
        let spans = parse_inline("a **b *c*** and [site](https://x.dev) 2*3");
        assert_eq!(spans[0], plain("a "));
        assert_eq!(spans[1], Span { text: "b ".into(), bold: true, ..Default::default() });
        assert_eq!(
            spans[2],
            Span { text: "c".into(), bold: true, italic: true, ..Default::default() }
        );
        assert_eq!(spans[3], plain(" and "));
        assert_eq!(spans[4].link.as_deref(), Some("https://x.dev"));
        assert_eq!(spans[5], plain(" 2*3"));
    }

    #[test]
    fn unclosed_markers_are_literal() {
        assert_eq!(parse_inline("**oops"), vec![plain("**oops")]);
        assert_eq!(parse_inline("[x](no close"), vec![plain("[x](no close")]);
    }

    #[test]
    fn escapes() {
        assert_eq!(parse_inline(r"\*not italic\*"), vec![plain("*not italic*")]);
    }

    #[test]
    fn plain_text() {
        assert_eq!(to_plain("**Hi** there\n\n- a\n- b"), "Hi there\na; b");
    }
}
