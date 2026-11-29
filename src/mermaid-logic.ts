// The pure parts of the Mermaid diagrams (`mermaid-diagram.tsx`): the cache key, the theme
// variables and the size of a rendered SVG.

import type { MermaidColors } from "nsvim-native";

/** A hash of text, as a short string. FNV-1a over UTF-16 units: a cache key, not a secret. */
export function hash(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16);
}

/** The Mermaid theme variables for the colours of the app. The theme is `base`, so these set
 * every colour of the diagram. */
export function themeVariables(c: MermaidColors): Record<string, string | boolean> {
  return {
    darkMode: !c.light,
    background: c.background,
    fontFamily: "sans-serif",
    fontSize: "14px",
    primaryColor: c.muted,
    primaryTextColor: c.foreground,
    primaryBorderColor: c.border,
    secondaryColor: c.raised,
    secondaryTextColor: c.foreground,
    secondaryBorderColor: c.border,
    tertiaryColor: c.background,
    tertiaryTextColor: c.foreground,
    tertiaryBorderColor: c.border,
    lineColor: c.mutedForeground,
    textColor: c.foreground,
    mainBkg: c.muted,
    nodeBorder: c.border,
    nodeTextColor: c.foreground,
    clusterBkg: c.raised,
    clusterBorder: c.border,
    titleColor: c.foreground,
    edgeLabelBackground: c.background,
    noteBkgColor: c.raised,
    noteTextColor: c.foreground,
    noteBorderColor: c.border,
    actorBkg: c.muted,
    actorBorder: c.border,
    actorTextColor: c.foreground,
    actorLineColor: c.mutedForeground,
    signalColor: c.foreground,
    signalTextColor: c.foreground,
    labelBoxBkgColor: c.muted,
    labelBoxBorderColor: c.border,
    labelTextColor: c.foreground,
    loopTextColor: c.foreground,
    activationBkgColor: c.raised,
    activationBorderColor: c.border,
    sequenceNumberColor: c.primaryForeground,
    errorBkgColor: c.destructive,
    errorTextColor: c.background,
    // Gantt.
    sectionBkgColor: c.muted,
    altSectionBkgColor: c.background,
    sectionBkgColor2: c.raised,
    gridColor: c.border,
    taskBkgColor: c.primary,
    taskTextColor: c.primaryForeground,
    taskTextLightColor: c.primaryForeground,
    taskTextDarkColor: c.primaryForeground,
    taskTextOutsideColor: c.foreground,
    taskBorderColor: c.border,
    activeTaskBkgColor: c.primary,
    activeTaskBorderColor: c.border,
    doneTaskBkgColor: c.mutedForeground,
    doneTaskBorderColor: c.border,
    critBkgColor: c.destructive,
    critBorderColor: c.destructive,
    todayLineColor: c.warning,
  };
}

/** The key of one render: the code and the theme. A new theme gives new keys. */
export function cacheKey(code: string, c: MermaidColors): string {
  return `${hash(code)}:${hash(JSON.stringify(c))}`;
}

/** The size of an SVG in points: its `viewBox`, else its `width` and `height`. */
export function svgSize(svg: string): { width: number; height: number } | null {
  const tag = /<svg\b[^>]*>/.exec(svg)?.[0];
  if (!tag) return null;
  const box = /\bviewBox\s*=\s*["']\s*[-\d.e]+[\s,]+[-\d.e]+[\s,]+([\d.e]+)[\s,]+([\d.e]+)\s*["']/.exec(tag);
  if (box) {
    const width = Number(box[1]);
    const height = Number(box[2]);
    if (width > 0 && height > 0) return { width, height };
  }
  const w = /\bwidth\s*=\s*["']([\d.]+)(?:px)?["']/.exec(tag);
  const h = /\bheight\s*=\s*["']([\d.]+)(?:px)?["']/.exec(tag);
  if (w && h && Number(w[1]) > 0 && Number(h[1]) > 0) return { width: Number(w[1]), height: Number(h[1]) };
  return null;
}

/** The SVG with a fixed `width` and `height` in place of Mermaid's `100%` and its `max-width`
 * style, so the view lays it out at its own size. */
export function fixedSvg(svg: string, size: { width: number; height: number }): string {
  return svg.replace(/<svg\b[^>]*>/, (tag) => {
    const rest = tag
      .replace(/\s(?:width|height|style)\s*=\s*("[^"]*"|'[^']*')/g, "")
      .replace(/^<svg\b/, "")
      .replace(/>$/, "");
    return `<svg width="${size.width}" height="${size.height}"${rest}>`;
  });
}

/** The first line of an error, for the one line under the code. */
export function errorLine(error: string): string {
  return error.split("\n").find((l) => l.trim() !== "")?.trim() ?? "The diagram has an error";
}

/** The page for the hidden web view: a strict content security policy, then `scripts` in order.
 * The page has no network access. The body has a fixed width, because the web view has none and
 * some diagrams (Gantt) take the width of their container. */
export function pageHtml(scripts: string[]): string {
  const csp = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'";
  return (
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${csp}"></head>` +
    `<body style="width:1000px">${scripts.map((s) => `<script>${s}</script>`).join("")}</body></html>`
  );
}

/** A queue of text for a page that is not ready yet. `send` goes on at once when the page is
 * ready, and holds the text until `ready` when it is not. */
export function makeQueue(post: (text: string) => void) {
  let up = false;
  const held: string[] = [];
  return {
    send(text: string) {
      if (up) post(text);
      else held.push(text);
    },
    ready() {
      up = true;
      for (const t of held.splice(0)) post(t);
    },
    /** The page is gone. Drop the held text, and hold the next. */
    reset() {
      up = false;
      held.length = 0;
    },
  };
}
