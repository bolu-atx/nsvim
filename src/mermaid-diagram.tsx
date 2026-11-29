// Mermaid diagrams. NSH's script runtime has no DOM, so Mermaid runs in one hidden web view
// (`MermaidHost`, mounted once). `MermaidDiagram` asks it for an SVG and draws the SVG with
// NSH's image view (`Drawing`). Rust gives the page (`Mermaid.page`) and the theme colours.
//
// The app posts `{ id, code, themeVariables }`. The page answers `{ id, svg }` or `{ id, error }`,
// and `{ ready: true }` once when it can take requests.

import { effect, Scroll, signal, Text, View, WebView, type WebViewRef } from "nsh";
import { Mermaid, Drawing, type MermaidColors } from "nsvim-native";
import { cacheKey, errorLine, fixedSvg, makeQueue, svgSize, themeVariables } from "./mermaid-logic";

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
    inflight.delete(key);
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

/** The one hidden web view that renders every diagram. It has no size, is not shown and takes
 * no focus. Mount it once, inside `Workspace`. */
export function MermaidHost() {
  listenForTheme();
  WebView.available().then((ok) => available.set(ok));
  return (
    <If when={available()}>
      <WebView
        ref={(n) => {
          page = n ?? null;
          if (!n) queue.reset();
        }}
        html={Mermaid.page()}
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
