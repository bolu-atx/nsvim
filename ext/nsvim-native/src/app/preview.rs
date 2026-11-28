//! The Markdown preview: a pane beside the file that shows its text as formatted blocks.
//!
//! Rust owns the state. The screen (`src/markdown-preview.tsx`) draws it with NSH's `TextView`.
//! The preview follows one document. It reads a snapshot of the text, taken 150 ms after the
//! buffer stops changing, and splits it into top-level blocks. The screen makes one `TextView`
//! for each block, so it can mark the block at the cursor and map a click back to its line.

use std::path::{Path, PathBuf};
use std::time::Duration;

use markdown::ParseOptions;
use markdown::mdast::Node;

use super::App;
use super::fx::Tx;
use editor::buffer::Pos;

/// How long the buffer must rest before the preview reads it again, in seconds.
const REST: f64 = 0.15;

/// One top-level block of the Markdown.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// The first line of the block in the file, zero-based.
    pub start: usize,
    /// The last line of the block, zero-based.
    pub end: usize,
    /// The Markdown of the block, with the link definitions of the file after it, and the
    /// paths of relative images made absolute.
    pub text: String,
    /// The number of task list items in the blocks before this one.
    pub tasks: usize,
}

/// The preview of one document.
pub struct Preview {
    /// The id of the document that the preview follows.
    pub doc: u64,
    /// The buffer's version when the snapshot was taken.
    pub version: u64,
    pub blocks: Vec<Block>,
}

/// The blocks of `src`. `dir` is the folder of the file: the preview resolves relative image
/// paths against it.
pub fn blocks(src: &str, dir: Option<&Path>) -> Vec<Block> {
    let Ok(Node::Root(root)) = markdown::to_mdast(src, &ParseOptions::gfm()) else { return Vec::new() };
    let range = |n: &Node| n.position().map(|p| (p.start.offset, p.end.offset, p.start.line - 1, p.end.line - 1));
    // Link definitions apply to the whole file, so every block carries them.
    let defs: String = root
        .children
        .iter()
        .filter(|n| matches!(n, Node::Definition(_)))
        .filter_map(range)
        .map(|(a, b, ..)| format!("\n\n{}", &src[a..b]))
        .collect();
    let mut out = Vec::new();
    let mut tasks = 0;
    for n in &root.children {
        if matches!(n, Node::Definition(_)) {
            continue;
        }
        let Some((a, b, start, _)) = range(n) else { continue };
        // A list can end at the start of the next line: count the lines of its text.
        let end = start + src[a..b].trim_end().matches('\n').count();
        let mut text = src[a..b].to_string();
        if let Some(dir) = dir {
            absolute_images(n, a, dir, &mut text);
        }
        text.push_str(&defs);
        out.push(Block { start, end, text, tasks });
        tasks += count_tasks(n);
    }
    out
}

fn count_tasks(n: &Node) -> usize {
    let own = matches!(n, Node::ListItem(i) if i.checked.is_some()) as usize;
    own + n.children().map_or(0, |c| c.iter().map(count_tasks).sum())
}

/// Replaces the relative paths of the images inside `n` with absolute paths. `base` is where
/// `n` starts in the file, and `text` is the source of `n`.
fn absolute_images(n: &Node, base: usize, dir: &Path, text: &mut String) {
    let mut found = Vec::new();
    collect_images(n, &mut found);
    // Back to front, so that an edit does not move the ones before it.
    found.sort_by_key(|(a, ..)| std::cmp::Reverse(*a));
    for (a, b, url) in found {
        if url.is_empty() || url.contains("://") || url.starts_with(['/', '#']) || url.starts_with("data:") {
            continue;
        }
        let (Some(a), Some(b)) = (a.checked_sub(base), b.checked_sub(base)) else { continue };
        let Some(at) = text.get(a..b).and_then(|s| s.rfind(url.as_str())).map(|i| a + i) else { continue };
        text.replace_range(at..at + url.len(), &dir.join(&url).to_string_lossy());
    }
}

fn collect_images(n: &Node, out: &mut Vec<(usize, usize, String)>) {
    if let Node::Image(i) = n
        && let Some(p) = &i.position
    {
        out.push((p.start.offset, p.end.offset, i.url.clone()));
    }
    for c in n.children().into_iter().flatten() {
        collect_images(c, out);
    }
}

/// The byte offsets of the `[ ]` or `[x]` marker of each task list item in `src`, in reading
/// order. The offset is the one of `[`.
pub fn task_markers(src: &str) -> Vec<usize> {
    fn walk(n: &Node, src: &str, out: &mut Vec<usize>) {
        if let Node::ListItem(i) = n
            && i.checked.is_some()
            && let Some(p) = &i.position
            && let Some(at) = src[p.start.offset..p.end.offset].find('[')
        {
            out.push(p.start.offset + at);
        }
        for c in n.children().into_iter().flatten() {
            walk(c, src, out);
        }
    }
    let mut out = Vec::new();
    if let Ok(root) = markdown::to_mdast(src, &ParseOptions::gfm()) {
        walk(&root, src, &mut out);
    }
    out
}

impl App {
    /// `:MarkdownPreview`: shows the preview of the active file, or closes it. Another file's
    /// preview gives way to this file's.
    pub fn toggle_preview(&mut self) {
        if !self.ed.has_doc() || self.on_settings {
            self.ed.error("E32: No file name");
            return;
        }
        if !editor::syntax::is_markdown(self.ed.buf().path.as_deref()) {
            self.ed.error("E474: Invalid argument: not a Markdown file");
            return;
        }
        let id = self.ed.doc().id;
        if self.preview.as_ref().is_some_and(|p| p.doc == id) {
            self.preview = None;
            return;
        }
        self.preview = Some(Preview { doc: id, version: u64::MAX, blocks: Vec::new() });
        self.read_preview();
    }

    /// The preview takes the text of its document now.
    fn read_preview(&mut self) {
        let Some(id) = self.preview.as_ref().map(|p| p.doc) else { return };
        let Some(d) = self.ed.docs.iter().find(|d| d.id == id) else { return };
        let dir = d.buf.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        let (version, text) = (d.buf.version(), d.buf.text());
        let blocks = blocks(&text, dir.as_deref());
        self.preview = Some(Preview { doc: id, version, blocks });
    }

    /// Keeps the preview in step with its document, once the buffer has rested for 150 ms.
    /// The preview closes with its document. A poll calls it.
    pub fn preview_sync(&mut self, clock: f64, tx: &mut Tx) {
        let Some(p) = &self.preview else { return };
        let Some(d) = self.ed.docs.iter().find(|d| d.id == p.doc) else {
            self.preview = None;
            return;
        };
        if d.buf.version() == p.version {
            return;
        }
        let idle = clock - self.last_edit;
        if idle < REST {
            tx.wake_after(Duration::from_secs_f64(REST + 0.01 - idle));
            return;
        }
        self.read_preview();
    }

    /// The document that the preview follows, if it is still open.
    pub fn preview_doc(&self) -> Option<u64> {
        let id = self.preview.as_ref()?.doc;
        self.ed.docs.iter().any(|d| d.id == id).then_some(id)
    }

    /// The cursor line of the preview's document, for the highlight in the preview.
    pub fn md_preview_line(&self) -> Option<usize> {
        let id = self.preview_doc()?;
        self.ed.docs.iter().find(|d| d.id == id).map(|d| d.view.cursor.line)
    }

    /// A click in the preview: shows the document and puts its cursor on `line`.
    pub fn preview_goto(&mut self, line: usize) {
        let Some(id) = self.preview_doc() else { return };
        let Some(i) = self.ed.docs.iter().position(|d| d.id == id) else { return };
        self.show_tab(i);
        let line = line.min(self.ed.buf().last_line());
        let col = self.ed.buf().first_non_blank(line);
        self.ed.set_cursor(Pos::new(line, col));
        self.ed.scroll_to_cursor();
    }

    /// A press on a task box: sets the `index`-th task of the file to `checked`, as one undo
    /// step. The press reports what the snapshot showed, so it does nothing when the buffer
    /// changed since.
    pub fn preview_task(&mut self, index: usize, checked: bool) {
        let Some(id) = self.preview_doc() else { return };
        let Some(i) = self.ed.docs.iter().position(|d| d.id == id) else { return };
        if self.preview.as_ref().is_some_and(|p| p.version != self.ed.docs[i].buf.version()) {
            self.read_preview();
            return;
        }
        let text = self.ed.docs[i].buf.text();
        let Some(&at) = task_markers(&text).get(index) else { return };
        let Some(mark) = text[at + 1..].chars().next() else { return };
        // `[` and the mark are in chars, not bytes.
        let chars = text[..at + 1].chars().count();
        if matches!((mark, checked), (' ', false) | ('x' | 'X', true)) {
            return;
        }
        let cursor = self.ed.docs[i].view.cursor;
        let buf = &mut self.ed.docs[i].buf;
        buf.begin(cursor);
        buf.replace(chars, chars + 1, if checked { "x" } else { " " });
        buf.commit(cursor);
        self.edited();
    }

    /// A press on a link in the preview. `http`, `https` and `mailto` links open outside the
    /// app, in the preview's screen. A path opens in the editor, relative to the file.
    pub fn preview_link(&mut self, url: &str) {
        let Some(id) = self.preview_doc() else { return };
        let path = url.split(['#', '?']).next().unwrap_or("").replace("%20", " ");
        let path = path.as_str();
        if path.is_empty() || path.contains("://") || path.starts_with("mailto:") {
            return;
        }
        let Some(file) = self.ed.docs.iter().find(|d| d.id == id).and_then(|d| d.buf.path.clone()) else { return };
        let target: PathBuf = match path.strip_prefix("~/") {
            Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
            None => file.parent().unwrap_or(Path::new("")).join(path),
        };
        self.open_path(target, None);
    }
}
