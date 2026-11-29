//! The Markdown preview pane: `:MarkdownPreview` opens it beside the file, it follows the text,
//! a task press edits the file as one undo step, and a click moves the cursor.

mod common;

use std::time::Duration;

use common::{Flow, SRC, flow, keymap_config, rust_flow, scratch, write};

const WAIT: Duration = Duration::from_secs(5);
const NOTES: &str = "# Title\n\nSome *text*.\n\n- [ ] one\n- [x] two\n";

/// A project with `notes.md` open, in the Neovim keymap.
fn notes(text: &str) -> (tempfile::TempDir, Flow) {
    let dir = scratch();
    let file = write(dir.path(), "notes.md", text);
    let f = flow(&file, Some(&keymap_config("neovim")));
    (dir, f)
}

/// Waits until a text of the screen is exactly `text`. The preview shows `Title` where the file
/// has `# Title`.
fn shows(f: &mut Flow, text: &'static str) -> Result<(), String> {
    f.ui.wait_until(text, WAIT, move |s| s.texts().iter().any(|t| t.trim() == text))
}

#[test]
fn the_command_opens_the_preview_beside_the_file_and_again_closes_it() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    f.keys(":MarkdownPreview\n");
    f.ui.wait_for("id:markdown-preview")?;
    shows(&mut f, "Title")?;
    shows(&mut f, "Preview notes.md")?;
    // Beside the file: to its right.
    let at = |f: &Flow, id: &str| f.ui.screen().layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some(id)).map(|n| n.bounds);
    let (area, preview) = (at(&f, "text-area").ok_or("no text area")?, at(&f, "markdown-preview").ok_or("no preview")?);
    assert!(preview.origin.x.0 >= area.origin.x.0 + area.size.width.0 - 1.0, "{area:?} {preview:?}");
    f.keys(":MarkdownPreview\n");
    f.ui.wait_for_gone("id:markdown-preview", WAIT)?;
    Ok(())
}

#[test]
fn the_leader_keys_toggle_the_preview() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    f.keys(" mp");
    f.ui.wait_for("id:markdown-preview")?;
    f.keys(" mp");
    f.ui.wait_for_gone("id:markdown-preview", WAIT)?;
    Ok(())
}

#[test]
fn the_preview_follows_the_text_and_closes_with_its_file() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    f.keys(":MarkdownPreview\n");
    shows(&mut f, "Title")?;
    f.keys("Go\n## Added\x1b");
    shows(&mut f, "Added")?;
    f.keys(":q!\n");
    f.ui.wait_for_gone("id:markdown-preview", WAIT)?;
    Ok(())
}

#[test]
fn a_task_press_edits_the_file_as_one_undo_step() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    f.keys(":MarkdownPreview\n");
    f.ui.wait_for("role:checkbox[one]")?;
    f.ui.press("role:checkbox[one]")?;
    f.settle("the box is set", |a| a.ed.buf().text().contains("- [x] one"));
    assert_eq!(f.text(), NOTES.replace("- [ ] one", "- [x] one"));
    // The keys went back to the editor: one `u` undoes the press.
    f.keys("u");
    assert_eq!(f.text(), NOTES);
    Ok(())
}

#[test]
fn a_click_on_a_block_moves_the_cursor_to_its_line() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    f.keys(":MarkdownPreview\n");
    shows(&mut f, "Title")?;
    f.ui.press("id:preview-block >> nth=1")?;
    f.settle("the cursor moves", |a| a.ed.doc().view.cursor.line == 2);
    assert_eq!(f.read(|a| a.md_preview_line()), Some(2));
    Ok(())
}

#[test]
fn a_relative_link_opens_that_file() -> Result<(), String> {
    let (dir, mut f) = notes("[go there](other.md)\n");
    write(dir.path(), "other.md", "# Other\n");
    f.keys(":MarkdownPreview\n");
    f.ui.wait_for("text:go there")?;
    f.ui.press("id:markdown-preview >> text:go there >> nth=1")?;
    f.settle("other.md opens", |a| a.ed.buf().path.as_ref().is_some_and(|p| p.ends_with("other.md")));
    Ok(())
}

#[test]
fn the_command_on_another_kind_of_file_is_an_error() {
    let (_dir, mut f) = rust_flow("neovim", SRC);
    f.keys(":MarkdownPreview\n");
    assert!(f.msg().is_some_and(|(m, error)| error && m.starts_with("E474") && m.contains("not a Markdown file")), "{:?}", f.msg());
    assert!(f.read(|a| a.preview.is_none()));
    assert!(f.ui.screen().id("id:markdown-preview").is_err());
}
