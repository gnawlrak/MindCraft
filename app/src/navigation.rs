use super::{Action, Canvas, Map, View};
use eframe::egui::{Key, Rect, Vec2};
use serde_json::Value;

impl Canvas {
    pub fn reveal_next(&mut self, id: &str) { self.keyboard_reveal = Some(id.to_owned()); }

    pub fn sibling_in_direction(&self, sheet:&Value, id:&str, key:Key) -> Option<(String,bool)> {
        let resolve=|ctx:&eframe::egui::Context| {
            let owned;
            let map = if let Some(cached) = self.cached_map_for(sheet) {
                cached
            } else {
                owned = Map::build(&ctx.debug_painter(),sheet,self.layout,self.palette);
                &owned
            };
            let i=map.index_of(id)?;
            let siblings=&map.nodes[map.nodes[i].parent?].kids;
            let index=siblings.iter().position(|&j|j==i)?;
            let j=target(&map,i,key).filter(|k|siblings.contains(k)).or_else(||{
                let origin=map.nodes[i].rect;
                siblings.iter().copied().filter(|&j| j!=i).filter_map(|j| {
                    let r=map.nodes[j].rect;let d=r.center()-origin.center();
                    let (along,across,span,half_len)=match key {
                        Key::ArrowUp|Key::ArrowDown=>(if key==Key::ArrowUp{-d.y}else{d.y},d.x.abs(),r.width()+origin.width(),(r.height()+origin.height())*0.5),
                        _=>(if key==Key::ArrowLeft{-d.x}else{d.x},d.y.abs(),r.height()+origin.height(),(r.width()+origin.width())*0.5),
                    };
                    (along>0. && across*2.<=span).then_some((j,along-half_len,across))
                }).min_by(|a,b|a.1.total_cmp(&b.1).then_with(||a.2.total_cmp(&b.2))).map(|x|x.0)
            })?;
            Some((map.nodes[j].id().to_owned(),siblings.iter().position(|&k|k==j)?>index))
        };
        if let Some(ctx)=&self.measure_ctx {resolve(ctx)} else {
            let mut result=None;let _=eframe::egui::Context::default().run(Default::default(),|ctx|result=resolve(ctx));result
        }
    }
    /// Reorder the topic one slot in the direction the arrow points, following the order the
    /// map is painted: a mind map's left lane runs bottom-up, so "up" walks the sheet's JSON
    /// order backwards there. A radial neighbour is deliberately not used here — crossing
    /// lanes would drop the topic at a distant slot instead of the next one.
    pub fn reorder_step(&self, sheet: &Value, id: &str, key: Key) -> Option<Action> {
        let delta = match key {
            Key::ArrowUp => -1,
            Key::ArrowDown => 1,
            _ => return None,
        };
        let vertical = true;
        let resolve = |ctx: &eframe::egui::Context| {
            let owned;
            let map = if let Some(cached) = self.cached_map_for(sheet) {
                cached
            } else {
                owned = Map::build(&ctx.debug_painter(), sheet, self.layout, self.palette);
                &owned
            };
            map.reorder_target(id, delta, vertical)
                .map(|(anchor, after)| Action::Beside(id.to_owned(), anchor, after))
        };
        if let Some(ctx) = &self.measure_ctx { resolve(ctx) } else {
            let mut result = None;
            let _ = eframe::egui::Context::default().run(Default::default(), |ctx| result = resolve(ctx));
            result
        }
    }
    pub fn arrow_target(&mut self, sheet: &Value, id: &str, key: Key) -> Option<String> {
        let resolve = |ctx: &eframe::egui::Context| {
            let owned;
            let map = if let Some(cached) = self.cached_map_for(sheet) {
                cached
            } else {
                owned = Map::build(&ctx.debug_painter(), sheet, self.layout, self.palette);
                &owned
            };
            let from = map.index_of(id)?;
            Some(map.nodes[target(map, from, key)?].id().to_owned())
        };
        // Input is dispatched before show; the very first frame has no canvas context yet.
        let id = if let Some(ctx) = &self.measure_ctx { resolve(ctx) } else {
            let mut next = None;
            let _ = eframe::egui::Context::default().run(Default::default(), |ctx| next = resolve(ctx));
            next
        }?;
        self.keyboard_reveal = Some(id.clone());
        Some(id)
    }

    pub(super) fn reveal_keyboard_selection(&mut self, map: &Map, selected: &str, area: Rect, clip: Rect) {
        if self.keyboard_reveal.take().as_deref() != Some(selected) { return; }
        if let Some(node) = map.nodes.iter().find(|n| n.id() == selected) {
            let view = View { origin: area.center() + self.pan, z: self.zoom };
            // The painted selection stroke extends 2 + 1.4 screen points beyond the node.
            let visible = area.intersect(clip);
            if !visible.is_positive() { return; }
            let viewport = Rect::from_min_max(view.world(visible.min), view.world(visible.max));
            let delta = reveal_delta(node.rect.expand(3.4 / self.zoom), viewport);
            // The scroll layer extends one viewport beyond the map on each edge.
            if delta != Vec2::ZERO && map.bounds().expand2(viewport.size()).contains_rect(viewport.translate(-delta)) {
                self.pan += delta * self.zoom;
            }
        }
    }
}

// Resolve directional keyboard navigation across radial and one-sided layouts.
fn target(map: &Map, from: usize, key: Key) -> Option<usize> {
    let (horizontal, sign) = match key {
        Key::ArrowLeft => (true, -1.), Key::ArrowRight => (true, 1.),
        Key::ArrowUp => (false, -1.), Key::ArrowDown => (false, 1.), _ => return None,
    };
    let node = &map.nodes[from];
    let center = node.rect.center();
    if horizontal {
        let mut outward = node.kids.iter().copied().filter(|&j| (map.nodes[j].rect.center().x - center.x) * sign > 0.);
        // A two-sided root routes left to the last child, right to the first.
        let child = if from == 0 && map.layout == 0 && sign < 0. { outward.next_back() } else { outward.next() };
        if child.is_some() { return child; }
    }
    if let Some(p) = node.parent.filter(|&p| map.nodes[p].kids.contains(&from)) {
        let parent = &map.nodes[p];
        let dx = center.x - parent.rect.center().x;
        if horizontal && dx * sign < 0. { return Some(p); }
        if !horizontal {
            // Clockwise root halves grow in opposite directions; follow the rendered row order.
            let sibling = parent.kids.iter().copied().filter(|&j| {
                let c = map.nodes[j].rect.center();
                (c.x - parent.rect.center().x) * dx > 0. && (c.y - center.y) * sign > 0.
            }).min_by(|&a, &b| ((map.nodes[a].rect.center().y - center.y).abs())
                .total_cmp(&(map.nodes[b].rect.center().y - center.y).abs()));
            if sibling.is_some() { return sibling; }
        }
    }
    // Spatial fallback: require overlapping perpendicular projections, ranked by edge gap,
    // perpendicular center distance, then original figure order.
    map.nodes.iter().enumerate().filter_map(|(i, n)| {
        let delta = n.rect.center() - center;
        let half = (n.rect.size() + node.rect.size()) * 0.5;
        let (along, across, length, width) = if horizontal {
            (delta.x * sign, delta.y.abs(), half.x, half.y)
        } else { (delta.y * sign, delta.x.abs(), half.y, half.x) };
        (along > 0. && across <= width).then_some((i, along - length, across))
    }).min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2))).map(|x| x.0)
}

fn reveal_delta(rect: Rect, clip: Rect) -> Vec2 {
    // Compute map-space pan delta to keep the target inside a 5% (min 20pt) inset viewport.
    let inner = clip.shrink2((clip.size() * 0.05).max(Vec2::splat(20.)));
    if rect.width() >= inner.width() || rect.height() >= inner.height() {
        return clip.center() - rect.center();
    }
    let outer_check = Rect::from_min_size(inner.min.floor(), inner.size().ceil());
    let target_check = Rect::from_min_size(rect.min.ceil(), rect.size().floor());
    if outer_check.contains_rect(target_check) { return Vec2::ZERO; }
    (inner.min - rect.min).max(Vec2::ZERO) + (inner.max - rect.max).min(Vec2::ZERO)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::editor::Editor;
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
    use serde_json::json;

    fn editor() -> Editor {
        let mut e = Editor::new(None, None);
        e.doc.sheets[0] = json!({"id":"sheet", "rootTopic":{"id":"r", "children":{"attached":[
            {"id":"a","direction":"right"}, {"id":"b","direction":"right"},
            {"id":"c","direction":"left"}, {"id":"d","direction":"left","children":{"attached":[{"id":"leaf"}]}}
        ]}}});
        e.selected = "r".into();
        e
    }

    fn frame(e: &mut Editor, ctx: &egui::Context, events: Vec<egui::Event>) -> Rect {
        let mut area = Rect::NOTHING;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(460., 220.))), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            e.keys(ctx);
            egui::CentralPanel::default().show(ctx, |ui| {
                area = ui.available_rect_before_wrap().intersect(ui.clip_rect());
                let scoped = e.scoped_sheet();
                e.canvas.show(ui, scoped.as_ref().unwrap_or(&e.doc.sheets[0]), &e.selected, &mut e.edit, &e.doc);
            });
        });
        area
    }

    #[test]
    fn radial_arrows_follow_each_rendered_side() {
        let mut e = editor();
        frame(&mut e, &egui::Context::default(), vec![]);
        for (key, expected) in [(ArrowLeft,"d"), (ArrowLeft,"leaf"), (ArrowRight,"d"), (ArrowDown,"c"),
                                 (ArrowUp,"d"), (ArrowRight,"r"), (ArrowRight,"a"), (ArrowDown,"b")] {
            e.nav(key);
            assert_eq!(e.selected, expected, "{key:?}");
        }
        assert!(!e.dirty);
    }

    #[test]
    fn folded_and_out_of_scope_nodes_are_not_candidates() {
        let mut e = editor();
        e.selected = "d".into();
        e.doc.sheets[0]["rootTopic"]["children"]["attached"][3]["branch"] = json!("folded");
        let ctx = egui::Context::default();
        frame(&mut e, &ctx, vec![]);
        e.nav(ArrowLeft);
        assert_eq!(e.selected, "d");
        assert!(!e.dirty);
        frame(&mut e, &ctx, vec![egui::Event::Key {key: egui::Key::Semicolon, physical_key: None,
            pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND}]);
        assert!(e.scoped_sheet().is_some());
        for key in [ArrowRight, ArrowUp, ArrowLeft, ArrowDown] {
            e.nav(key);
            assert_eq!(e.selected, "d");
        }
    }

    #[test]
    fn one_sided_logic_uses_first_child_even_when_growing_left() {
        let mut e = editor();
        e.canvas.layout = 2;
        e.nav(ArrowRight);
        assert_eq!(e.selected, "r");
        e.nav(ArrowLeft);
        assert_eq!(e.selected, "a");
        e.nav(ArrowRight);
        assert_eq!(e.selected, "r");
    }

    #[test]
    fn spatial_fallback_uses_edge_gap_then_perpendicular_distance() {
        let mut e = editor();
        // This fixture needs its hand-picked coordinates; letting the layout push overlapping
        // floating topics apart would move them before the arrows ever run.
        e.doc.sheets[0]["topicOverlapping"] = json!("overlap");
        e.doc.sheets[0]["rootTopic"] = json!({"id":"r","title":"box","children":{"detached":[
            {"id":"diagonal","title":"box","position":{"x":30,"y":150}},
            {"id":"far","title":"box","position":{"x":200,"y":0}},
            {"id":"offset","title":"box","position":{"x":100,"y":5}},
            {"id":"aligned","title":"box","position":{"x":100,"y":0}}
        ]}});
        e.nav(ArrowRight);
        assert_eq!(e.selected, "aligned");
    }

    #[test]
    fn reveal_at_zoom_pans_to_edge_once_and_leaves_visible_selection_still() {
        let mut e = editor();
        let ctx = egui::Context::default();
        let area = frame(&mut e, &ctx, vec![]);
        e.canvas.zoom = 2.;
        let map = Map::build(&ctx.debug_painter(), e.sheet(), e.canvas.layout, e.canvas.palette);
        let a = map.nodes.iter().find(|n| n.id() == "a").unwrap().rect;
        let b = map.nodes.iter().find(|n| n.id() == "b").unwrap().rect;
        let render = |rect, pan| (View {origin: area.center() + pan, z: 2.}).rect(rect).expand(3.4);
        e.canvas.pan = -a.center().to_vec2() * 2.;
        let pan = e.canvas.pan;
        e.nav(ArrowRight);
        frame(&mut e, &ctx, vec![]);
        assert_eq!(e.canvas.pan, pan, "visible selection moved");

        e.canvas.pan += vec2(area.right() - render(b, pan).right() + 23., 0.);
        let before = e.canvas.pan;
        e.nav(ArrowDown);
        frame(&mut e, &ctx, vec![]);
        assert_eq!(e.selected, "b");
        let gap = area.right() - render(b, e.canvas.pan).right();
        assert!((gap - 40.).abs() < 0.001, "expected 40 screen points at 200%, got {gap}");
        e.canvas.pan = before;
        frame(&mut e, &ctx, vec![]);
        assert_eq!(e.canvas.pan, before, "reveal replayed after manual pan");
    }

    #[test]
    fn oversized_selection_centers_both_axes() {
        let clip = Rect::from_min_max(pos2(10.,20.),pos2(110.,120.));
        let rect = Rect::from_min_max(pos2(-40.,200.),pos2(200.,400.));
        assert_eq!(super::reveal_delta(rect,clip), vec2(-20.,-230.));
    }

    #[test]
    fn reveal_uses_each_viewport_axis_for_its_margin() {
        let clip = Rect::from_min_size(Pos2::ZERO, vec2(1000., 300.));
        let rect = Rect::from_min_size(pos2(920., 250.), vec2(60., 40.));
        assert_eq!(super::reveal_delta(rect, clip), vec2(-30., -10.));
    }
}
