//! The Markdown preview pane: `:MarkdownPreview` opens it beside the file, it follows the text,
//! a task press edits the file as one undo step, and a click moves the cursor.

mod common;

use std::time::Duration;

use nsh_core::{Command, EventKind, EventPayload, PayloadValue};

use common::{Flow, flow, keymap_config, scratch, write};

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
    // No language server takes this file, so no message of one hides the error.
    let dir = scratch();
    let file = write(dir.path(), "notes.txt", NOTES);
    let mut f = flow(&file, Some(&keymap_config("neovim")));
    f.keys(":MarkdownPreview\n");
    assert!(f.msg().is_some_and(|(m, error)| error && m.starts_with("E474") && m.contains("not a Markdown file")), "{:?}", f.msg());
    assert!(f.read(|a| a.preview.is_none()));
    assert!(f.ui.screen().id("id:markdown-preview").is_err());
}

const CHART: &str = "# Title\n\n```mermaid\ngraph TD; A-->B;\n```\n";

/// The hidden web view. It has no size, so a selector such as `id:mermaid-host` never finds it.
fn host(s: &nsh_testing::Screen) -> Option<nsh_core::NodeId> {
    s.layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some("mermaid-host")).map(|n| n.id)
}

fn host_starts(f: &mut Flow) -> Result<(), String> {
    f.ui.wait_until("the web view", WAIT, |s| host(s).is_some())
}

fn host_stops(f: &mut Flow) -> Result<(), String> {
    f.ui.wait_until("no web view", WAIT, |s| host(s).is_none())
}

/// Sends `data` from the hidden web page to the app.
fn page_says(f: &mut Flow, data: serde_json::Value) {
    let host = host(f.ui.screen()).expect("the web view");
    let payload = EventPayload::Map(vec![("data", PayloadValue::Str(data.to_string()))]);
    f.ui.engine().control().dispatch_event(host, EventKind::Message, payload);
    f.ui.catch_up();
}

/// Opens the preview of [`CHART`] and plays the page up to its first request. Returns the
/// request.
fn chart_request(f: &mut Flow) -> Result<serde_json::Value, String> {
    f.keys(":MarkdownPreview\n");
    host_starts(f)?;
    page_says(f, serde_json::json!({ "ready": true }));
    let posted = |c: &Command| match c {
        Command::PostMessage(text) => serde_json::from_str::<serde_json::Value>(text).ok(),
        _ => None,
    };
    f.ui.wait_until("a request to the page", WAIT, move |s| s.commands().iter().any(|(_, c)| posted(c).is_some()))?;
    let request = f.ui.screen().commands().iter().find_map(|(_, c)| posted(c));
    request.ok_or_else(|| "no request".into())
}

#[test]
fn no_web_view_starts_without_a_diagram() -> Result<(), String> {
    let (_dir, mut f) = notes(NOTES);
    assert!(host(f.ui.screen()).is_none());
    f.keys(":MarkdownPreview\n");
    shows(&mut f, "Title")?;
    f.ui.wait(Duration::from_millis(300))?;
    assert!(host(f.ui.screen()).is_none());
    Ok(())
}

#[test]
fn the_web_view_starts_with_a_diagram_and_stops_with_the_preview() -> Result<(), String> {
    let (_dir, mut f) = notes(CHART);
    // The file is open, but its preview is not.
    assert!(host(f.ui.screen()).is_none());
    for _ in 0..2 {
        // The second time, the first request got no answer. It must not block the new one.
        let request = chart_request(&mut f)?;
        assert_eq!(request["code"], "graph TD; A-->B;");
        f.keys(":MarkdownPreview\n");
        host_stops(&mut f)?;
        f.ui.clear_commands();
    }
    Ok(())
}

#[test]
fn a_diagram_draws_and_a_second_preview_takes_it_from_the_cache() -> Result<(), String> {
    let (_dir, mut f) = notes(CHART);
    let request = chart_request(&mut f)?;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100%" viewBox="0 0 120 80"></svg>"#;
    page_says(&mut f, serde_json::json!({ "id": request["id"], "svg": svg }));
    f.ui.wait_until("the drawing", WAIT, |s| {
        let drawn = s.layout_nodes().into_iter().find(|n| n.test_id.as_deref() == Some("mermaid-diagram"));
        drawn.is_some_and(|n| (n.bounds.size.width.0, n.bounds.size.height.0) == (120.0, 80.0))
    })?;
    assert!(f.ui.screen().id("id:mermaid-fallback").is_err());
    f.keys(":MarkdownPreview\n");
    host_stops(&mut f)?;
    f.keys(":MarkdownPreview\n");
    f.ui.wait_for("id:mermaid-diagram")?;
    f.ui.wait(Duration::from_millis(300))?;
    assert!(host(f.ui.screen()).is_none());
    Ok(())
}

#[test]
fn a_diagram_with_an_error_shows_its_code_and_the_error() -> Result<(), String> {
    let (_dir, mut f) = notes(CHART);
    let request = chart_request(&mut f)?;
    page_says(&mut f, serde_json::json!({ "id": request["id"], "error": "Parse error on line 1\nmore" }));
    f.ui.wait_for("id:mermaid-fallback")?;
    shows(&mut f, "graph TD; A-->B;")?;
    shows(&mut f, "Parse error on line 1")
}

#[test]
fn the_preview_opens_at_the_block_of_the_cursor() -> Result<(), String> {
    let text: String = (0..80).map(|i| format!("Paragraph {i}\n\n")).collect();
    let (_dir, mut f) = notes(&text);
    f.keys("G");
    f.ui.clear_commands();
    f.keys(":MarkdownPreview\n");
    shows(&mut f, "Paragraph 79")?;
    f.ui.wait_until("the preview scrolls", WAIT, |s| {
        s.commands().iter().any(|(_, c)| matches!(c, Command::ScrollTo { y, .. } if y.0 > 500.0))
    })
}
