//! Fullscreen presentation player.
//!
//! The deck is derived from the sheet exactly like `slide_sidebar`'s preview,
//! and both share `slide_sidebar::palette`, so a theme picked in the sidebar is
//! what the audience sees. The player letterboxes to the configured aspect
//! ratio, reveals content bullets one at a time, and keeps the chrome (counter,
//! progress, hint) fading out of the way while someone is talking.
use crate::editor::slide_sidebar::{palette, slide_aspect, slide_delivery, slide_theme};
use crate::editor::text;
use eframe::egui::{self, Area, Color32, FontId, Galley, Id, Key, Painter, Rect, Vec2};
use serde_json::Value;
use std::sync::Arc;

/// How a slide is laid out once it reaches the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideKind {
    /// Opening slide: centred title plus the outline of the whole map.
    Cover,
    /// A topic that carries no content of its own — drawn as a divider.
    Section,
    /// A topic with children and/or a note — title plus revealed bullets.
    Content,
}

#[derive(Clone, Debug, Default)]
pub struct PitchState {
    pub active: bool,
    pub slide: usize,
    pub revealed: usize,
    pub transition: f32,
    /// Seconds since the last bullet appeared, so new bullets can fade in.
    reveal_age: f32,
    notes: bool,
    /// Seconds of pointer stillness; drives the auto-hiding chrome.
    idle: f32,
    help: f32,
    entered: bool,
    fullscreen: bool,
    cursor_hidden: bool,
}

impl PitchState {
    /// Enter the player at a specific slide (used by `--panel pitch:<n>`).
    pub fn open_at(&mut self, slide: usize, revealed: usize, notes: bool) {
        self.start();
        self.slide = slide;
        self.revealed = revealed;
        self.notes = notes;
    }

    /// Enter the player from the first slide.
    pub fn start(&mut self) {
        self.active = true;
        self.slide = 0;
        self.revealed = 0;
        self.transition = 0.0;
        self.reveal_age = 0.0;
        self.notes = false;
        self.idle = 0.0;
        self.help = 0.0;
        self.entered = false;
    }
}

#[derive(Clone, Debug)]
pub struct SlideFrame {
    pub title: String,
    pub subtitle: Option<String>,
    /// Ancestors of this topic, joined for a quiet breadcrumb above the title.
    pub crumb: Option<String>,
    /// The topic asks for its list to appear in one go instead of one by one.
    pub at_once: bool,
    pub bullets: Vec<String>,
    pub note: Option<String>,
    pub kind: SlideKind,
}

fn is_skipped(topic: &Value) -> bool {
    topic["extensions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["provider"] == "org.xmind.ui.ice-cream-pancake")
        .and_then(|e| e["content"]["topic-slide-visibility"].as_str())
        == Some("skip")
}

fn label(topic: &Value, fallback: &str) -> String {
    let t = text(topic, "title");
    if t.is_empty() { fallback.to_owned() } else { t.to_owned() }
}

fn note_of(topic: &Value) -> Option<String> {
    topic
        .pointer("/notes/plain/content")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
}

fn bullets_of(topic: &Value) -> Vec<String> {
    topic["children"]["attached"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| !is_skipped(c))
        .map(|c| label(c, "未命名主题"))
        .collect()
}

pub fn build_deck(sheet: &Value) -> Vec<SlideFrame> {
    let root = &sheet["rootTopic"];
    let root_title = label(root, "MindCraft");
    let sheet_title = text(sheet, "title");
    let agenda = bullets_of(root);
    let mut deck = vec![SlideFrame {
        title: root_title.clone(),
        subtitle: (!sheet_title.is_empty() && sheet_title != root_title).then(|| sheet_title.to_owned()),
        bullets: if agenda.len() <= 10 { agenda } else { vec![] },
        note: note_of(root),
        crumb: None,
        at_once: false,
        kind: SlideKind::Cover,
    }];

    fn walk(node: &Value, trail: &str, out: &mut Vec<SlideFrame>) {
        let Some(arr) = node["children"]["attached"].as_array() else {
            return;
        };
        for child in arr {
            if is_skipped(child) {
                continue;
            }
            let title = label(child, "未命名分支");
            let crumb = if trail.is_empty() {
                None
            } else {
                Some(trail.to_owned())
            };
            let next_trail = if trail.is_empty() {
                title.clone()
            } else {
                format!("{trail} · {title}")
            };
            let bullets = bullets_of(child);
            let note = note_of(child);
            let at_once = slide_delivery(child) == "all-at-once";
            let kind = if bullets.is_empty() && note.is_none() {
                SlideKind::Section
            } else {
                SlideKind::Content
            };
            out.push(SlideFrame {
                title,
                subtitle: None,
                crumb,
                at_once,
                bullets,
                note,
                kind,
            });
            walk(child, &next_trail, out);
        }
    }
    walk(root, &root_title, &mut deck);
    deck
}

/// Bullets that have to be stepped through before the slide is complete.
fn reveals(frame: &SlideFrame) -> usize {
    match frame.kind {
        SlideKind::Content if !frame.at_once => frame.bullets.len(),
        _ => 0,
    }
}

fn shown(frame: &SlideFrame, revealed: usize) -> usize {
    match frame.kind {
        SlideKind::Content => revealed.min(frame.bullets.len()),
        _ => frame.bullets.len(),
    }
}

pub fn advance(state: &mut PitchState, deck: &[SlideFrame]) {
    let Some(frame) = deck.get(state.slide) else { return };
    if state.revealed < reveals(frame) {
        state.revealed += 1;
        state.reveal_age = 0.0;
    } else if state.slide + 1 < deck.len() {
        state.slide += 1;
        state.revealed = 0;
        state.reveal_age = 0.0;
        state.transition = 0.0;
    }
}

pub fn retreat(state: &mut PitchState, deck: &[SlideFrame]) {
    if state.revealed > 0 {
        state.revealed -= 1;
        state.reveal_age = 0.0;
    } else if state.slide > 0 {
        state.slide -= 1;
        state.revealed = deck.get(state.slide).map_or(0, reveals);
        state.transition = 0.0;
    }
}

fn ratio(aspect: &str) -> Option<f32> {
    match aspect {
        "16:9" => Some(16. / 9.),
        "4:3" => Some(4. / 3.),
        "9:16" => Some(9. / 16.),
        "3:4" => Some(3. / 4.),
        _ => None,
    }
}

/// The slide box inside the window. `Auto` fills the window; a configured
/// ratio is letterboxed and centred so the audience sees the same framing the
/// sidebar preview shows.
pub fn fit_frame(screen: Rect, aspect: &str) -> Rect {
    let Some(r) = ratio(aspect) else { return screen };
    let mut w = screen.width();
    let mut h = w / r;
    if h > screen.height() {
        h = screen.height();
        w = h * r;
    }
    Rect::from_center_size(screen.center(), Vec2::new(w, h))
}

/// The mat behind the slide box: a shade darker than the slide on either theme,
/// so the letterbox reads as a deliberate frame rather than a colour mismatch.
fn dim(c: Color32) -> Color32 {
    let light = u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 384;
    let f = if light { 0.9 } else { 0.45 };
    let ch = |v: u8| (f32::from(v) * f).min(255.0) as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

fn laid(p: &Painter, s: &str, size: f32, color: Color32, wrap: f32) -> Arc<Galley> {
    p.layout(s.to_owned(), FontId::proportional(size), color, wrap.max(32.0))
}

fn centered(p: &Painter, galley: &Arc<Galley>, cx: f32, y: f32, color: Color32) {
    p.galley(egui::pos2(cx - galley.size().x * 0.5, y), galley.clone(), color);
}

fn draw_cover(
    p: &Painter,
    r: Rect,
    s: f32,
    frame: &SlideFrame,
    fade: f32,
    fg: Color32,
    accent: Color32,
) {
    let pad = 84.0 * s;
    let inner = r.shrink2(Vec2::new(pad, pad * 0.7));
    let ink = fg.gamma_multiply(fade);
    let title = laid(p, &frame.title, 46.0 * s, ink, inner.width() * 0.86);
    let sub = frame
        .subtitle
        .as_ref()
        .map(|t| laid(p, t, 18.0 * s, accent.gamma_multiply(fade), inner.width() * 0.7));
    let agenda: Vec<Arc<Galley>> = frame
        .bullets
        .iter()
        .take(10)
        .map(|b| laid(p, b, 17.0 * s, fg.gamma_multiply(fade * 0.82), inner.width() * 0.5))
        .collect();
    let gap = 14.0 * s;
    let agenda_h: f32 = agenda.iter().map(|g| g.size().y + gap).sum();
    let block = title.size().y
        + 26.0 * s
        + sub.as_ref().map_or(0.0, |g| g.size().y + 18.0 * s)
        + if agenda.is_empty() { 0.0 } else { 24.0 * s + agenda_h };
    let mut y = inner.top() + ((inner.height() - block) * 0.5).max(0.0);
    centered(p, &title, inner.center().x, y, ink);
    y += title.size().y + 20.0 * s;
    let rule_w = (title.size().x * 0.32).clamp(48.0 * s, 220.0 * s);
    p.rect_filled(
        Rect::from_center_size(egui::pos2(inner.center().x, y), Vec2::new(rule_w, 3.0 * s)),
        2.0 * s,
        accent.gamma_multiply(fade),
    );
    y += 6.0 * s + if sub.is_some() { 16.0 * s } else { 12.0 * s };
    if let Some(g) = &sub {
        centered(p, g, inner.center().x, y, accent.gamma_multiply(fade));
        y += g.size().y + 22.0 * s;
    }
    if !agenda.is_empty() {
        let col_w = agenda.iter().map(|g| g.size().x).fold(0.0_f32, f32::max);
        let x = inner.center().x - col_w * 0.5 - 11.0 * s;
        for g in &agenda {
            p.circle_filled(
                egui::pos2(x, y + g.size().y * 0.5),
                2.6 * s,
                accent.gamma_multiply(fade * 0.75),
            );
            p.galley(egui::pos2(x + 11.0 * s, y), g.clone(), fg);
            y += g.size().y + gap;
        }
    }
}

fn draw_section(
    p: &Painter,
    r: Rect,
    s: f32,
    frame: &SlideFrame,
    fade: f32,
    fg: Color32,
    accent: Color32,
) {
    let pad = 84.0 * s;
    let inner = r.shrink2(Vec2::new(pad, pad * 0.7));
    let ink = fg.gamma_multiply(fade);
    let crumb = frame
        .crumb
        .as_ref()
        .map(|t| laid(p, t, 12.5 * s, accent.gamma_multiply(fade * 0.75), inner.width() * 0.8));
    let title = laid(p, &frame.title, 42.0 * s, ink, inner.width() * 0.8);
    let note = frame
        .note
        .as_ref()
        .map(|t| laid(p, t, 17.0 * s, fg.gamma_multiply(fade * 0.7), inner.width() * 0.62));
    let block = crumb.as_ref().map_or(0.0, |g| g.size().y + 12.0 * s)
        + title.size().y
        + 30.0 * s
        + note.as_ref().map_or(0.0, |g| g.size().y + 20.0 * s);
    let mut y = inner.top() + ((inner.height() - block) * 0.5).max(0.0);
    if let Some(g) = &crumb {
        centered(p, g, inner.center().x, y, accent);
        y += g.size().y + 12.0 * s;
    }
    centered(p, &title, inner.center().x, y, ink);
    y += title.size().y + 22.0 * s;
    p.rect_filled(
        Rect::from_center_size(
            egui::pos2(inner.center().x, y),
            Vec2::new(56.0 * s, 3.0 * s),
        ),
        2.0 * s,
        accent.gamma_multiply(fade),
    );
    y += 8.0 * s + if note.is_some() { 14.0 * s } else { 0.0 };
    if let Some(g) = &note {
        centered(p, g, inner.center().x, y, fg.gamma_multiply(fade * 0.7));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_content(
    p: &Painter,
    r: Rect,
    s: f32,
    frame: &SlideFrame,
    fade: f32,
    shown: usize,
    reveal_age: f32,
    fg: Color32,
    accent: Color32,
) {
    let pad = 72.0 * s;
    let inner = r.shrink2(Vec2::new(pad, pad * 0.8));
    let ink = fg.gamma_multiply(fade);
    // Bullets hang in a gutter so the title and the text share one margin.
    let gutter = 26.0 * s;
    let text_left = inner.left() + gutter;
    let wrap = (inner.width() * 0.74).min(820.0 * s) - gutter;
    let crumb = frame
        .crumb
        .as_ref()
        .map(|t| laid(p, t, 12.5 * s, accent.gamma_multiply(fade * 0.8), inner.width() * 0.8));
    let mut y = inner.top();
    if let Some(g) = &crumb {
        p.galley(egui::pos2(text_left, y), g.clone(), accent);
        y += g.size().y + 10.0 * s;
    }
    let title = laid(p, &frame.title, 34.0 * s, ink, inner.width() * 0.86 - gutter);
    p.galley(egui::pos2(text_left, y), title.clone(), ink);
    y += title.size().y + 14.0 * s;
    p.rect_filled(
        Rect::from_min_size(egui::pos2(text_left, y), Vec2::new(48.0 * s, 3.0 * s)),
        2.0 * s,
        accent.gamma_multiply(fade),
    );
    let list_top = y + 26.0 * s;
    let avail = inner.bottom() - list_top;

    // Sparse slides get larger type; the shrink loop still guarantees a fit.
    let base = if shown <= 2 {
        30.0
    } else if shown <= 4 {
        26.0
    } else if shown <= 7 {
        22.0
    } else {
        18.0
    } * s;
    let cap = 12.min(shown);
    let mut size = base;
    let (galleys, gap) = loop {
        let galleys: Vec<Arc<Galley>> = frame
            .bullets
            .iter()
            .take(cap)
            .map(|b| laid(p, b, size, fg, wrap))
            .collect();
        let gap = (size * 0.58).max(8.0);
        let h: f32 = galleys.iter().map(|g| g.size().y + gap).sum();
        if h <= avail || size <= 12.0 * s {
            break (galleys, gap);
        }
        size *= 0.92;
    };
    // Only a slide that ran out of room (or of the 12-line budget) says so, and
    // only once every bullet has been revealed.
    let over = if shown >= frame.bullets.len() {
        frame.bullets.len().saturating_sub(cap)
    } else {
        0
    };

    let list_h: f32 = galleys.iter().map(|g| g.size().y + gap).sum();
    // Centre short lists in the space below the rule, top-align long ones.
    let slack = (avail - list_h).max(0.0);
    let mut y = list_top + (slack * 0.34).min(150.0 * s);
    let newest = shown.saturating_sub(1) as f32;
    for (idx, galley) in galleys.iter().enumerate() {
        // Stagger: the freshest bullet fades in, older ones stay put.
        let age = reveal_age * 5.0 - (newest - idx as f32) * 0.45;
        let a = age.clamp(0.0, 1.0);
        let color = fg.gamma_multiply(fade * (0.3 + 0.7 * a));
        let dot = accent.gamma_multiply(fade * (0.3 + 0.7 * a) * 0.9);
        let dy = (1.0 - a) * 6.0 * s;
        p.circle_filled(
            egui::pos2(inner.left() + 7.0 * s, y + galley.size().y * 0.5 + dy),
            3.4 * s,
            dot,
        );
        p.galley(egui::pos2(text_left, y + dy), galley.clone(), color);
        y += galley.size().y + gap;
    }
    if over > 0 {
        let more = laid(p, &format!("还有 {over} 项未显示"), 12.5 * s, accent.gamma_multiply(fade * 0.75), wrap);
        p.galley(egui::pos2(text_left, y + 2.0 * s), more, accent);
    }
}

pub fn show(ctx: &egui::Context, sheet: &Value, state: &mut PitchState) {
    let deck = build_deck(sheet);
    if deck.is_empty() {
        state.active = false;
        return;
    }
    state.slide = state.slide.min(deck.len() - 1);
    state.revealed = state.revealed.min(reveals(&deck[state.slide]));
    let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.1);

    let first_frame = !state.entered;
    if first_frame {
        state.entered = true;
        state.help = 9.0;
        state.idle = 0.0;
        // Only take over the screen when a person is actually looking at it;
        // headless screenshot runs stay windowed.
        if ctx.input(|i| i.viewport().focused.unwrap_or(false)) {
            state.fullscreen = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }

    if state.transition < 1.0 {
        state.transition = (state.transition + dt * 5.0).min(1.0);
    }
    state.reveal_age += dt;
    let pointer_moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    state.idle = if pointer_moved { 0.0 } else { state.idle + dt };
    if state.help > 0.0 {
        state.help = (state.help - dt).max(0.0);
    }

    let mut exit = false;
    let mut step = 0i32;
    let mut first = false;
    let mut last = false;
    let mut flip = 0i32;
    if !first_frame {
        let (click, back) = ctx.input(|i| (i.pointer.primary_clicked(), i.pointer.secondary_clicked()));
        ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            if i.consume_key(none, Key::Escape) {
                exit = true;
            }
            for key in [Key::Space, Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Enter] {
                if i.consume_key(none, key) {
                    step += 1;
                }
            }
            for key in [Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace] {
                if i.consume_key(none, key) {
                    step -= 1;
                }
            }
            if i.consume_key(none, Key::Home) {
                first = true;
            }
            if i.consume_key(none, Key::End) {
                last = true;
            }
            if i.consume_key(none, Key::N) {
                flip += 1;
            }
            if i.consume_key(none, Key::F) {
                flip += 2;
            }
            if i.consume_key(none, Key::H) || i.consume_key(none, egui::Key::Questionmark) {
                state.help = 9.0;
            }
        });
        if click {
            step += 1;
        }
        if back {
            step -= 1;
        }
        if state.help > 0.0 || step != 0 {
            state.help = 0.0_f32.max(state.help - if step != 0 { 4.0 } else { 0.0 });
        }
    }
    if flip % 2 == 1 {
        state.notes = !state.notes;
    }
    if flip >= 2 {
        state.fullscreen = !state.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(state.fullscreen));
    }
    state.help = state.help.max(0.0);
    if state.help > 0.0 && state.idle > 12.0 {
        state.help = 0.0;
    }

    if exit {
        state.active = false;
        if state.fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            state.fullscreen = false;
        }
        if state.cursor_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
            state.cursor_hidden = false;
        }
        return;
    }
    if first {
        state.slide = 0;
        state.revealed = 0;
        state.transition = 0.0;
    }
    if last {
        state.slide = deck.len() - 1;
        state.revealed = reveals(&deck[state.slide]);
    }
    for _ in 0..step.max(0) {
        advance(state, &deck);
    }
    for _ in 0..(-step).max(0) {
        retreat(state, &deck);
    }

    // Chrome hides itself while presenting.
    let chrome = (1.0 - ((state.idle - 2.2) / 0.7).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let hide_cursor = state.idle > 2.2;
    if hide_cursor != state.cursor_hidden {
        state.cursor_hidden = hide_cursor;
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!hide_cursor));
    }
    if chrome < 1.0 || state.transition < 1.0 {
        ctx.request_repaint();
    }

    let theme = slide_theme(&sheet["rootTopic"]).to_owned();
    let aspect = slide_aspect(&sheet["rootTopic"]).to_owned();
    let (bg, fg, accent) = palette(&theme);
    let screen = ctx.screen_rect();
    let stage = fit_frame(screen, &aspect);
    let s = (stage.height() / 720.0).clamp(0.55, 2.4);
    let fade = state.transition.clamp(0.0, 1.0);
    let frame = &deck[state.slide];
    let visible = shown(frame, state.revealed);

    Area::new(Id::new("pitch-player"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            p.rect_filled(screen, 0.0, dim(bg));
            p.rect_filled(stage, 0.0, bg);
            let dy = (1.0 - fade) * 14.0 * s;
            let view = stage.translate(Vec2::new(0.0, dy));
            match frame.kind {
                SlideKind::Cover => draw_cover(&p, view, s, frame, fade, fg, accent),
                SlideKind::Section => draw_section(&p, view, s, frame, fade, fg, accent),
                SlideKind::Content => draw_content(
                    &p,
                    view,
                    s,
                    frame,
                    fade,
                    visible,
                    state.reveal_age,
                    fg,
                    accent,
                ),
            }

            let notes_on = state.notes && frame.note.is_some();
            let band_h = 96.0 * s;
            let hud_y = stage.bottom() - if notes_on { band_h + 24.0 * s } else { 26.0 * s };
            if notes_on {
                if let Some(note) = &frame.note {
                    let band = Rect::from_min_max(
                        egui::pos2(stage.left(), stage.bottom() - band_h),
                        stage.right_bottom(),
                    );
                    p.rect_filled(band, 0.0, fg.gamma_multiply(0.07));
                    p.rect_filled(
                        Rect::from_min_size(band.left_top(), Vec2::new(band.width(), 1.0 * s)),
                        0.0,
                        fg.gamma_multiply(0.12),
                    );
                    let g = laid(&p, note, 14.0 * s, fg.gamma_multiply(0.82), stage.width() - 96.0 * s);
                    p.galley(
                        egui::pos2(band.left() + 48.0 * s, band.top() + 18.0 * s),
                        g,
                        fg,
                    );
                }
            }

            // Progress hairline along the bottom of the stage.
            let track = Rect::from_min_max(
                egui::pos2(stage.left(), stage.bottom() - 3.0 * s),
                stage.right_bottom(),
            );
            p.rect_filled(track, 0.0, fg.gamma_multiply(0.10));
            let done = (state.slide + 1) as f32 / deck.len() as f32;
            p.rect_filled(
                Rect::from_min_max(
                    track.left_top(),
                    egui::pos2(track.left() + track.width() * done, track.bottom()),
                ),
                0.0,
                accent.gamma_multiply(0.85),
            );

            let alpha = chrome;
            if alpha > 0.02 {
                let ink = fg.gamma_multiply(alpha * 0.72);
                let counter = format!("{} / {}", state.slide + 1, deck.len());
                let cg = laid(&p, &counter, 13.0 * s, ink, 200.0 * s);
                p.galley(egui::pos2(stage.left() + 30.0 * s, hud_y), cg, ink);
                let hint = if state.help > 0.0 {
                    "空格 下一张 · ← 上一张 · N 备注 · F 全屏 · Esc 退出"
                } else {
                    "N 备注 · F 全屏"
                };
                let hg = laid(&p, hint, 13.0 * s, ink, stage.width() - 120.0 * s);
                p.galley(
                    egui::pos2(stage.right() - 30.0 * s - hg.size().x, hud_y),
                    hg,
                    ink,
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "title": "季度汇报",
            "rootTopic": {
                "id": "r", "title": "年度规划",
                "children": {"attached": [
                    {"id": "a", "title": "第一部分", "children": {"attached": [
                        {"id": "a1", "title": "要点 1"},
                        {"id": "a2", "title": "要点 2"}
                    ]}},
                    {"id": "b", "title": "隐藏分支", "extensions": [{"provider": "org.xmind.ui.ice-cream-pancake", "content": {"topic-slide-visibility": "skip"}}]},
                    {"id": "c", "title": "第二部分"}
                ]}
            }
        })
    }

    #[test]
    fn builds_deck_respecting_skip_visibility_and_navigates() {
        let deck = build_deck(&sample());
        assert_eq!(deck.len(), 5); // cover + 第一部分 + 要点1 + 要点2 + 第二部分
        assert_eq!(deck[0].kind, SlideKind::Cover);
        assert_eq!(deck[0].title, "年度规划");
        assert_eq!(deck[0].bullets, vec!["第一部分", "第二部分"]);
        assert_eq!(deck[1].title, "第一部分");
        assert_eq!(deck[1].bullets, vec!["要点 1", "要点 2"]);
        assert_eq!(deck[1].kind, SlideKind::Content);
        assert_eq!(deck[2].kind, SlideKind::Section);
        assert!(!deck.iter().any(|s| s.title == "隐藏分支"));
    }

    #[test]
    fn cover_advances_on_the_first_press_instead_of_revealing_agenda() {
        let deck = build_deck(&sample());
        let mut state = PitchState::default();
        state.start();
        advance(&mut state, &deck);
        assert_eq!(state.slide, 1, "the cover has nothing to reveal");
        assert_eq!(state.revealed, 0);
    }

    #[test]
    fn content_reveals_bullets_one_by_one_then_moves_on() {
        let deck = build_deck(&sample());
        let mut state = PitchState { slide: 1, ..PitchState::default() };
        advance(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (1, 1));
        advance(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (1, 2));
        advance(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (2, 0));
        assert_eq!(shown(&deck[1], 2), 2);
    }

    #[test]
    fn retreat_restores_a_fully_revealed_slide_and_stops_at_the_start() {
        let deck = build_deck(&sample());
        let mut state = PitchState { slide: 2, ..PitchState::default() };
        retreat(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (1, 2));
        retreat(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (1, 1));
        retreat(&mut state, &deck);
        retreat(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (0, 0));
        retreat(&mut state, &deck);
        assert_eq!((state.slide, state.revealed), (0, 0));
    }

    fn render(ctx: &egui::Context, sheet: &Value, state: &mut PitchState, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(1200.0, 700.0),
            )),
            ..Default::default()
        };
        let sheet = sheet.clone();
        let _ = ctx.clone().run(input, |c| show(c, &sheet, state));
    }

    fn key(k: Key) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn space_and_arrows_walk_the_deck_through_the_real_render_path() {
        let ctx = egui::Context::default();
        let sheet = sample();
        let mut state = PitchState::default();
        state.start();
        // The first frame only arms the player and swallows the activating click.
        render(&ctx, &sheet, &mut state, vec![]);
        assert_eq!(state.slide, 0);
        render(&ctx, &sheet, &mut state, vec![key(Key::Space)]);
        assert_eq!(state.slide, 1, "space leaves the cover");
        render(&ctx, &sheet, &mut state, vec![key(Key::Space)]);
        assert_eq!((state.slide, state.revealed), (1, 1), "first bullet");
        render(&ctx, &sheet, &mut state, vec![key(Key::ArrowLeft)]);
        assert_eq!((state.slide, state.revealed), (1, 0));
        render(&ctx, &sheet, &mut state, vec![key(Key::End)]);
        assert_eq!(state.slide, 4);
        render(&ctx, &sheet, &mut state, vec![key(Key::Home)]);
        assert_eq!(state.slide, 0);
        render(&ctx, &sheet, &mut state, vec![key(Key::Escape)]);
        assert!(!state.active, "escape leaves the player");
    }

    #[test]
    fn all_at_once_topics_and_breadcrumbs_come_from_the_sheet() {
        let sheet = json!({
            "rootTopic": {"id": "r", "title": "Root", "children": {"attached": [
                {"id": "a", "title": "分支", "children": {"attached": [
                    {"id": "a1", "title": "一"},
                    {"id": "a2", "title": "二"}
                ]}, "extensions": [{"provider": "org.xmind.ui.ice-cream-pancake",
                                   "content": {"list-slide-delivery": "all-at-once"}}]}
            ]}}
        });
        let deck = build_deck(&sheet);
        assert_eq!(deck[1].title, "分支");
        assert!(deck[1].at_once);
        assert_eq!(deck[1].crumb.as_deref(), Some("Root"));
        assert_eq!(reveals(&deck[1]), 0, "an all-at-once list is not stepped");
        assert_eq!(deck[2].crumb.as_deref(), Some("Root · 分支"));
        assert!(!deck[2].at_once);
    }

    #[test]
    fn aspect_ratio_letterboxes_inside_the_window() {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1200.0, 600.0));
        let wide = fit_frame(screen, "16:9");
        assert!((wide.width() / wide.height() - 16.0 / 9.0).abs() < 0.01);
        assert!(screen.contains_rect(wide));
        assert!((wide.center() - screen.center()).length() < 0.01);
        let tall = fit_frame(screen, "9:16");
        assert!((tall.width() / tall.height() - 9.0 / 16.0).abs() < 0.01);
        assert!((tall.height() - 600.0).abs() < 0.01);
        assert_eq!(fit_frame(screen, "Auto"), screen);
    }

    #[test]
    fn player_uses_the_same_palette_as_the_sidebar_preview() {
        let sheet = json!({"rootTopic": {"extensions": [{"provider": "org.xmind.ui.ice-cream-pancake",
            "content": {"slide-appearance": "midnight-rose", "slide-aspect-ratio": "4:3"}}]}});
        let root = &sheet["rootTopic"];
        assert_eq!(slide_theme(root), "midnight-rose");
        assert_eq!(slide_aspect(root), "4:3");
        let (bg, _, accent) = palette(slide_theme(root));
        assert_eq!(bg, Color32::from_rgb(0x01, 0x05, 0x18));
        assert_eq!(accent, Color32::from_rgb(0x9e, 0xae, 0xff));
    }
}
