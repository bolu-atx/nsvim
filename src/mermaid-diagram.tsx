// A stub. The Mermaid renderer replaces this file: it draws the diagram, and falls back to the
// code when it cannot.

import { Text, View } from "nsh";

/** A Mermaid diagram. The stub shows its code as a plain code block. */
export function MermaidDiagram(props: { code: string }) {
  return (
    <View class="my-2 p-3 bg-muted border border-border rounded-(--radius)">
      <Text class="text-foreground" style={{ fontFamily: "monospace", fontSize: 13 }}>
        {props.code}
      </Text>
    </View>
  );
}

/** The hidden host of the renderer. The stub has none. */
export function MermaidHost() {
  return null;
}
