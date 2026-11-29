//! `MdPreview`: the state of the Markdown preview pane (`src/markdown-preview.tsx`), and the
//! changes its clicks ask for.
//!
//! The text is a part of its own, and it changes only after typing stops. The cursor line is
//! another part, as it changes on almost every key.

use nsh_base::CodeHighlighter;
use nsh_base::text_view::CodeBlock;
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::app::App;
use crate::ui::style::{code_token, color};

/// One top-level block of the Markdown.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct MdPreviewBlock {
    /// The first line of the block in the file, zero-based.
    pub start: f64,
    /// The last line of the block, zero-based.
    pub end: f64,
    /// The Markdown of the block.
    pub text: String,
    /// The number of task list items in the blocks before this one.
    pub tasks: f64,
}

/// What the preview shows.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct MdPreviewState {
    /// The id of the document that the preview follows (`TabState.id`), or -1 with no preview.
    pub doc: f64,
    /// The buffer's version when the text was read.
    pub version: f64,
    /// The text, as top-level blocks.
    pub blocks: Vec<MdPreviewBlock>,
}

/// Where the cursor is in the preview's document.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct MdPreviewCursor {
    /// The cursor's line, zero-based. -1 with no preview.
    pub line: f64,
}

/// The preview's state.
pub fn md_state_of(a: &App) -> MdPreviewState {
    match (a.preview_doc(), &a.preview) {
        (Some(doc), Some(p)) => MdPreviewState {
            doc: doc as f64,
            version: p.version as f64,
            blocks: p
                .blocks
                .iter()
                .map(|b| MdPreviewBlock { start: b.start as f64, end: b.end as f64, text: b.text.clone(), tasks: b.tasks as f64 })
                .collect(),
        },
        _ => MdPreviewState { doc: -1.0, version: 0.0, blocks: Vec::new() },
    }
}

/// The cursor part.
pub fn md_cursor_of(a: &App) -> MdPreviewCursor {
    MdPreviewCursor { line: a.md_preview_line().map_or(-1.0, |l| l as f64) }
}

/// The Markdown preview pane.
#[module]
pub struct MdPreview;

#[module]
impl MdPreview {
    /// Calls `listener` with the preview's text, now and after each change of it.
    pub fn on_change(#[args(state)] listener: Callback<MdPreviewState>) -> Stop {
        crate::bridge::subscribe(md_state_of, listener)
    }

    /// Calls `listener` with the cursor line of the previewed file, now and after each move.
    pub fn on_cursor(#[args(cursor)] listener: Callback<MdPreviewCursor>) -> Stop {
        crate::bridge::subscribe(md_cursor_of, listener)
    }

    /// Closes the preview.
    pub fn close() {
        crate::bridge::update(|a, _| a.preview = None);
    }

    /// Moves the cursor of the previewed file to `line` (zero-based) and shows the file.
    pub fn goto(line: u32) {
        crate::bridge::update(move |a, _| a.preview_goto(line as usize));
    }

    /// Sets the task list item `index` of the file, counted from 0 in reading order, to
    /// `checked`. One undo step.
    pub fn toggle_task(index: u32, checked: bool) {
        crate::bridge::update(move |a, _| a.preview_task(index as usize, checked));
    }

    /// A press on a link: a path opens in the editor, relative to the file.
    pub fn open_link(url: String) {
        crate::bridge::update(move |a, _| a.preview_link(&url));
    }
}

/// The props of [`CodeColors`].
#[derive(Clone, PartialEq, Props)]
pub struct CodeColorsProps {
    /// The `TextView`s that take the colours.
    pub children: Prop<Children>,
}

/// Gives the `TextView`s inside it the colours of the editor's syntax highlighting, in place of
/// NSH's own: the tree-sitter grammars and the `code-*` theme tokens.
#[component]
pub fn CodeColors(props: CodeColorsProps) -> impl IntoElement {
    provide_context(CodeHighlighter::new(|block: &CodeBlock| {
        let Some(language) = block.language.as_deref() else { return Vec::new() };
        editor::syntax::highlight::snippet(language, &block.code)
            .into_iter()
            .map(|(range, kind)| (range, StyleRefinement::default().text_color(color(code_token(Some(kind))))))
            .collect()
    }));
    view().flex_1().min_h_0().child(props.children)
}
