//! "How the Engine works": a few guides for those who like to look inside, in plain words. The Lua reference is
//! `docs/lua.md`, the one makers' reference, which the local MCP hands to the maker's AI as its guide as well, so the
//! Help, the MCP and the runtime cannot drift apart.

use crate::theme;
use egui::{RichText, Ui};

pub const GUIDES: [(&str, &str); 6] = [
    ("Making a game", include_str!("../help/making-a-game.md")),
    ("Sharing it", include_str!("../help/sharing.md")),
    ("Taking it elsewhere", include_str!("../help/exporting.md")),
    ("Your files", include_str!("../help/files.md")),
    ("Plugins", include_str!("../help/plugins.md")),
    ("Lua reference", crate::mcp::LUA_MD),
];

/// A guide in the language chosen, where it is written in it (German has the ones a maker reads); else in English.
pub fn guide(language: &str, i: usize) -> &'static str {
    match (language, i) {
        ("de", 0) => include_str!("../help/de/making-a-game.md"),
        ("de", 1) => include_str!("../help/de/sharing.md"),
        ("de", 2) => include_str!("../help/de/exporting.md"),
        ("de", 3) => include_str!("../help/de/files.md"),
        _ => GUIDES[i].1,
    }
}

/// Inline marks: **bold** and `code` become plain words in the right style.
fn inline(ui: &mut Ui, line: &str) {
    let width = ui.available_width().min(760.0);
    inline_in(ui, line, width, false);
}

/// The same, wrapped at `width`; `head`: all of it bold (a table's head).
fn inline_in(ui: &mut Ui, line: &str, width: f32, head: bool) {
    let mut job = egui::text::LayoutJob::default();
    let strong = egui::TextFormat { font_id: egui::FontId::new(15.0, egui::FontFamily::Name("bold".into())), color: theme::TEXT.now(), ..Default::default() };
    let body = if head { strong.clone() } else { egui::TextFormat { font_id: egui::FontId::proportional(15.0), color: theme::TEXT.now(), ..Default::default() } };
    let code = egui::TextFormat { font_id: egui::FontId::monospace(13.5), color: theme::SKY.now(), background: theme::WELL.now(), ..Default::default() };
    let mut rest = line;
    // (a section without letters at the beginning of a line would keep the whole line from being wrapped)
    let put = |job: &mut egui::text::LayoutJob, words: &str, how: &egui::TextFormat| {
        if !words.is_empty() {
            job.append(words, 0.0, how.clone());
        }
    };
    while !rest.is_empty() {
        let b = rest.find("**");
        let c = rest.find('`');
        match (b, c) {
            (Some(i), c) if c.is_none_or(|c| i < c) => {
                put(&mut job, &rest[..i], &body);
                let after = &rest[i + 2..];
                let end = after.find("**").unwrap_or(after.len());
                put(&mut job, &after[..end], &strong);
                rest = after.get(end + 2..).unwrap_or("");
            }
            (_, Some(i)) => {
                put(&mut job, &rest[..i], &body);
                let after = &rest[i + 1..];
                let end = after.find('`').unwrap_or(after.len());
                put(&mut job, &after[..end], &code);
                rest = after.get(end + 1..).unwrap_or("");
            }
            _ => {
                put(&mut job, rest, &body);
                rest = "";
            }
        }
    }
    job.wrap.max_width = width;
    ui.add(egui::Label::new(job).wrap());
}

/// A table's cells, or None for its line under the head (`|---|---|`).
fn cells(line: &str) -> Option<Vec<String>> {
    let l = line.trim();
    let l = l.strip_prefix('|').unwrap_or(l);
    let l = l.strip_suffix('|').unwrap_or(l);
    let cells: Vec<String> = l.split('|').map(|c| c.trim().to_string()).collect();
    let rule = cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')));
    (!rule).then_some(cells)
}

/// A table: its first row the head, in bold; the last column wraps, the others are names and numbers.
fn table(ui: &mut Ui, rows: &[Vec<String>], n: usize) {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return;
    }
    let whole = ui.available_width().min(760.0);
    let last = if cols == 1 { whole } else { (whole * 0.6).max(220.0) };
    let other = ((whole - last) / (cols - 1).max(1) as f32).max(90.0);
    egui::Grid::new(("help-table", n)).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
        for (i, row) in rows.iter().enumerate() {
            for j in 0..cols {
                let w = if j + 1 == cols { last } else { other };
                inline_in(ui, row.get(j).map_or("", String::as_str), w, i == 0);
            }
            ui.end_row();
        }
    });
    ui.add_space(6.0);
}

/// What a guide is made of, as it is read: a paragraph, a point of a list (its lines joined), a table.
enum Block {
    None,
    Para(String),
    /// its sign, a dot or a number, and its words
    Point(String, String),
    Table(Vec<Vec<String>>),
}

pub fn show(ui: &mut Ui, md: &str) {
    let mut code: Option<String> = None;
    let mut block = Block::None;
    let mut tables = 0;
    let mut flush = |ui: &mut Ui, block: &mut Block| {
        match std::mem::replace(block, Block::None) {
            Block::Para(p) if !p.trim().is_empty() => {
                inline(ui, p.trim());
                ui.add_space(4.0);
            }
            Block::Point(sign, b) => {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(sign).color(theme::GOLD));
                    let width = ui.available_width().min(736.0);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        inline_in(ui, b.trim(), width, false);
                    });
                });
            }
            Block::Table(rows) => {
                tables += 1;
                table(ui, &rows, tables);
            }
            _ => {}
        }
    };
    for line in md.lines() {
        if let Some(c) = &mut code {
            if line.starts_with("```") {
                egui::Frame::new().fill(theme::WELL.now()).inner_margin(10).show(ui, |ui| {
                    ui.set_width(ui.available_width().min(760.0));
                    ui.label(RichText::new(c.trim_end()).monospace().size(13.0));
                });
                ui.add_space(4.0);
                code = None;
            } else {
                c.push_str(line);
                c.push('\n');
            }
            continue;
        }
        if line.starts_with("```") {
            flush(ui, &mut block);
            code = Some(String::new());
        } else if let Some(h) = line.strip_prefix("# ") {
            flush(ui, &mut block);
            ui.label(theme::bold(h, 24.0));
        } else if let Some(h) = line.strip_prefix("## ") {
            flush(ui, &mut block);
            ui.add_space(6.0);
            ui.label(theme::bold(h, 18.0));
        } else if let Some(h) = line.strip_prefix("### ") {
            flush(ui, &mut block);
            ui.label(theme::bold(h, 15.5));
        } else if let Some(q) = line.strip_prefix("> ") {
            flush(ui, &mut block);
            egui::Frame::new().fill(theme::RISE.now()).inner_margin(8).show(ui, |ui| inline(ui, q));
        } else if let Some(b) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            flush(ui, &mut block);
            block = Block::Point("•".into(), b.to_string());
        } else if let Some((n, b)) = line.split_once(". ").filter(|(n, _)| n.len() < 3 && n.chars().all(|c| c.is_ascii_digit())) {
            flush(ui, &mut block);
            block = Block::Point(format!("{n}."), b.to_string());
        } else if line.trim_start().starts_with('|') {
            if !matches!(block, Block::Table(_)) {
                flush(ui, &mut block);
                block = Block::Table(vec![]);
            }
            if let (Block::Table(rows), Some(c)) = (&mut block, cells(line)) {
                rows.push(c);
            }
        } else if line.trim().is_empty() {
            flush(ui, &mut block);
        } else {
            // (a line that goes on a point of a list, or a paragraph)
            match &mut block {
                Block::Point(_, b) | Block::Para(b) => {
                    b.push(' ');
                    b.push_str(line.trim());
                }
                Block::Table(_) => {
                    flush(ui, &mut block);
                    block = Block::Para(line.to_string());
                }
                Block::None => block = Block::Para(line.to_string()),
            }
        }
    }
    flush(ui, &mut block);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a German guide calls a button is what stands on it.
    #[test]
    fn the_german_guides_name_the_buttons_as_they_are() {
        let words = crate::i18n::all().into_iter().find(|(l, _)| *l == "de").expect("German").1;
        let guides: Vec<&str> = (0..4).map(|i| super::guide("de", i)).collect();
        for g in guides {
            assert!(g.starts_with("# ") && !g.contains("Your"), "not German: {}", &g[..60]);
            for named in g.split("**").skip(1).step_by(2).filter(|n| !n.ends_with('.') && *n != "Spiel") {
                assert!(words.values().any(|w| w.trim_end_matches(':') == named) || crate::app::View::Export.name() == named, "no button is called “{named}”");
            }
        }
    }

    #[test]
    fn tables_read_their_cells() {
        assert_eq!(cells("| field | what |"), Some(vec!["field".to_string(), "what".to_string()]));
        assert_eq!(cells("|---|:---:|"), None);
        assert_eq!(cells("| | Studio | +10 GB |"), Some(vec![String::new(), "Studio".into(), "+10 GB".into()]));
    }
}
