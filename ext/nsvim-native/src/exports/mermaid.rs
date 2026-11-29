//! `Mermaid`: what the Mermaid diagrams need from Rust (`src/mermaid-diagram.tsx`). It gives
//! the page for the hidden web view and the colours of the theme now on screen.

use std::cell::RefCell;

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::theme::Palette;

/// Mermaid's own script, from npm (MIT, `assets/mermaid/LICENSE`).
const MERMAID_JS: &str = include_str!("../../../../assets/mermaid/mermaid.min.js");

/// The glue of the page: it renders what the app posts and posts the SVG back.
const GLUE_JS: &str = include_str!("mermaid_glue.js");

/// The colours that Mermaid's `themeVariables` take, as `#rrggbb`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MermaidColors {
    /// The theme is a light one.
    pub light: bool,
    pub background: String,
    pub foreground: String,
    pub muted: String,
    pub muted_foreground: String,
    pub border: String,
    pub primary: String,
    pub primary_foreground: String,
    pub raised: String,
    pub warning: String,
    pub destructive: String,
}

impl MermaidColors {
    fn of(p: &Palette) -> MermaidColors {
        // The background may be translucent. A diagram needs an opaque one.
        let opaque = |c: crate::color::Color| c.alpha(1.0).to_hex();
        MermaidColors {
            light: p.light,
            background: opaque(p.bg),
            foreground: opaque(p.fg),
            muted: opaque(p.bg2),
            muted_foreground: opaque(p.fg2),
            border: opaque(p.bd),
            primary: opaque(p.ac),
            primary_foreground: opaque(p.on),
            raised: opaque(p.bg3),
            warning: opaque(p.warn),
            destructive: opaque(p.err),
        }
    }
}

#[derive(Default)]
struct Shown {
    last: Option<MermaidColors>,
    next: u64,
    listeners: Vec<(u64, Callback<MermaidColors>)>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
}

/// Tells the diagrams the palette now on screen. `Workspace` calls it with each theme change.
pub fn publish_palette(p: &Palette) {
    let now = MermaidColors::of(p);
    let listeners: Vec<Callback<MermaidColors>> = SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        if s.last.as_ref() == Some(&now) {
            return Vec::new();
        }
        s.last = Some(now.clone());
        s.listeners.iter().map(|(_, l)| l.clone()).collect()
    });
    for l in listeners {
        l.post(now.clone());
    }
}

/// The Mermaid diagrams in a Markdown preview.
#[module]
pub struct Mermaid;

#[module]
impl Mermaid {
    /// The page for the hidden web view: a strict content security policy, Mermaid and the glue.
    /// The page has no network access.
    pub fn page() -> String {
        let csp = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'";
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\">\
             <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
             </head><body><script>{MERMAID_JS}</script><script>{GLUE_JS}</script></body></html>"
        )
    }

    /// Calls `listener` with the theme colours now, and after each theme change.
    pub fn on_theme(#[args(colors)] listener: Callback<MermaidColors>) -> Stop {
        let id = SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            let id = s.next;
            s.next += 1;
            s.listeners.push((id, listener.clone()));
            if let Some(last) = s.last.clone() {
                listener.post(last);
            }
            id
        });
        Stop::new(move || SHOWN.with(|s| s.borrow_mut().listeners.retain(|(i, _)| *i != id)))
    }
}

/// The props of [`Drawing`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct DrawingProps {
    /// The SVG document as text (required).
    pub markup: Prop<String>,
    /// The width in points (required).
    pub width: Prop<f32>,
    /// The height in points (required).
    pub height: Prop<f32>,
}

/// An SVG document, drawn as an image. NSH's `svg` element draws no text, so a diagram in it
/// has no labels. The image path draws text with the system fonts.
#[component]
pub fn Drawing(props: DrawingProps) -> impl IntoElement {
    let (markup, width, height) = (props.markup, props.width, props.height);
    image(move || ImageSrc::svg_markup(&markup.get())).w(move || px(width.get())).h(move || px(height.get())).flex_shrink_0().into_element()
}
