// Mermaid diagrams. NSH's script runtime has no DOM, so Mermaid runs in one hidden web view
// (`MermaidHost`). `MermaidDiagram` asks it for an SVG and draws the SVG with NSH's image view
// (`Drawing`). Rust gives the theme colours.
//
// The web view and Mermaid cost time and memory, so they start with the first diagram that is
// not in the cache. They stop when the last preview closes (`useMermaid`). The scripts are files
// beside the bundle, and `fetch` reads them when the web view starts.
//
// The app posts `{ id, code, themeVariables }`. The page answers `{ id, svg }` or `{ id, error }`,
// and `{ ready: true }` once when it can take requests.

import { cleanup, effect, Scroll, signal, Text, View, WebView, type WebViewRef } from "nsh";
import { Mermaid, Drawing, type MermaidColors } from "nsvim-native";
import mermaidUrl from "../assets/mermaid/mermaid.min.js?url";
import pageUrl from "../assets/mermaid/page.js?url";
import { cacheKey, errorLine, fixedSvg, makeQueue, pageHtml, svgSize, themeVariables } from "./mermaid-logic";

type Answer = { svg: string } | { error: string };

/** The theme colours on screen. Null until Rust gives them. */
const colors = signal<MermaidColors | null>(null);
/** Whether the platform shows web views. Null until it answers. */
const available = signal<boolean | null>(null);

let page: WebViewRef | null = null;
let nextId = 1;
const cache = new Map<string, string>();
const inflight = new Map<string, Promise<Answer>>();
const waiting = new Map<number, (a: Answer) => void>();
const queue = makeQueue((text) => page?.postMessage(text));

/** Whether a diagram asked for the page since a preview opened. */
const needed = signal(false);
/** The previews that show now. A move to another pane may make the new one before the old goes. */
let previews = 0;

/** Whether `MermaidHost` must show. */
export const mermaidNeeded = () => needed();

/** Answers every request that waits with `error`. */
function failAll(error: string) {
  const all = [...waiting.values()];
  waiting.clear();
  inflight.clear();
  for (const done of all) done({ error });
}

/** Lets the diagrams in this component start the web view. The web view stops when the last such
 * component goes. The cache of the SVGs stays. */
export function useMermaid() {
  previews++;
  cleanup(() => {
    if (--previews > 0) return;
    needed.set(false);
    failAll("The preview closed.");
  });
}

let listening = false;
function listenForTheme() {
  if (listening) return;
  listening = true;
  Mermaid.onTheme((c) => colors.set(c));
}

/** How long a request may wait for the page, in milliseconds. */
const TIMEOUT = 20_000;

/** The SVG for `code` in the theme `c`, from the cache or from the page. */
function render(code: string, c: MermaidColors): Promise<Answer> {
  const key = cacheKey(code, c);
  const hit = cache.get(key);
  if (hit !== undefined) return Promise.resolve({ svg: hit });
  const running = inflight.get(key);
  if (running) return running;
  needed.set(true);
  const id = nextId++;
  const answer = new Promise<Answer>((resolve) => {
    const timer = setTimeout(() => {
      waiting.delete(id);
      resolve({ error: "The diagram renderer did not answer." });
    }, TIMEOUT);
    waiting.set(id, (a) => {
      clearTimeout(timer);
      resolve(a);
    });
    queue.send(JSON.stringify({ id, code, themeVariables: themeVariables(c) }));
  }).then((a) => {
    // After `failAll`, the key may belong to a newer request.
    if (inflight.get(key) === answer) inflight.delete(key);
    if ("svg" in a) cache.set(key, a.svg);
    return a;
  });
  inflight.set(key, answer);
  return answer;
}

function onPageMessage(data: string) {
  let msg: { id?: number; svg?: string; error?: string; ready?: boolean };
  try {
    msg = JSON.parse(data);
  } catch {
    return;
  }
  if (msg.ready) {
    queue.ready();
    return;
  }
  const done = msg.id === undefined ? undefined : waiting.get(msg.id);
  if (!done || msg.id === undefined) return;
  waiting.delete(msg.id);
  done(msg.svg !== undefined ? { svg: msg.svg } : { error: msg.error ?? "The diagram has an error." });
}

async function readFile(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  return response.text();
}

/** The one hidden web view that renders every diagram. It has no size, is not shown and takes
 * no focus. `App` mounts it once, inside `Workspace`, while `mermaidNeeded`. */
export function MermaidHost() {
  const html = signal<string | null>(null);
  let gone = false;
  // The queue follows this component, not the previews. When a preview moves to another pane,
  // `needed` can change twice at once, and then this component and its page stay.
  cleanup(() => {
    gone = true;
    page = null;
    queue.reset();
  });
  async function load() {
    const ok = await WebView.available();
    available.set(ok);
    if (!ok || gone) return;
    const scripts = await Promise.all([readFile(mermaidUrl), readFile(pageUrl)]);
    if (!gone) html.set(pageHtml(scripts));
  }
  load().catch((e) => {
    console.error("mermaid:", e);
    if (gone) return;
    failAll("Mermaid did not load.");
    // The next diagram tries again.
    needed.set(false);
  });
  return (
    <If when={html()}>
      <WebView
        ref={(n) => {
          page = n ?? null;
        }}
        html={html() ?? ""}
        focusable={false}
        accessibilityElementsHidden={true}
        style={{ position: "absolute", width: 0, height: 0, opacity: 0 }}
        testID="mermaid-host"
        onMessage={(e: { data: string }) => onPageMessage(e.data)}
      />
    </If>
  );
}

type Shown =
  | { kind: "pending" }
  | { kind: "ok"; svg: string; width: number; height: number }
  | { kind: "error"; error: string };

/** The code as it is, with one line for why it is not a diagram. */
function Fallback(props: { code: string; error: string }) {
  return (
    <View class="gap-1 p-2 rounded-(--radius) bg-muted" testID="mermaid-fallback">
      <Text class="font-mono text-[13px] text-foreground">
        {props.code}
      </Text>
      <Text class="text-[12px] text-muted-foreground">{props.error}</Text>
    </View>
  );
}

/** A Mermaid diagram of `code`, drawn as an image. It shows a placeholder while it renders, and
 * the code with the error when it cannot. */
export function MermaidDiagram(props: { code: string }) {
  listenForTheme();
  const shown = signal<Shown>({ kind: "pending" });
  let latest = 0;
  effect(() => {
    const code = props.code;
    const c = colors();
    const ok = available();
    const turn = ++latest;
    if (ok === false) {
      shown.set({ kind: "error", error: "Diagrams need a web view, and this platform has none." });
      return;
    }
    if (!c) return;
    const hit = cache.get(cacheKey(code, c));
    if (hit === undefined) shown.set({ kind: "pending" });
    render(code, c).then((a) => {
      if (turn !== latest) return;
      if ("error" in a) {
        shown.set({ kind: "error", error: errorLine(a.error) });
        return;
      }
      const size = svgSize(a.svg);
      if (!size) shown.set({ kind: "error", error: "The diagram has no size." });
      else shown.set({ kind: "ok", svg: fixedSvg(a.svg, size), ...size });
    });
  });
  const drawn = () => {
    const s = shown();
    return s.kind === "ok" ? s : undefined;
  };
  const failed = () => {
    const s = shown();
    return s.kind === "error" ? s : undefined;
  };
  return (
    <View class="self-start max-w-full" testID="mermaid-diagram">
      <If when={drawn()}>
        {(d) => (
          <Scroll horizontal class="max-w-full">
            <Drawing markup={d().svg} width={d().width} height={d().height} />
          </Scroll>
        )}
      </If>
      <If when={shown().kind === "pending"}>
        <Text class="text-[13px] text-muted-foreground">Drawing the diagram</Text>
      </If>
      <If when={failed()}>{(f) => <Fallback code={props.code} error={f().error} />}</If>
    </View>
  );
}
