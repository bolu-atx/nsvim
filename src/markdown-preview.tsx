// The Markdown preview: the text of a file shown as formatted blocks, in a pane beside it.
//
// Rust owns the state (`MdPreview` in nsvim-native). It splits the file into top-level blocks and
// posts them about 150 ms after the buffer stops changing. This screen draws each block with its
// own NSH `TextView`, so that it can do what Zed's preview does:
//
// - The block at the editor's cursor has a highlight, and scrolls into view.
// - A click on a block moves the editor's cursor to the first line of the block.
// - A press on a task box sets `[ ]` or `[x]` in the file, as one undo step.
// - A link to a path opens that file. A link to a web page opens in the browser (`links="open"`).
//
// A fenced block in `mermaid` is a custom node, drawn by `./mermaid-diagram`. The code colours
// come from the editor's own syntax highlighting (`CodeColors`).

import { effect, Scroll, signal, View, type ViewRef } from "nsh";
import { TextView } from "nsh/base";
import { CodeColors, MdPreview, Shell, type MdPreviewBlock, type MdPreviewState } from "nsvim-native";
import { MermaidDiagram, useMermaid } from "./mermaid-diagram";

/** The fenced blocks that become custom nodes. */
const EXTENSIONS = [{ name: "mermaid", language: "mermaid" }];

/** One block. `on` is true when the editor's cursor is in it. */
function Block(props: { block: () => MdPreviewBlock; on: () => boolean }) {
  let node: ViewRef | undefined;
  // The block of the cursor stays in sight. The pane scrolls just enough to bring it in. A new
  // block can do so only after its first layout.
  let laidOut = false;
  const reveal = () => {
    if (laidOut) node?.reveal({ vertical: "nearest", animated: false });
  };
  effect(() => {
    if (props.on()) reveal();
  });
  return (
    <View
      ref={(n) => {
        node = n;
      }}
      onLayout={() => {
        if (laidOut) return;
        laidOut = true;
        if (props.on()) reveal();
      }}
      class="px-2 rounded-(--radius)"
      classList={{ "bg-surface-raised": props.on() }}
      testID="preview-block"
      onPress={() => {
        MdPreview.goto(props.block().start);
        Shell.focusKeys();
      }}
    >
      <TextView
        markdown={props.block().text}
        extensions={EXTENSIONS}
        links="open"
        renderCustom={(n) => (n.name === "mermaid" ? <MermaidDiagram code={n.text ?? ""} /> : null)}
        onTaskPress={(e) => {
          MdPreview.toggleTask(props.block().tasks + e.index, e.checked);
          Shell.focusKeys();
        }}
        onLinkPress={(e) => {
          MdPreview.openLink(e.url);
          Shell.focusKeys();
        }}
      />
    </View>
  );
}

/** The preview pane. */
export function MarkdownPreview() {
  useMermaid();
  const state = signal<MdPreviewState>({ doc: -1, version: 0, blocks: [] });
  // The cursor changes on almost every key, so its line is a part of its own.
  const line = signal(-1);
  MdPreview.onChange((s) => state.set(s));
  MdPreview.onCursor((c) => line.set(c.line));
  /** The block that holds the cursor line, or the last one before it, when the line is blank. */
  const current = () => {
    const l = line();
    let at = -1;
    state().blocks.forEach((b, i) => {
      if (b.start <= l) at = i;
    });
    return at;
  };
  return (
    <View testID="markdown-preview" class="flex-1 min-h-0 bg-background">
      <CodeColors>
        <Scroll class="flex-1">
          <View class="px-4 py-3">
            <Each of={state().blocks} key="index">
              {(block, index) => <Block block={block} on={() => current() === index()} />}
            </Each>
          </View>
        </Scroll>
      </CodeColors>
    </View>
  );
}
