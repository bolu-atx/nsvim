use std::path::Path;

use super::preview::{blocks, task_markers};

const SRC: &str =
    "# Title\n\nSome *text*.\n\n- [ ] one\n- [x] two\n  - [ ] nested\n\n```rust\nfn main() {}\n```\n\n[ref]: https://example.com\n";

#[test]
fn a_file_splits_into_top_level_blocks_with_their_lines() {
    let b = blocks(SRC, None);
    let lines: Vec<_> = b.iter().map(|b| (b.start, b.end)).collect();
    assert_eq!(lines, vec![(0, 0), (2, 2), (4, 6), (8, 10)]);
    assert_eq!(b[0].text.split("\n\n").next(), Some("# Title"));
    assert!(b[1].text.starts_with("Some *text*."));
}

#[test]
fn every_block_carries_the_link_definitions() {
    let b = blocks(SRC, None);
    assert!(b.iter().all(|b| b.text.ends_with("[ref]: https://example.com")), "{b:?}");
}

#[test]
fn tasks_are_counted_in_reading_order_across_blocks() {
    let b = blocks(SRC, None);
    assert_eq!(b.iter().map(|b| b.tasks).collect::<Vec<_>>(), vec![0, 0, 0, 3]);
    let marks = task_markers(SRC);
    assert_eq!(marks.len(), 3);
    assert!(marks.iter().all(|&at| SRC[at..].starts_with('[')));
    assert!(SRC[marks[1]..].starts_with("[x]"));
}

#[test]
fn a_relative_image_path_becomes_absolute() {
    let src = "text\n\n![alt](pics/a.png) and ![web](https://x.test/a.png) and ![abs](/p/c.png)\n";
    let b = blocks(src, Some(Path::new("/proj/docs")));
    assert!(b[1].text.contains("![alt](/proj/docs/pics/a.png)"), "{}", b[1].text);
    assert!(b[1].text.contains("![web](https://x.test/a.png)"));
    assert!(b[1].text.contains("![abs](/p/c.png)"));
}
