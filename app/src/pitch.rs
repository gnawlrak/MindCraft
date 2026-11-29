use crate::editor::text;
use eframe::egui::{self, Area, Color32, FontId, Id, Key, Rect, RichText, Stroke, Vec2};
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct PitchState {
    pub active: bool,
    pub slide: usize,
    pub revealed: usize,
    pub transition: f32,
}

#[derive(Clone, Debug)]
pub struct SlideFrame {
    pub title: String,
    pub subtitle: Option<String>,
    pub bullets: Vec<String>,
    pub note: Option<String>,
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

pub fn build_deck(sheet: &Value) -> Vec<SlideFrame> {
    let root = &sheet["rootTopic"];
    let root_title = text(root, "title");
    let root_title = if root_title.is_empty() { "MindCraft" } else { root_title };
    let sheet_title = text(sheet, "title");
    let mut deck = vec![SlideFrame {
        title: root_title.to_owned(),
        subtitle: (!sheet_title.is_empty()).then(|| sheet_title.to_owned()),
        bullets: root["children"]["attached"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| !is_skipped(c))
            .map(|c| {
                let t = text(c, "title");
                if t.is_empty() { "未命名主题".into() } else { t.to_owned() }
            })
            .collect(),
        note: root
            .pointer("/notes/plain/content")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    }];

    fn walk_branches(node: &Value, out: &mut Vec<SlideFrame>) {
        if let Some(arr) = node["children"]["attached"].as_array() {
            for child in arr {
                if is_skipped(child) {
                    continue;
                }
                let title = text(child, "title");
                let title = if title.is_empty() { "未命名分支" } else { title };
                let bullets: Vec<String> = child["children"]["attached"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| !is_skipped(c))
                    .map(|c| {
                        let t = text(c, "title");
                        if t.is_empty() { "未命名主题".into() } else { t.to_owned() }
                    })
                    .collect();
                let note = child
                    .pointer("/notes/plain/content")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                out.push(SlideFrame {
                    title: title.to_owned(),
                    subtitle: None,
                    bullets,
                    note,
                });
                walk_branches(child, out);
            }
        }
    }
    walk_branches(root, &mut deck);
    deck
}

pub fn show(ctx: &egui::Context, sheet: &Value, state: &mut PitchState) {
    let deck = build_deck(sheet);
    if deck.is_empty() {
        state.active = false;
        return;
    }
    state.slide = state.slide.min(deck.len() - 1);
    let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.1);
    if state.transition < 1.0 {
        state.transition = (state.transition + dt * 4.5).min(1.0);
        ctx.request_repaint();
    }

    let cur_bullets = deck[state.slide].bullets.len();
    let mut next = false;
    let mut prev = false;
    let mut exit = false;
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
            exit = true;
        }
        if i.consume_key(egui::Modifiers::NONE, Key::Space)
            || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight)
            || i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)
        {
            next = true;
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
            || i.consume_key(egui::Modifiers::NONE, Key::ArrowUp)
        {
            prev = true;
        }
    });
    if exit {
        state.active = false;
        return;
    }
    if next {
        if state.revealed < cur_bullets {
            state.revealed += 1;
        } else if state.slide + 1 < deck.len() {
            state.slide += 1;
            state.revealed = 0;
            state.transition = 0.0;
        }
    } else if prev {
        if state.revealed > 0 {
            state.revealed -= 1;
        } else if state.slide > 0 {
            state.slide -= 1;
            state.revealed = deck[state.slide].bullets.len();
            state.transition = 0.0;
        }
    }

    let appearance = sheet["rootTopic"]["extensions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["provider"] == "org.xmind.ui.ice-cream-pancake")
        .and_then(|e| e["content"]["slide-appearance"].as_str())
        .unwrap_or("default");
    let (bg, fg, accent) = match appearance {
        "light" => (Color32::from_rgb(245, 246, 248), Color32::from_rgb(30, 34, 42), Color32::from_rgb(57, 73, 171)),
        "midnight-rose" => (Color32::from_rgb(10, 14, 34), Color32::WHITE, Color32::from_rgb(158, 174, 255)),
        _ => (Color32::from_rgb(20, 22, 28), Color32::from_rgb(244, 246, 250), Color32::from_rgb(92, 148, 245)),
    };

    Area::new(Id::new("pitch-player"))
        .fixed_pos(ctx.screen_rect().min)
        .show(ctx, |ui| {
            let rect = ctx.screen_rect();
            ui.painter().rect_filled(rect, 0.0, bg);
            let alpha = state.transition.clamp(0.15, 1.0);
            let frame = &deck[state.slide];

            let cx = rect.center().x;
            let mut y = rect.top() + rect.height() * 0.18 + (1.0 - alpha) * 16.0;
            let title_g = ui.painter().layout(
                frame.title.clone(),
                FontId::proportional(38.0),
                fg.gamma_multiply(alpha),
                (rect.width() * 0.78).max(200.0),
            );
            let title_h = title_g.size().y;
            ui.painter().galley(egui::pos2(cx - title_g.size().x * 0.5, y), title_g, fg);
            y += title_h + 12.0;

            if let Some(sub) = &frame.subtitle {
                let sg = ui.painter().layout_no_wrap(sub.clone(), FontId::proportional(18.0), accent.gamma_multiply(alpha));
                let sh = sg.size().y;
                ui.painter().galley(egui::pos2(cx - sg.size().x * 0.5, y), sg, accent);
                y += sh + 24.0;
            } else {
                y += 18.0;
            }

            let left = (cx - 320.0).max(rect.left() + 64.0);
            let max_w = (rect.right() - left - 64.0).max(200.0);
            for (idx, b) in frame.bullets.iter().take(state.revealed.max(if state.slide == 0 { frame.bullets.len() } else { state.revealed })).enumerate() {
                if idx > 9 { break; }
                ui.painter().circle_filled(egui::pos2(left, y + 12.0), 4.0, accent.gamma_multiply(alpha));
                let bgal = ui.painter().layout(b.clone(), FontId::proportional(22.0), fg.gamma_multiply(alpha), max_w);
                let bh = bgal.size().y;
                ui.painter().galley(egui::pos2(left + 16.0, y), bgal, fg);
                y += bh + 14.0;
            }

            if let Some(note) = &frame.note {
                let ng = ui.painter().layout(note.clone(), FontId::proportional(14.0), fg.gamma_multiply(0.65), (rect.width() * 0.7).max(200.0));
                ui.painter().galley(egui::pos2(cx - ng.size().x * 0.5, rect.bottom() - 88.0 - ng.size().y), ng, fg);
            }

            let hud = Rect::from_center_size(egui::pos2(cx, rect.bottom() - 34.0), Vec2::new(340.0, 36.0));
            ui.painter().rect(hud, 18.0, Color32::from_black_alpha(120), Stroke::new(1.0_f32, Color32::from_white_alpha(30)), egui::StrokeKind::Inside);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hud), |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(12.0);
                    if ui.button(RichText::new("上一页").color(Color32::WHITE)).clicked() && state.slide > 0 {
                        state.slide -= 1;
                        state.revealed = deck[state.slide].bullets.len();
                        state.transition = 0.0;
                    }
                    ui.label(RichText::new(format!("{} / {}", state.slide + 1, deck.len())).color(Color32::WHITE));
                    if ui.button(RichText::new("下一页").color(Color32::WHITE)).clicked() {
                        if state.revealed < cur_bullets {
                            state.revealed += 1;
                        } else if state.slide + 1 < deck.len() {
                            state.slide += 1;
                            state.revealed = 0;
                            state.transition = 0.0;
                        }
                    }
                    if ui.button(RichText::new("退出").color(Color32::WHITE)).clicked() {
                        state.active = false;
                    }
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_deck_respecting_skip_visibility_and_navigates() {
        let sheet = json!({
            "title": "季度汇报",
            "rootTopic": {
                "id": "r", "title": "年度规划",
                "children": {"attached": [
                    {"id": "a", "title": "第一部分", "children": {"attached": [{"id": "a1", "title": "要点 1"}]}},
                    {"id": "b", "title": "隐藏分支", "extensions": [{"provider": "org.xmind.ui.ice-cream-pancake", "content": {"topic-slide-visibility": "skip"}}]},
                    {"id": "c", "title": "第二部分"}
                ]}
            }
        });
        let deck = build_deck(&sheet);
        assert_eq!(deck.len(), 4); // cover + 第一部分 + 要点1 + 第二部分
        assert_eq!(deck[0].title, "年度规划");
        assert_eq!(deck[1].title, "第一部分");
        assert_eq!(deck[1].bullets, vec!["要点 1"]);
        assert!(!deck.iter().any(|s| s.title == "隐藏分支"));
    }
}
