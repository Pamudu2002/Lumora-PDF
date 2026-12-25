//! The comments of a document as threads, and exporting them as Markdown or CSV.

use std::collections::HashMap;
use std::fmt::Write as _;

use lumora_engine::{Annotation, AnnotationKind, DocId, EngineError, MarkupStyle, Rect};
use serde::{Deserialize, Serialize};

use crate::documents::Documents;

/// Longest quote kept, in characters.
const MAX_QUOTE: usize = 400;

/// Quotes already read, by annotation, with the areas they were read from.
pub(crate) type Quotes = HashMap<String, (Vec<Rect>, String)>;

/// An annotation with its replies.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    /// The annotation itself.
    pub annotation: Annotation,
    /// The text it marks, for highlights and the like; empty otherwise.
    pub quote: String,
    /// Replies in the order they were made, including replies to replies.
    pub replies: Vec<Annotation>,
    /// The review status set last: "Accepted", "Rejected", "Completed" or "Cancelled".
    pub status: Option<String>,
}

/// A file format for exported comments.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommentFormat {
    /// A readable list.
    Markdown,
    /// A table for spreadsheet programs.
    Csv,
    /// The format PDF programs exchange comments in.
    Xfdf,
}

/// Groups annotations (in page order) into threads, sorted by where they are on the page.
fn threads(annotations: Vec<Annotation>) -> Vec<Comment> {
    let parents: HashMap<String, String> = annotations
        .iter()
        .filter_map(|a| Some((a.id.clone(), a.reply_to.clone()?)))
        .collect();
    let known: Vec<String> = annotations.iter().map(|a| a.id.clone()).collect();
    // The comment a reply belongs to. Damaged files can have loops, so the climb is limited.
    let root = |id: &str| {
        let mut current = id;
        for _ in 0..parents.len() {
            match parents.get(current) {
                Some(parent) if known.contains(parent) => current = parent,
                _ => break,
            }
        }
        current.to_string()
    };
    let mut comments: Vec<Comment> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut replies = Vec::new();
    for annotation in annotations {
        let own = root(&annotation.id);
        if own == annotation.id || parents.contains_key(&own) {
            index.insert(annotation.id.clone(), comments.len());
            comments.push(Comment {
                annotation,
                quote: String::new(),
                replies: Vec::new(),
                status: None,
            });
        } else {
            replies.push((own, annotation));
        }
    }
    for (own, reply) in replies {
        let Some(comment) = index.get(&own).and_then(|i| comments.get_mut(*i)) else {
            continue;
        };
        match reply.state.as_deref() {
            Some("None") => comment.status = None,
            Some("Marked" | "Unmarked") => {}
            Some(state) => comment.status = Some(state.to_string()),
            None => comment.replies.push(reply),
        }
    }
    comments.sort_by(|a, b| {
        let key = |c: &Comment| (c.annotation.page, c.annotation.rect.y, c.annotation.rect.x);
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
    });
    comments
}

impl Documents {
    /// Every comment in a document, by page and position.
    pub fn comments(&self, id: DocId) -> Result<Vec<Comment>, EngineError> {
        let quotes = self.with_session(id, |s| s.quotes())?;
        let mut comments = threads(self.engine().all_annotations(id)?);
        let mut quotes = quotes.lock().unwrap_or_else(|e| e.into_inner());
        let mut current = Quotes::new();
        for comment in &mut comments {
            let annotation = &comment.annotation;
            let AnnotationKind::Markup { rects, .. } = &annotation.kind else {
                continue;
            };
            comment.quote = match quotes.remove(&annotation.id) {
                Some((areas, quote)) if areas == *rects => quote,
                _ => self
                    .engine()
                    .text_under(id, annotation.page, rects)
                    .map(|text| shortened(&text))
                    // A page whose text can't be read still has its comments.
                    .unwrap_or_default(),
            };
            current.insert(
                annotation.id.clone(),
                (rects.clone(), comment.quote.clone()),
            );
        }
        *quotes = current;
        Ok(comments)
    }

    /// The comments as the text of a file.
    pub fn export_comments(&self, id: DocId, format: CommentFormat) -> Result<String, EngineError> {
        if format == CommentFormat::Xfdf {
            return self.engine().export_xfdf(id);
        }
        let name = self.with_session(id, |s| s.summary().file_name)?;
        let comments = self.comments(id)?;
        Ok(match format {
            CommentFormat::Markdown => markdown(&name, &comments),
            CommentFormat::Csv | CommentFormat::Xfdf => csv(&comments),
        })
    }
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(MAX_QUOTE) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_string(),
    }
}

fn kind_label(kind: &AnnotationKind) -> &str {
    match kind {
        AnnotationKind::Markup { style, .. } => match style {
            MarkupStyle::Highlight => "Highlight",
            MarkupStyle::Underline => "Underline",
            MarkupStyle::StrikeOut => "Strike-out",
            MarkupStyle::Squiggly => "Squiggly underline",
        },
        AnnotationKind::Note { .. } => "Note",
        AnnotationKind::FreeText { .. } => "Text box",
        AnnotationKind::Ink { .. } => "Drawing",
        AnnotationKind::Square { .. } => "Rectangle",
        AnnotationKind::Circle { .. } => "Ellipse",
        AnnotationKind::Line { .. } => "Line",
        AnnotationKind::Polygon { .. } => "Polygon",
        AnnotationKind::PolyLine { .. } => "Connected lines",
        AnnotationKind::Stamp { .. } => "Stamp",
        AnnotationKind::Other { subtype } => subtype,
    }
}

/// An ISO time as "2026-12-25 14:03".
fn date(modified: Option<&str>) -> String {
    modified
        .unwrap_or_default()
        .chars()
        .take(16)
        .map(|c| if c == 'T' { ' ' } else { c })
        .collect()
}

/// Escapes what Markdown would format, and puts everything on lines starting with `prefix`.
fn markdown_text(text: &str, prefix: &str) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        out.push_str(prefix);
        for (i, c) in line.trim().chars().enumerate() {
            let starts_block = i == 0 && matches!(c, '#' | '>' | '-' | '+' | '=' | '~' | '|');
            if starts_block || matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '&') {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('\n');
    }
    out
}

fn markdown(file_name: &str, comments: &[Comment]) -> String {
    let mut out = format!("# Comments on {}", markdown_text(file_name, ""));
    let mut page = None;
    for comment in comments {
        let a = &comment.annotation;
        if page != Some(a.page) {
            page = Some(a.page);
            let _ = write!(out, "\n## Page {}\n\n", a.page + 1);
        }
        let mut facts = vec![format!("**{}**", kind_label(&a.kind))];
        facts.extend(
            a.author
                .iter()
                .map(|name| markdown_text(name, "").trim().to_string()),
        );
        facts.extend(Some(date(a.modified.as_deref())).filter(|d| !d.is_empty()));
        facts.extend(comment.status.clone());
        let _ = writeln!(out, "- {}", facts.join(" · "));
        if !comment.quote.is_empty() {
            let _ = write!(out, "\n{}\n", markdown_text(&comment.quote, "  > "));
        }
        out.push_str(&markdown_text(&a.contents, "  "));
        for reply in &comment.replies {
            let author = reply.author.as_deref().unwrap_or("Reply");
            let _ = write!(
                out,
                "  - **{}:**\n{}",
                markdown_text(author, "").trim(),
                markdown_text(&reply.contents, "    ")
            );
        }
    }
    out
}

/// A CSV field. Text that a spreadsheet would run as a formula gets an apostrophe in front.
fn csv_field(text: &str) -> String {
    let risky = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if risky {
        format!("'{text}")
    } else {
        text.to_string()
    };
    if text.contains(['"', ',', ';', '\n', '\r', '\t']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn csv(comments: &[Comment]) -> String {
    // The byte order mark makes Excel read the file as UTF-8.
    let mut out = String::from("\u{feff}Page,Type,Author,Date,Status,Marked text,Comment\r\n");
    let mut row = |fields: [&str; 7]| {
        out.push_str(&fields.map(csv_field).join(","));
        out.push_str("\r\n");
    };
    for comment in comments {
        let a = &comment.annotation;
        let page = (a.page + 1).to_string();
        row([
            &page,
            kind_label(&a.kind),
            a.author.as_deref().unwrap_or_default(),
            &date(a.modified.as_deref()),
            comment.status.as_deref().unwrap_or_default(),
            &comment.quote,
            &a.contents,
        ]);
        for reply in &comment.replies {
            row([
                &page,
                "Reply",
                reply.author.as_deref().unwrap_or_default(),
                &date(reply.modified.as_deref()),
                "",
                "",
                &reply.contents,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use lumora_engine::Rect;

    use super::*;

    fn note(id: &str, y: f32, reply_to: Option<&str>, state: Option<&str>) -> Annotation {
        Annotation {
            id: id.into(),
            page: 0,
            kind: AnnotationKind::Note {
                icon: "Comment".into(),
            },
            rect: Rect {
                x: 0.0,
                y,
                width: 24.0,
                height: 24.0,
            },
            color: None,
            opacity: 1.0,
            contents: format!("Text of {id}"),
            author: Some("Ana".into()),
            modified: Some("2026-12-25T14:03:09Z".into()),
            reply_to: reply_to.map(str::to_string),
            state: state.map(str::to_string),
            editable: true,
        }
    }

    #[test]
    fn replies_and_states_join_their_comment() {
        let comments = threads(vec![
            note("lower", 90.0, None, None),
            note("upper", 10.0, None, None),
            note("reply", 0.0, Some("lower"), None),
            note("nested", 0.0, Some("reply"), None),
            note("first", 0.0, Some("lower"), Some("Accepted")),
            note("second", 0.0, Some("lower"), Some("Rejected")),
            note("orphan", 50.0, Some("gone"), None),
            // A loop, as only a damaged file has.
            note("loop-a", 60.0, Some("loop-b"), None),
            note("loop-b", 70.0, Some("loop-a"), None),
        ]);
        let ids: Vec<_> = comments.iter().map(|c| c.annotation.id.as_str()).collect();
        assert_eq!(&ids[..2], ["upper", "orphan"]);
        assert!(ids.contains(&"lower"));
        let lower = comments
            .iter()
            .find(|c| c.annotation.id == "lower")
            .unwrap();
        assert_eq!(lower.status.as_deref(), Some("Rejected"));
        let replies: Vec<_> = lower.replies.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(replies, ["reply", "nested"]);
        // Nothing is lost, whatever the file looks like.
        let shown: usize = comments.iter().map(|c| 1 + c.replies.len()).sum();
        assert!(shown >= 6, "{ids:?}");
    }

    fn sample() -> Vec<Comment> {
        let mut comments = threads(vec![
            note("a", 10.0, None, None),
            note("b", 0.0, Some("a"), None),
            note("c", 0.0, Some("a"), Some("Accepted")),
        ]);
        comments[0].quote = "quoted *words*".into();
        comments[0].annotation.contents = "=SUM(A1)\nsaid \"no\"".into();
        comments
    }

    #[test]
    fn writes_markdown() {
        assert_eq!(
            markdown("Report_1.pdf", &sample()),
            "# Comments on Report\\_1.pdf\n\n## Page 1\n\n\
             - **Note** · Ana · 2026-12-25 14:03 · Accepted\n\n  > quoted \\*words\\*\n\n  \
             \\=SUM(A1)\n  said \"no\"\n  - **Ana:**\n    Text of b\n"
        );
    }

    #[test]
    fn writes_csv_that_spreadsheets_cannot_run() {
        assert_eq!(
            csv(&sample()),
            "\u{feff}Page,Type,Author,Date,Status,Marked text,Comment\r\n\
             1,Note,Ana,2026-12-25 14:03,Accepted,quoted *words*,\"'=SUM(A1)\nsaid \"\"no\"\"\"\r\n\
             1,Reply,Ana,2026-12-25 14:03,,,Text of b\r\n"
        );
    }

    #[test]
    fn long_quotes_are_shortened() {
        let text = "é".repeat(MAX_QUOTE + 1);
        assert_eq!(shortened(&text).chars().count(), MAX_QUOTE + 1);
        assert_eq!(shortened("short"), "short");
    }
}
