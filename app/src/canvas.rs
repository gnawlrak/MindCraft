use crate::document::Document;
use crate::layouts::LayoutKind;
use eframe::egui::{self, pos2, vec2, Color32 as Color, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use serde_json::Value;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

#[path = "navigation.rs"]
mod navigation;

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    CanvasBackground,
    ApplyAsset(String,crate::editor::marker_sidebar::SidebarAsset),
    Select(String), Edit(String), Commit(String, String), Cancel, Save(bool),
    ToggleSelect(String), RangeSelect(String), MarqueeSelect(Vec<String>, bool),
    Move(String, f32, f32), Reparent(String, String), Float(f32, f32), Toggle(String),
    DeleteMany(Vec<String>),
    Beside(String, String, bool), Detach(String, f32, f32),
    CopyDrop(String, Box<Action>),
    AutoPlace(String),
    ResizeSummary(String, usize, usize),
    Child(String), Sibling(String), Delete(String),
    AddCallout(String), InsertImage(String), EditField(String, &'static str),
    OpenLink(String), CopyStyle(String), PasteStyle(String), ResetStyle(String),
    ToggleScope(String), SortChildren(String),
    EditRelation(String), DeleteRelation(String), MoveRelationControl(String, [f32; 2], [f32; 2]),
    StyleRelation(String, String, String), FlipRelation(String), ResetRelationControl(String),
}

pub struct Canvas {
    pub(crate) inspector_sample: Option<(String, TopicSample)>,
    pub(crate) inspector_widths: HashMap<String, f32>,
    pub zoom: f32,
    pub pan: Vec2,
    pub layout: usize,
    pub palette: usize,
    pub center_on: Option<String>,
    keyboard_reveal: Option<String>,
    sheet: Option<String>,
    pending_fit: bool,
    drag: Option<(String, Vec2)>, // topic and grab offset in map coordinates
    summary_grab: Option<(String, bool, Pos2)>, // label, start edge, press point
    marquee: Option<(Pos2, Pos2)>,
    selected_rel: Option<String>,
    rel_grab: Option<(String, usize)>,
    panning: bool,
    drag_cancelled: bool,
    menu: (Option<String>, Pos2),
    editing: Option<egui::Id>,
    pub(crate) title_composing: bool,
    pub(crate) save_after_edit: Option<bool>,
    pub(crate) typed_replacement: bool,
    measure_ctx: Option<egui::Context>,
    images: ImageCache,
    pub(crate) highlight_ids: Option<std::collections::HashSet<String>>,
    pub wheel_zoom: bool,
    pub show_quick_add: bool,
    layout_cache: Option<LayoutCache>,
    #[cfg(test)]
    pub(crate) layout_builds: usize,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { inspector_sample:None, inspector_widths:HashMap::new(), zoom: 1., pan: Vec2::ZERO, layout: 0, palette: 0, center_on:None, keyboard_reveal: None, sheet: None,
            pending_fit: true, drag: None, summary_grab:None, marquee: None, selected_rel: None, rel_grab: None, panning: false, drag_cancelled:false, menu: (None, Pos2::ZERO), editing: None,
            title_composing: false, save_after_edit: None, typed_replacement: false, measure_ctx: None, images: Default::default(), highlight_ids: None,
            wheel_zoom: false, show_quick_add: true, layout_cache: None, #[cfg(test)] layout_builds: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LayoutCacheKey {
    sheet_hash: u64,
    layout: usize,
    palette: usize,
    dark_paper: bool,
    font_gen: u64,
    ppp_bits: u32,
}

struct LayoutCache {
    key: LayoutCacheKey,
    map: Map,
}

fn fnv1a_step(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn hash_value_into(v: &Value, mut h: u64) -> u64 {
    match v {
        Value::Null => fnv1a_step(h, &[0]),
        Value::Bool(b) => fnv1a_step(h, &[1, u8::from(*b)]),
        Value::Number(n) => {
            h = fnv1a_step(h, &[2]);
            if let Some(i) = n.as_i64() {
                fnv1a_step(h, &i.to_le_bytes())
            } else if let Some(u) = n.as_u64() {
                fnv1a_step(h, &u.to_le_bytes())
            } else if let Some(f) = n.as_f64() {
                fnv1a_step(h, &f.to_bits().to_le_bytes())
            } else {
                h
            }
        }
        Value::String(s) => {
            h = fnv1a_step(h, &[3]);
            h = fnv1a_step(h, &(s.len() as u64).to_le_bytes());
            fnv1a_step(h, s.as_bytes())
        }
        Value::Array(arr) => {
            h = fnv1a_step(h, &[4]);
            h = fnv1a_step(h, &(arr.len() as u64).to_le_bytes());
            for item in arr {
                h = hash_value_into(item, h);
            }
            h
        }
        Value::Object(obj) => {
            h = fnv1a_step(h, &[5]);
            h = fnv1a_step(h, &(obj.len() as u64).to_le_bytes());
            for (k, val) in obj {
                h = fnv1a_step(h, &(k.len() as u64).to_le_bytes());
                h = fnv1a_step(h, k.as_bytes());
                h = hash_value_into(val, h);
            }
            h
        }
    }
}

fn hash_value(v: &Value) -> u64 {
    hash_value_into(v, 0xcbf29ce484222325)
}

const INK: Color = Color::from_rgb(42, 44, 51);
#[derive(Clone, Copy)]
pub(crate) struct TopicSample { pub width:f32, pub font:f32, pub bold:bool, pub fill:Color, pub ink:Color, pub border:Stroke, pub line:Stroke }

// Up to 32 * 384 * 256 RGBA texels (12 MiB), plus one decode in flight.
#[derive(Default)]
struct ImageCache {
    workbook: u64,
    frame: u64,
    entries: HashMap<String, (Option<egui::TextureHandle>, u64)>,
    pending: Option<(u64, String, std::sync::mpsc::Receiver<Option<image::RgbaImage>>)>,
}

impl ImageCache {
    fn begin(&mut self, ctx: &egui::Context, doc: &Document) -> bool {
        let replaced = self.workbook != doc.resource_id;
        if replaced { self.workbook = doc.resource_id; self.entries.clear(); }
        self.frame += 1;
        if let Some((_, _, rx)) = &self.pending {
            let result = match rx.try_recv() {
                Ok(image) => image,
                Err(std::sync::mpsc::TryRecvError::Empty) => return replaced,
                Err(_) => None,
            };
            let (id, key, _) = self.pending.take().unwrap();
            if id == self.workbook {
                let tex = result.map(|im| {
                    let px = egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], im.as_raw());
                    ctx.load_texture("topic image", px, egui::TextureOptions::LINEAR)
                });
                self.entries.insert(key, (tex, self.frame));
            }
        }
        replaced
    }

    fn visible(&mut self, ctx: &egui::Context, doc: &Document, member: &str) -> Option<&egui::TextureHandle> {
        if !self.entries.contains_key(member) && self.pending.is_none() {
            if self.entries.len() >= 32 {
                let key = self.entries.iter().filter(|(_, (_, used))| used.saturating_add(1) < self.frame)
                    .min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone())?;
                self.entries.remove(&key);
            }
            let job = doc.image_job(member)?;
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some((doc.resource_id, member.to_owned(), rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || { let _ = tx.send(job()); ctx.request_repaint(); });
        }
        let (tex, used) = self.entries.get_mut(member)?;
        *used = self.frame; tex.as_ref()
    }
}

fn task_label(v: &Value) -> Option<&'static str> {
    let state = |key: &str| match key {
        "task-start" | "todo" => Some("待办"), "task-done" | "done" => Some("已完成"), "task-pause" => Some("已暂停"),
        "task-oct" => Some("12.5%"), "task-quarter" => Some("25%"), "task-3oct" => Some("37.5%"),
        "task-half" => Some("50%"), "task-5oct" => Some("62.5%"), "task-3quar" => Some("75%"), "task-7oct" => Some("87.5%"), _ => None,
    };
    v["markers"].as_array().into_iter().flatten().find_map(|m|state(field(m,"markerId")))
        .or_else(|| v["extensions"].as_array()?.iter().filter(|e|e["provider"]=="org.xmind.ui.task")
            .find_map(|e|state(field(&e["content"],"status"))))
}

struct TopicImage { member: String, align: String, size: Vec2 }
impl TopicImage {
    fn from_topic(v: &Value) -> Option<Self> {
        let img = &v["image"];
        let member = Document::image_member(field(img,"src"))?.to_owned();
        let size = match (img["width"].as_f64(), img["height"].as_f64()) {
            (Some(w), Some(h)) if w.is_finite() && h.is_finite() && w>0. && h>0. => {
                let scale = (192./w).min(128./h).min(1.);
                vec2((w*scale).max(1.) as f32, (h*scale).max(1.) as f32)
            }, _ => vec2(112.,76.),
        };
        Some(Self {member, align:field(img,"align").to_owned(), size})
    }
    fn horizontal(&self) -> bool {matches!(self.align.as_str(),"left"|"right")}
    fn combined(&self, text:Vec2) -> Vec2 {
        if self.horizontal(){vec2(self.size.x+8.+text.x,self.size.y.max(text.y))}
        else {vec2(self.size.x.max(text.x),self.size.y+8.+text.y)}
    }
    fn split(&self, mut content:Rect, z:f32) -> (Rect,Rect) {
        let size=self.size*z;
        let c=match self.align.as_str() {
            "left"=>{let x=content.left()+size.x*0.5;content.min.x+=size.x+8.*z;pos2(x,content.center().y)},
            "right"=>{let x=content.right()-size.x*0.5;content.max.x-=size.x+8.*z;pos2(x,content.center().y)},
            "bottom"=>{let y=content.bottom()-size.y*0.5;content.max.y-=size.y+8.*z;pos2(content.center().x,y)},
            _=>{let y=content.top()+size.y*0.5;content.min.y+=size.y+8.*z;pos2(content.center().x,y)},
        };
        (Rect::from_center_size(c,size),content)
    }
}
const FOCUS: Color = Color::from_rgb(217, 70, 78);
pub(crate) const PALETTES: [[u32; 4]; 4] = [
    [0x2169bf, 0x16816e, 0xc55237, 0x8056bc],
    [0x467988, 0x7c7961, 0x526e83, 0x956779],
    [0xba395c, 0xc77728, 0x396ea1, 0x388568],
    [0x45515e, 0x5f6e7a, 0x566375, 0x717d86],
];

fn rgb(v: u32) -> Color { Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
fn tint(c: Color, weight: f32) -> Color {
    let channel = |n| (255. - (255. - n as f32) * weight) as u8;
    Color::from_rgb(channel(c.r()), channel(c.g()), channel(c.b()))
}
fn foreground(c: Color) -> Color {
    let linear = |n: u8| { let x = n as f32 / 255.; if x <= 0.04045 {x / 12.92} else { ((x + 0.055) / 1.055).powf(2.4) } };
    if 0.2126*linear(c.r()) + 0.7152*linear(c.g()) + 0.0722*linear(c.b()) < 0.183 { Color::WHITE } else {Color::from_gray(20)}
}
fn field<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
fn children<'a>(v: &'a Value, kind: &str) -> &'a [Value] {
    v["children"][kind].as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn point(v: &Value) -> Option<Pos2> {
    let p = pos2(v["x"].as_f64()? as f32, v["y"].as_f64()? as f32);
    p.is_finite().then_some(p)
}

/// Serialized sheet themes contain the already merged color and skeleton styles.
struct Style<'a>(Vec<&'a Value>);
impl<'a> Style<'a> {
    fn new(theme: &'a Value, role: &str, v: &'a Value) -> Self {
        let mut layers = vec![&theme["global"]["properties"], &theme[role]["properties"]];
        layers.extend(field(v, "class").split_whitespace().map(|class| &theme[class]["properties"]));
        layers.push(&v["style"]["properties"]);
        Self(layers)
    }

    fn get(&self, key: &str) -> Option<&'a Value> {
        let set=|v: &&Value| !v.is_null() && !matches!(v.as_str(), Some("inherited" | "inherit" | "auto"));
        let global_flag=match key {"line-width"=>Some("global_line-width"),"fo:font-family"=>Some("global_fo:font-family"),_=>None};
        if let Some(flag)=global_flag {
            if !self.0.iter().any(|p|p.get(flag).is_some_and(|v|v==true || v=="true")) {
                if let Some(v)=self.0.last().and_then(|p|p.get(key)).filter(set).or_else(||self.0[0].get(key).filter(set)) {return Some(v);}
            }
        }
        self.0.iter().rev().filter_map(|props| props.get(key)).find(set)
    }

    fn text(&self, key: &str) -> &'a str { self.get(key).and_then(Value::as_str).unwrap_or("") }

    fn color(&self, key: &str) -> Option<Color> {
        match self.text(key) {
            "none" | "transparent" => Some(Color::TRANSPARENT),
            s => Color::from_hex(s).ok(),
        }
    }

    fn length(&self, key: &str) -> Option<f32> {
        let v = self.get(key)?;
        let length = if let Some(n) = v.as_f64() { n as f32 } else {
            let s = v.as_str()?.trim();
            if s == "none" { return Some(0.); }
            let (number, unit) = if let Some(n) = s.strip_suffix("pt") { (n, 96./72.) }
                else { (s.strip_suffix("px").unwrap_or(s), 1.) };
            number.trim().parse::<f32>().ok()? * unit
        };
        length.is_finite().then_some(length.max(0.))
    }

    fn stroke(&self, color: &str, width: &str, default: Stroke) -> Stroke {
        Stroke::new(self.length(width).unwrap_or(default.width).min(64.), self.color(color).unwrap_or(default.color))
    }
}

fn child_range(text: &str, count: usize) -> Option<RangeInclusive<usize>> {
    let (a,b) = text.trim().strip_prefix('(')?.strip_suffix(')')?.split_once(',')?;
    let a = a.trim().parse::<usize>().ok()?;
    let b = b.trim().parse::<usize>().ok()?;
    (a <= b && b < count).then_some(a..=b)
}

struct Summary { index: usize, range: RangeInclusive<usize>, stroke: Stroke }

struct Node {
    id: String, raw_title: String, folded: bool, can_fold: bool, has_position: bool, hand_drawn: bool,
    markers: Vec<String>, detached_owner: Option<usize>,
    parent: Option<usize>, kids: Vec<usize>, end: usize,
    side: f32, depth: usize, accent: Color, fill: Color, rect: Rect, span: f32,
    font: f32, wrap: f32, pad: Vec2, labels: String, note: bool, cjk_font: String,
    image: Option<TopicImage>,
    fg: Color, bold: bool, italic: bool, underline: bool, strike: bool, font_family: String,
    align: egui::Align, transform: String, endpoint: String, shape: String, line_class: String, line_pattern: String,
    border_pattern: String, compact: bool, classic: bool, line: Stroke, border: Stroke,
    summary: bool, summaries: Vec<Summary>,
    callout: bool, callouts: Vec<usize>,
    href: String, equation: Option<String>, has_attachment: bool,
    structure: LayoutKind, subtree_w: f32,
}
impl Node {
    fn id(&self) -> &str { &self.id }
    fn title(&self) -> &str { if self.raw_title.is_empty() { "未命名主题" } else { &self.raw_title } }
    fn folded(&self) -> bool { self.folded }
    fn can_fold(&self) -> bool { self.can_fold }
    fn badge(&self) -> Pos2 { self.rect.center() + vec2(self.side * (self.rect.width()*0.5 + 10.), 0.) }
    fn gap(&self) -> f32 {
        (match (self.classic,self.depth) {(true,0)=>56.,(true,_)=>6.,(false,0)=>35.,_=>13.}) * if self.compact {0.55} else {1.}
    }
    fn anchor_y(&self) -> f32 { if self.shape=="underline" {self.rect.bottom()} else {self.rect.center().y} }

    fn galley(&self, p: &Painter, z: f32) -> Arc<egui::Galley> {
        let primary_family = crate::fonts::ensure_family(p.ctx(), &self.font_family)
            .unwrap_or(egui::FontFamily::Proportional);
        let cjk_override = if !self.cjk_font.is_empty() {
            crate::fonts::ensure_family(p.ctx(), &self.cjk_font)
        } else {
            None
        };
        let format = egui::TextFormat {
            font_id: FontId::new(self.font*z, primary_family), color: self.fg, italics: self.italic,
            underline: if self.underline {Stroke::new(z,self.fg)} else {Stroke::NONE},
            strikethrough: if self.strike {Stroke::new(z,self.fg)} else {Stroke::NONE},
            ..Default::default()
        };
        let mut job = egui::text::LayoutJob::default();
        job.halign = self.align;
        job.wrap.max_width = self.wrap*z;
        let title:std::borrow::Cow<'_,str>=match self.transform.as_str() {"uppercase"=>self.title().to_uppercase().into(),"lowercase"=>self.title().to_lowercase().into(),_=>self.title().into()};
        let dark_bg = self.fill.a() > 128 && (0.299 * self.fill.r() as f32 + 0.587 * self.fill.g() as f32 + 0.114 * self.fill.b() as f32) < 96.0;
        crate::rich_text::append_to_layout_job(&mut job, &title, &format, cjk_override.as_ref(), dark_bg);
        p.layout_job(job)
    }
}

struct Map {
    nodes: Vec<Node>, layout: usize, colors: Vec<Color>, cjk_font: String,
    compact: bool, classic: bool, dark_paper: bool, tapered: bool, hand_drawn: bool,
    boundaries: Vec<Boundary>, cached_bounds: Rect, id_index: HashMap<String, usize>,
}
impl Map {
    fn build(p: &Painter, sheet: &Value, layout: usize, palette: usize) -> Self {
        Self::build_with_theme(p, sheet, layout, palette, false)
    }
    fn build_with_theme(p: &Painter, sheet: &Value, layout: usize, palette: usize, dark_paper: bool) -> Self {
        let theme = &sheet["theme"];
        let map_style = Style::new(theme,"map",sheet);
        let mut colors: Vec<_> = map_style.text("multi-line-colors").split_whitespace().filter_map(|s|Color::from_hex(s).ok()).collect();
        if colors.is_empty() {colors.extend(map_style.text("color-list").split_whitespace().filter_map(|s|Color::from_hex(s).ok()));}
        let has_colors=!colors.is_empty();
        if colors.is_empty() {colors.extend(PALETTES[palette % PALETTES.len()].map(rgb));}
        let classic = palette==0 && sheet["branchbookPalette"].is_null() && !has_colors
            && !["centralTopic","mainTopic","subTopic","floatingTopic"].iter().any(|role| theme[*role]["properties"].is_object());
        let cjk_font = map_style.text("cjk-font-family").to_owned();
        let tapered = sheet["style"]["properties"]["line-tapered"] == "tapered";
        let hand_drawn = sheet["mindcraftHandDrawn"] == true;
        let mut m = Self {
            nodes: vec![], layout, colors, cjk_font, compact: sheet["compactLayoutModeLevel"]=="Second", classic, dark_paper,
            tapered, hand_drawn, boundaries: vec![], cached_bounds: Rect::NOTHING, id_index: HashMap::new(),
        };
        let root = &sheet["rootTopic"];
        if !root.is_object() {return m;}
        let mut raw_nodes: Vec<&Value> = Vec::new();
        let mut floats: Vec<(Option<usize>, &Value)> = Vec::new();
        m.collect(p, sheet, theme, root, None, None, 0, 1., INK, "centralTopic", &mut raw_nodes, &mut floats);
        let uniform=Style::new(theme,"centralTopic",root).text("alignment-by-level")=="actived";
        if uniform {m.equal_widths(0);}
        m.place(0, Pos2::ZERO, &raw_nodes);
        let mut bottom = m.nodes.iter().fold(Rect::NOTHING, |b,n| b.union(n.rect.expand(if n.folded(){18.}else{4.}))).bottom();
        let mut i = 0;
        while i < floats.len() {
            let (owner, v) = floats[i];
            let n = m.collect(p, sheet, theme, v, None, owner, 1, if layout == 2 {-1.} else {1.}, m.colors[i%m.colors.len()], "floatingTopic", &mut raw_nodes, &mut floats);
            if uniform {m.equal_widths(n);}
            bottom += 54. + m.nodes[n].span * 0.5;
            m.place(n, pos2(0., bottom), &raw_nodes);
            bottom += m.nodes[n].span * 0.5;
            i += 1;
        }
        // Xmind only leaves floating topics on top of each other when the sheet allows it; the
        // rest of the time they are pushed apart while laying out, not only while dragging.
        if sheet["topicOverlapping"] != "overlap" {
            m.settle_overlapping_topics();
        }
        for (idx, node) in m.nodes.iter().enumerate() {
            if !node.id.is_empty() {
                m.id_index.insert(node.id.clone(), idx);
            }
        }
        m.boundaries = m.compute_boundaries(p, theme, &raw_nodes);
        m.cached_bounds = m.nodes.iter().fold(Rect::NOTHING, |b,n| b.union(n.rect.expand(if n.folded(){18.}else{4.})));
        m
    }
    // Topics that carry a stored position (floating topics, free-positioned main branches) land
    // wherever the file says. Unless the sheet allows overlapping they are nudged apart, moving
    // each whole subtree so children travel with their parent.
    fn settle_overlapping_topics(&mut self) {
        let mut occupied: Vec<Rect> = self.nodes.iter().filter(|n| !n.has_position).map(|n| n.rect).collect();
        let mut done: Vec<(usize, usize)> = Vec::new();
        for i in 0..self.nodes.len() {
            if !self.nodes[i].has_position || done.iter().any(|&(s, e)| (s..e).contains(&i)) {
                continue;
            }
            let end = self.nodes[i].end.max(i + 1).min(self.nodes.len());
            // Children travel with the topic, so it is the whole subtree that has to stay clear:
            // checking only the topic let a wide child slide underneath a neighbour whose parent
            // had already been pushed free.
            let footprint = self.nodes[i..end].iter().fold(self.nodes[i].rect, |b, n| b.union(n.rect));
            let settled = settle_rect(footprint, &occupied, TOPIC_GAP);
            let delta = settled.min - footprint.min;
            if delta != Vec2::ZERO {
                for node in &mut self.nodes[i..end] {
                    node.rect = node.rect.translate(delta);
                }
            }
            occupied.extend(self.nodes[i..end].iter().map(|n| n.rect));
            done.push((i, end));
        }
    }
    fn index_of(&self, id: &str) -> Option<usize> {
        self.id_index.get(id).copied()
    }
    fn contains_descendant(&self, ancestor: usize, candidate: usize) -> bool {
        if (ancestor..self.nodes[ancestor].end).contains(&candidate) {
            return true;
        }
        let mut cur = candidate;
        while let Some(p) = self.nodes[cur].parent.or(self.nodes[cur].detached_owner) {
            if p == ancestor {
                return true;
            }
            cur = p;
        }
        false
    }
    fn equal_widths(&mut self,start:usize) {
        let nodes=&mut self.nodes[start..];let mut widths=Vec::<f32>::new();
        for n in nodes.iter() {if widths.len()<=n.depth {widths.resize(n.depth+1,0.);}widths[n.depth]=widths[n.depth].max(n.rect.width());}
        for n in nodes {n.rect.set_width(widths[n.depth]);}
    }
    fn collect<'a>(&mut self, p: &Painter, sheet: &'a Value, theme: &'a Value, v: &'a Value, parent: Option<usize>, detached_owner: Option<usize>, depth: usize, side: f32, inherited: Color, role: &str, raw_nodes: &mut Vec<&'a Value>, floats: &mut Vec<(Option<usize>, &'a Value)>) -> usize {
        let mut style = Style::new(theme, role, v);
        if role == "subTopic" {
            let level = format!("level{}", depth+1);
            if let Some(s) = theme.get(level).and_then(|s|s.get("properties")) {style.0.insert(2,s);}
        }
        let own = if role=="floatingTopic" && sheet["floatingTopicAutoColor"]=="follow-color-theme" {Some(inherited)} else {style.color("svg:fill")};
        let accent = if depth == 1 {own.unwrap_or(inherited)} else {inherited};
        let classic=self.classic;
        let default_shape=if classic && role=="subTopic" {"underline"} else {"roundedRect"};
        let shape=style.text("shape-class").rsplit('.').next().filter(|s|!s.is_empty()).unwrap_or(default_shape);
        let fill = own.unwrap_or_else(|| if role == "callout" { rgb(0xfff3cd) } else if classic {match role {
            "centralTopic"=>rgb(0x3949ab),"summaryTopic"|"floatingTopic"=>rgb(0x00897b), _ if shape=="underline"=>Color::TRANSPARENT,_ if self.dark_paper=>rgb(0x2f3440), _=>rgb(0xeeeeee),
        }} else if depth == 0 {
            if self.dark_paper { rgb(0x3a4152) } else { INK }
        } else if depth == 1 {
            accent
        } else if self.dark_paper {
            Color::from_rgb(
                (24.0 + (accent.r() as f32 - 24.0) * 0.28) as u8,
                (26.0 + (accent.g() as f32 - 26.0) * 0.28) as u8,
                (32.0 + (accent.b() as f32 - 32.0) * 0.28) as u8,
            )
        } else {
            tint(accent, 0.085)
        });
        let (font, pad) = if role == "callout" { (12., vec2(10., 6.)) } else if classic { match role {
            "centralTopic"=>(30.,vec2(31.,20.5)),"mainTopic"=>(18.,vec2(20.,13.5)),_=>(14.,vec2(6.,8.5)),
        }} else { match depth {0 => (24., vec2(23., 12.)), 1 => (17., vec2(17., 9.)), _ => (15., vec2(12., 6.))} };
        let font = style.length("fo:font-size").unwrap_or(font).clamp(4., 160.);
        let fg = style.color("fo:color").unwrap_or_else(|| if role == "callout" { rgb(0x3b2f00) } else if classic && own.is_none() && role=="mainTopic" {if self.dark_paper { rgb(0xe8ebf0) } else { rgb(0x333333) }} else if classic && own.is_none() && role=="subTopic" {if self.dark_paper { rgb(0xdde2eb) } else { rgb(0x0a0e16) }} else {foreground(if fill.a()<128 {if self.dark_paper { Color::from_rgb(24, 26, 32) } else { Color::WHITE }} else {fill})});
        let bold = matches!(style.text("fo:font-weight"), "bold"|"bolder") || style.get("fo:font-weight").map_or(classic && depth==0, |v| v.as_u64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0)>=600);
        // The central topic's explicit branch style supplies its main branches' defaults.
        let mut branch_style=Style(style.0.clone());
        if let Some(parent)=parent.filter(|&i|self.nodes[i].depth==0) {
            branch_style.0.insert(branch_style.0.len()-1,&raw_nodes[parent]["style"]["properties"]);
        }
        let classic_line_color = if self.dark_paper { rgb(0x7c8596) } else { rgb(0x141414) };
        let mut line = branch_style.stroke("line-color", "line-width", if classic {Stroke::new(2_f32,classic_line_color)} else {Stroke::new(if depth==1 {3.1_f32} else {1.7_f32}, tint(accent, if depth==1 {0.94} else {0.65}))});
        if sheet["style"]["properties"]["multi-line-colors"]=="none" && style.color("line-color").is_none() { line.color=branch_style.color("line-color").or_else(||sheet["rootTopic"]["style"]["properties"]["line-color"].as_str().and_then(|s|Color::from_hex(s).ok())).unwrap_or(classic_line_color); }
        let border_color = style.color("border-line-color");
        let border = style.stroke("border-line-color", "border-line-width", if role == "callout" { Stroke::new(1.2_f32, rgb(0xd9a441)) } else if classic {line} else {Stroke::new(if border_color.is_some() {1_f32} else {0_f32}, accent)});
        let wrap = v["customWidth"].as_f64().map(|w| (w as f32 - pad.x*2.).max(1.)).unwrap_or(if depth == 0 {290.} else {226.});
        let planned=v["extensions"].as_array().into_iter().flatten().find(|e|e["provider"]=="org.xmind.ui.task").and_then(|e|e["content"]["progress"].as_f64()).map(|p|format!("任务 {:.0}%",p*100.));
        let mut labels = planned.as_deref().or_else(||task_label(v)).into_iter().chain(v["labels"].as_array().into_iter().flatten().filter_map(Value::as_str)).collect::<Vec<_>>().join(" · ");
        if sheet["topicNotesDisplay"]=="block" || (sheet["topicNotesDisplay"].is_null() && v["notesDisplay"]=="block") {
            if let Some(note)=v.pointer("/notes/plain/content").and_then(Value::as_str).filter(|s|!s.is_empty()) {if !labels.is_empty(){labels.push('\n');}labels.push_str(note);}
        }
        let equation = v["extensions"].as_array().into_iter().flatten()
            .find(|e| e["provider"] == "org.xmind.ui.equation")
            .and_then(|e| e["content"]["formula"].as_str())
            .filter(|s| !s.is_empty())
            .map(crate::math::format_latex);
        let href = field(v, "href").to_owned();
        let has_attachment = v["attachments"].as_array().is_some_and(|a| !a.is_empty());
        let explicit_structure = LayoutKind::from_class(field(v, "structureClass"));
        let parent_structure = parent.map(|pi| self.nodes[pi].structure);
        let structure = explicit_structure.unwrap_or_else(|| match parent_structure {
            None => LayoutKind::from_legacy(self.layout),
            Some(LayoutKind::MindMap) => if side < 0. { LayoutKind::LogicLeft } else { LayoutKind::LogicRight },
            Some(LayoutKind::TimelineHorizontal | LayoutKind::FishboneLeft | LayoutKind::FishboneRight) => LayoutKind::LogicRight,
            Some(LayoutKind::MatrixRow) => LayoutKind::LogicRight,
            Some(other) => other,
        });
        let i = self.nodes.len();
        let markers = crate::editor::marker_sidebar::topic_markers(v).map(str::to_owned).collect();
        let can_fold = !children(v, "attached").is_empty() || !children(v, "detached").is_empty();
        let mut n = Node {
            id: field(v, "id").to_owned(), raw_title: field(v, "title").to_owned(),
            folded: v["branch"] == "folded", can_fold, has_position: v.get("position").is_some(), hand_drawn: self.hand_drawn,
            markers, detached_owner,
            parent, kids:vec![], end:i+1, side, depth, accent, fill, rect:Rect::NOTHING, span:0., font, wrap, pad, labels,
            shape: shape.to_owned(), cjk_font:self.cjk_font.clone(),transform:style.text("fo:text-transform").to_owned(),endpoint:branch_style.text("arrow-end-class").to_owned(),compact: self.compact, classic,
            line_class:branch_style.text("line-class").rsplit('.').next().unwrap_or("").to_owned(), line_pattern:branch_style.text("line-pattern").to_owned(), border_pattern:style.text("border-line-pattern").to_owned(),
            font_family:style.text("fo:font-family").to_owned(),
            align:match style.text("fo:text-align"){"left"|"start"=>egui::Align::Min,"right"|"end"=>egui::Align::Max,_=>egui::Align::Center},
            strike: style.text("fo:text-decoration").split_whitespace().any(|d|d=="line-through"),
            note: v["notes"].as_object().is_some_and(|o| !o.is_empty()), image: TopicImage::from_topic(v), fg, bold,
            italic: matches!(style.text("fo:font-style"), "italic"|"oblique"),
            underline: style.text("fo:text-decoration").split_whitespace().any(|d|d=="underline"),
            line, border, summary: role=="summaryTopic", summaries: vec![],
            callout: role=="callout", callouts: vec![], href, equation, has_attachment,
            structure, subtree_w: 0. };
        let size = n.galley(p, 1.).size();
        let meta = metadata_size(p, &n, 1.);
        // Fallback fonts round line metrics differently at 1x and 2x. Keep the same baseline lanes.
        let line_height=if classic {font*match role {"centralTopic"|"mainTopic"=>7./6.,_=>17./14.}} else {0.};
        let text = vec2(size.x.max(meta.x), size.y.max(line_height) + meta.y);
        let mut size = n.image.as_ref().map_or(text, |im|im.combined(text)) + pad*2.;
        if v["customWidth"].is_number() {size.x=size.x.max(wrap+pad.x*2.);}
        if n.shape=="ellipse" {size *= std::f32::consts::SQRT_2;}
        if n.shape=="diamond" {size *= 1.8;}
        n.rect = Rect::from_center_size(Pos2::ZERO, size);
        self.nodes.push(n);
        raw_nodes.push(v);
        let mut kids = vec![];
        if !self.nodes[i].folded() {
            for f in children(v, "detached") { floats.push((Some(i), f)); }
            let attached = children(v, "attached");
            let right_count = v["extensions"].as_array().into_iter().flatten()
                .filter(|e| e["provider"] == "org.xmind.ui.map.unbalanced")
                .flat_map(|e| e["content"].as_array().into_iter().flatten())
                .find(|e| e["name"] == "right-number").and_then(|e|field(e,"content").parse::<usize>().ok())
                .unwrap_or_else(||if field(v,"structureClass")=="org.xmind.ui.map.unbalanced" {attached.len()} else {attached.len().div_ceil(2)});
            for (j, child) in attached.iter().enumerate() {
                let (d, c) = if depth == 0 {
                    let left = match structure {
                        LayoutKind::LogicRight => false,
                        LayoutKind::LogicLeft | LayoutKind::TreeLeft => true,
                        LayoutKind::MindMap => match field(child,"direction") {
                            "left" => true, "right" => false, _ => j >= right_count,
                        },
                        _ => false,
                    };
                    (if left {-1.} else {1.}, self.colors[j%self.colors.len()])
                } else {
                    let d = match structure {
                        LayoutKind::TreeLeft => -1.,
                        LayoutKind::TreeRight | LayoutKind::LogicRight | LayoutKind::BraceRight | LayoutKind::MatrixRow | LayoutKind::TreeTable => 1.,
                        LayoutKind::LogicLeft => -1.,
                        _ => side,
                    };
                    (d, accent)
                };
                kids.push(self.collect(p, sheet, theme, child, Some(i), None, depth+1, d, c, if depth==0 {"mainTopic"} else {"subTopic"}, raw_nodes, floats));
            }
            for data in v["summaries"].as_array().into_iter().flatten() {
                let Some(range) = child_range(field(data,"range"), kids.len()) else { continue; };
                let Some(topic) = children(v,"summary").iter().find(|t| !field(t,"id").is_empty() && t["id"]==data["topicId"]) else {continue;};
                let first = &self.nodes[kids[*range.start()]];
                let index = self.collect(p, sheet, theme, topic, Some(i), None, depth+1, first.side, first.accent, "summaryTopic", raw_nodes, floats);
                // A tall summary on a single branch also occupies that sibling's lane.
                if range.start()==range.end() {
                    let child=kids[*range.start()];
                    self.nodes[child].span=self.nodes[child].span.max(self.nodes[index].span);
                }
                let s_style = Style::new(theme, "summary", data);
                let stroke = s_style.stroke("line-color", "line-width", Stroke::new(1.5_f32, self.nodes[index].accent));
                self.nodes[i].summaries.push(Summary {index,range,stroke});
            }
        }
        let mut callouts = vec![];
        if role != "callout" {
            for co in children(v, "callout") {
                callouts.push(self.collect(p, sheet, theme, co, Some(i), None, depth + 1, side, accent, "callout", raw_nodes, floats));
            }
        }
        let gap = self.nodes[i].gap();
        let (span, subtree_w) = if kids.is_empty() {
            (size.y, size.x)
        } else {
            match structure {
                LayoutKind::OrgDown | LayoutKind::OrgUp => (
                    size.y + 36. + kids.iter().map(|&j| self.nodes[j].span).fold(0_f32, f32::max),
                    size.x.max(kids.iter().map(|&j| self.nodes[j].subtree_w).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 20.),
                ),
                LayoutKind::TreeRight | LayoutKind::TreeLeft => (
                    size.y + 12. + kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 12.,
                    size.x.max(28. + kids.iter().map(|&j| self.nodes[j].subtree_w).fold(0_f32, f32::max)),
                ),
                LayoutKind::TimelineHorizontal => (
                    size.y.max(kids.iter().map(|&j| self.nodes[j].span).fold(0_f32, f32::max) * 2. + 56.),
                    size.x + 48. + kids.iter().map(|&j| self.nodes[j].subtree_w).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 36.,
                ),
                LayoutKind::TimelineVertical => (
                    size.y + 44. + kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 24.,
                    size.x.max(kids.iter().map(|&j| self.nodes[j].subtree_w).fold(0_f32, f32::max) * 2. + 80.),
                ),
                LayoutKind::FishboneLeft | LayoutKind::FishboneRight => (
                    size.y.max(kids.iter().map(|&j| self.nodes[j].span).fold(0_f32, f32::max) * 2. + 76.),
                    size.x + 56. + kids.iter().map(|&j| self.nodes[j].subtree_w).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 36.,
                ),
                LayoutKind::MatrixRow | LayoutKind::TreeTable => (
                    size.y.max(kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + kids.len().saturating_sub(1) as f32 * 16.),
                    size.x + 32. + kids.iter().map(|&j| self.nodes[j].subtree_w).fold(0_f32, f32::max),
                ),
                _ => (
                    size.y.max(kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + kids.len().saturating_sub(1) as f32 * gap),
                    size.x + 48. + kids.iter().map(|&j| self.nodes[j].subtree_w).fold(0_f32, f32::max),
                ),
            }
        };
        self.nodes[i].span = span;
        self.nodes[i].subtree_w = subtree_w;
        self.nodes[i].kids = kids;
        self.nodes[i].callouts = callouts;
        self.nodes[i].end = self.nodes.len();
        i
    }
    fn place(&mut self, i: usize, fallback: Pos2, raw_nodes: &[&Value]) {
        let center = point(&raw_nodes[i]["position"]).unwrap_or(fallback);
        let rect = Rect::from_center_size(center, self.nodes[i].rect.size());
        self.nodes[i].rect = rect;
        let structure = self.nodes[i].structure;
        match structure {
            LayoutKind::OrgDown | LayoutKind::OrgUp => {
                let dir = if structure == LayoutKind::OrgDown { 1. } else { -1. };
                let kids = self.nodes[i].kids.clone();
                let hgap = 20.;
                let vgap = 36.;
                let total_w = kids.iter().map(|&j| self.nodes[j].subtree_w).sum::<f32>() + hgap * kids.len().saturating_sub(1) as f32;
                let mut x = center.x - total_w * 0.5;
                for j in kids {
                    let w = self.nodes[j].subtree_w;
                    let cy = center.y + dir * (rect.height() * 0.5 + vgap + self.nodes[j].rect.height() * 0.5);
                    self.place(j, pos2(x + w * 0.5, cy), raw_nodes);
                    x += w + hgap;
                }
            }
            LayoutKind::TreeRight | LayoutKind::TreeLeft => {
                let dir = if structure == LayoutKind::TreeRight { 1. } else { -1. };
                let kids = self.nodes[i].kids.clone();
                let vgap = 12.;
                let indent = 28.;
                let mut y = rect.bottom() + vgap;
                for j in kids {
                    let csize = self.nodes[j].rect.size();
                    let cx = if dir > 0. { rect.left() + indent + csize.x * 0.5 } else { rect.right() - indent - csize.x * 0.5 };
                    self.place(j, pos2(cx, y + csize.y * 0.5), raw_nodes);
                    y += self.nodes[j].span + vgap;
                }
            }
            LayoutKind::TimelineHorizontal => {
                let kids = self.nodes[i].kids.clone();
                let mut x = rect.right() + 48.;
                let hgap = 36.;
                for (idx, j) in kids.into_iter().enumerate() {
                    let w = self.nodes[j].subtree_w;
                    let dir = if idx % 2 == 0 { -1. } else { 1. };
                    let cy = center.y + dir * (28. + self.nodes[j].rect.height() * 0.5);
                    self.place(j, pos2(x + self.nodes[j].rect.width() * 0.5, cy), raw_nodes);
                    x += w + hgap;
                }
            }
            LayoutKind::TimelineVertical => {
                let kids = self.nodes[i].kids.clone();
                let mut y = rect.bottom() + 44.;
                let vgap = 24.;
                for (idx, j) in kids.into_iter().enumerate() {
                    let dir = if idx % 2 == 0 { 1. } else { -1. };
                    let span = self.nodes[j].span;
                    let cx = center.x + dir * (36. + self.nodes[j].rect.width() * 0.5);
                    self.place(j, pos2(cx, y + span * 0.5), raw_nodes);
                    y += span + vgap;
                }
            }
            LayoutKind::FishboneLeft | LayoutKind::FishboneRight => {
                let spine_dir = if structure == LayoutKind::FishboneLeft { 1. } else { -1. };
                let kids = self.nodes[i].kids.clone();
                let mut x = if spine_dir > 0. { rect.right() + 56. } else { rect.left() - 56. };
                let hgap = 36.;
                for (idx, j) in kids.into_iter().enumerate() {
                    let w = self.nodes[j].subtree_w;
                    let rib_dir = if idx % 2 == 0 { -1. } else { 1. };
                    let cx = x + spine_dir * (self.nodes[j].rect.width() * 0.5 + 16.);
                    let cy = center.y + rib_dir * (38. + self.nodes[j].rect.height() * 0.5);
                    self.place(j, pos2(cx, cy), raw_nodes);
                    x += spine_dir * (w + hgap);
                }
            }
            LayoutKind::MatrixRow | LayoutKind::TreeTable => {
                let kids = self.nodes[i].kids.clone();
                let vgap = 16.;
                let total = kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + vgap * kids.len().saturating_sub(1) as f32;
                let mut y = center.y - total * 0.5;
                for j in kids {
                    let span = self.nodes[j].span;
                    let cx = rect.right() + 32. + self.nodes[j].rect.width() * 0.5;
                    self.place(j, pos2(cx, y + span * 0.5), raw_nodes);
                    y += span + vgap;
                }
            }
            _ => {
                for side in [-1., 1.] {
                    let mut kids: Vec<_> = self.nodes[i].kids.iter().copied().filter(|&j| self.nodes[j].side == side).collect();
                    if self.reversed_lane(i,side) {kids.reverse();}
                    let gap = self.nodes[i].gap();
                    let total = kids.iter().map(|&j| self.nodes[j].span).sum::<f32>() + gap*kids.len().saturating_sub(1) as f32;
                    let mut y = self.nodes[i].anchor_y() - total*0.5;
                    for j in kids {
                        let span = self.nodes[j].span;
                        let gutter = if structure == LayoutKind::BraceRight {
                            42.
                        } else {
                            (match (self.classic,self.nodes[i].depth) {(true,0)=>50.,(true,_)=>26.,(false,0)=>64.,_=>39.}) * if self.compact {0.7} else {1.}
                        };
                        let x = center.x + side*(rect.width()*0.5 + gutter + self.nodes[j].rect.width()*0.5);
                        let anchor_offset=if self.nodes[j].shape=="underline" {self.nodes[j].rect.height()*0.5} else {0.};
                        self.place(j, pos2(x, y + span*0.5-anchor_offset), raw_nodes);
                        y += span + gap;
                    }
                }
            }
        }
        for k in 0..self.nodes[i].summaries.len() {
            let summary = &self.nodes[i].summaries[k];
            let index = summary.index;
            let r = self.range_bounds(i, summary.range.clone());
            let side = self.nodes[index].side;
            let edge = if side>0. {r.right()} else {r.left()};
            let x = edge + side*(36. + self.nodes[index].rect.width()*0.5);
            self.place(index, pos2(x, r.center().y), raw_nodes);
        }
        for k in 0..self.nodes[i].callouts.len() {
            let ci = self.nodes[i].callouts[k];
            let csize = self.nodes[ci].rect.size();
            let fallback = pos2(rect.right() + 14. + csize.x * 0.5, rect.top() - 20. - csize.y * 0.5 - k as f32 * (csize.y + 8.));
            self.place(ci, fallback, raw_nodes);
        }
    }
    fn reversed_lane(&self, owner:usize, side:f32) -> bool {owner==0 && self.layout==0 && side<0.}
    /// The topic one slot away in the order the lane is painted, plus whether it sits after
    /// this one in the sheet's JSON order. `vertical` picks the axis the arrow points along:
    /// siblings stacked downwards reorder up/down, siblings stacked sideways left/right. A mind
    /// map's left lane is the mirrored half of that order, so stepping there walks the index
    /// backwards and stops at the lane edge instead of jumping across to the other side.
    fn reorder_target(&self, id: &str, delta: isize, vertical: bool) -> Option<(String, bool)> {
        let i = self.nodes.iter().position(|n| n.id() == id)?;
        let parent = self.nodes[i].parent?;
        if self.nodes[i].summary || self.nodes[i].callout {
            return None;
        }
        let siblings = &self.nodes[parent].kids;
        let own = siblings.iter().position(|&j| j == i)?;
        let side = self.nodes[i].side.signum();
        let mut lane: Vec<usize> = siblings.iter().copied()
            .filter(|&j| self.nodes[j].side.signum() == side).collect();
        if self.reversed_lane(parent, self.nodes[i].side) {
            lane.reverse();
        }
        let at = lane.iter().position(|&j| j == i)? as isize;
        let next = at + delta;
        if next < 0 || next as usize >= lane.len() {
            return None;
        }
        let target = lane[next as usize];
        let shift = self.nodes[target].rect.center() - self.nodes[i].rect.center();
        let signed = if vertical { shift.y } else { shift.x };
        let across = if vertical { shift.x.abs() } else { shift.y.abs() };
        let along = if delta < 0 { -signed } else { signed };
        if along <= 0. || across > along {
            return None;
        }
        let anchor = siblings.iter().position(|&j| j == target)?;
        Some((self.nodes[target].id().to_owned(), anchor > own))
    }
    fn range_bounds(&self, owner: usize, range: RangeInclusive<usize>) -> Rect {
        self.nodes[owner].kids[range].iter().fold(Rect::NOTHING, |bounds,&i| {
            self.nodes[i..self.nodes[i].end].iter().fold(bounds, |b,n|b.union(n.rect))
        })
    }
    fn bounds(&self) -> Rect { self.cached_bounds }
    fn hit(&self, pt: Pos2, ignore: std::ops::Range<usize>) -> Option<usize> {
        self.nodes.iter().enumerate().rev().find(|(i,n)| !ignore.contains(i) && n.rect.expand(2.).contains(pt)).map(|(i,_)|i)
    }
}

fn metadata_size(p:&Painter, n:&Node, z:f32) -> Vec2 {
    let count=n.markers.len();
    let has_eq = n.equation.is_some();
    let has_link = !n.href.is_empty();
    let has_att = n.has_attachment;
    if !n.note && !has_link && !has_att && !has_eq && n.labels.is_empty() && count==0 {return Vec2::ZERO;}
    let icon = (if n.note {16.} else {0.} + if has_link {16.} else {0.} + if has_att {16.} else {0.} + count as f32*17.)*z;
    let eq_galley = n.equation.as_ref().map(|eq| p.layout_no_wrap(eq.clone(), FontId::proportional(11.*z), Color::WHITE));
    let eq_w = eq_galley.as_ref().map_or(0., |g| g.size().x + 12.*z);
    let label = p.layout(n.labels.clone(),FontId::proportional(11.*z), Color::WHITE,(n.wrap*z-icon-eq_w).max(20.*z));
    vec2(icon + eq_w + label.size().x, 5.*z + label.size().y.max(eq_galley.map_or(0., |g| g.size().y + 2.*z)).max(if count>0 {15.*z} else {12.*z}))
}

#[derive(Clone)]
struct Boundary {
    title: String, rect: Rect, fill: Color, stroke: Stroke, text: Color, font: f32, shape: String, dashed: bool,
}

impl Map {
    fn compute_boundaries(&self, p: &Painter, theme: &Value, raw_nodes: &[&Value]) -> Vec<Boundary> {
        let mut out = Vec::new();
        for (i, owner) in self.nodes.iter().enumerate() {
            for data in raw_nodes[i]["boundaries"].as_array().into_iter().flatten() {
                let range = field(data, "range");
                let body = if range == "master" {
                    self.nodes[i..owner.end].iter().fold(owner.rect, |r,n|r.union(n.rect))
                } else if let Some(range) = child_range(range, owner.kids.len()) {
                    self.range_bounds(i, range)
                } else { continue; };
                let style = Style::new(theme, "boundary", data);
                let stroke = style.stroke("line-color", "line-width", Stroke::new(1.25_f32, tint(owner.accent,0.55)));
                let font = style.length("fo:font-size").unwrap_or(12.).clamp(4.,160.);
                let text = style.color("fo:color").unwrap_or(if self.dark_paper { rgb(0xe8ebf0) } else { INK });
                let title = field(data,"title").to_owned();
                let mut rect = body.expand2(vec2(11.,9.));
                if !title.is_empty() {
                    let label = p.layout(title.clone(),FontId::proportional(font),text,body.width().max(80.));
                    rect.min.y -= label.size().y + 4.;
                    rect.max.x = rect.right().max(rect.left() + label.size().x + 22.);
                }
                let shape = style.text("shape-class").rsplit('.').next().unwrap_or("").to_owned();
                let dashed = style.text("border-line-pattern") == "dash" || style.text("line-pattern") == "dash";
                out.push(Boundary {title,rect,fill:style.color("svg:fill").unwrap_or(tint(owner.accent,0.045)),stroke,text,font,shape,dashed});
            }
        }
        // Paint enclosing regions first so nested boundaries stay visible.
        out.sort_by(|a,b| b.rect.area().total_cmp(&a.rect.area()));
        out
    }
}

impl Boundary {
    fn paint(&self, p:&Painter, v:View) {
        let r = v.rect(self.rect);
        if !r.intersects(p.clip_rect()) {return;}
        let stroke = Stroke::new(self.stroke.width*v.z, self.stroke.color);
        if matches!(self.shape.as_str(), "wave" | "scalloped") {
            let mut pts = Vec::new();
            let steps = 16usize;
            for i in 0..steps { let t = i as f32 / steps as f32; pts.push(pos2(r.left() + r.width()*t, r.top() + (t*std::f32::consts::TAU*3.).sin()*2.5*v.z)); }
            for i in 0..steps { let t = i as f32 / steps as f32; pts.push(pos2(r.right() + (t*std::f32::consts::TAU*2.).sin()*2.5*v.z, r.top() + r.height()*t)); }
            for i in 0..steps { let t = i as f32 / steps as f32; pts.push(pos2(r.right() - r.width()*t, r.bottom() + (t*std::f32::consts::TAU*3.).sin()*2.5*v.z)); }
            for i in 0..steps { let t = i as f32 / steps as f32; pts.push(pos2(r.left() + (t*std::f32::consts::TAU*2.).sin()*2.5*v.z, r.bottom() - r.height()*t)); }
            p.add(egui::Shape::convex_polygon(pts.clone(), self.fill, Stroke::NONE));
            pts.push(pts[0]);
            patterned_line(p, pts, stroke, if self.dashed {"dash"} else {"solid"}, v.z);
        } else {
            let rad = if self.shape == "rect" { 0. } else { 8.*v.z };
            if self.dashed {
                p.rect_filled(r, rad, self.fill);
                let mut pts = Vec::new();
                egui::epaint::tessellator::path::rounded_rectangle(&mut pts, r, egui::epaint::CornerRadiusF32::same(rad));
                pts.push(pts[0]);
                patterned_line(p, pts, stroke, "dash", v.z);
            } else {
                p.rect(r, rad, self.fill, stroke, egui::StrokeKind::Inside);
            }
        }
        if !self.title.is_empty() {
            let label = p.layout(self.title.clone(),FontId::proportional(self.font*v.z),self.text,(r.width()-22.*v.z).max(1.));
            p.galley(r.left_top()+vec2(11.,5.)*v.z,label,self.text);
        }
    }
}

fn summary_path(map: &Map, owner: usize, summary: &Summary) -> ([Pos2; 7], Pos2) {
    let topic = &map.nodes[summary.index];
    let body = map.range_bounds(owner, summary.range.clone());
    let side = topic.side;
    let x = (if side > 0. {body.right()} else {body.left()}) + side*9.;
    let rail = x + side*9.;
    let (top,mid,bottom) = (body.top(),body.center().y,body.bottom());
    ([pos2(x,top),pos2(rail,top+5.),pos2(rail,mid-4.),pos2(rail+side*5.,mid),pos2(rail,mid+4.),pos2(rail,bottom-5.),pos2(x,bottom)],
     topic.rect.center() - vec2(side*topic.rect.width()*0.5,0.))
}

fn hit_summary(map: &Map, pt: Pos2, radius: f32) -> Option<usize> {
    for (i, owner) in map.nodes.iter().enumerate().rev() {
        for summary in owner.summaries.iter().rev() {
            let (path, tip) = summary_path(map, i, summary);
            let close = |a: Pos2, b: Pos2| {
                let d = b-a;
                let t = ((pt-a).dot(d) / d.length_sq().max(f32::EPSILON)).clamp(0.,1.);
                pt.distance_sq(a + d*t) <= radius*radius
            };
            if close(path[3],tip) || path.windows(2).any(|s| close(s[0],s[1])) {return Some(summary.index);}
        }
    }
    None
}

fn draw_summaries(p:&Painter, map:&Map, v:View, selected: &[String]) {
    for (i, owner) in map.nodes.iter().enumerate() {
        for summary in &owner.summaries {
            let topic = &map.nodes[summary.index];
            let (pts, tip) = summary_path(map, i, summary);
            let stroke = summary.stroke;
            let stroke = if selected.iter().any(|id|id==topic.id()) {Stroke::new((stroke.width*v.z).max(2.),FOCUS)}
                else {Stroke::new(stroke.width*v.z,stroke.color)};
            p.add(egui::Shape::line(pts.map(|p|v.screen(p)).to_vec(),stroke));
            p.line_segment([v.screen(pts[3]),v.screen(tip)],stroke);
        }
    }
}

#[derive(Clone, Copy)]
struct View { origin: Pos2, z: f32 }
impl View {
    fn screen(self, p:Pos2) -> Pos2 {self.origin + p.to_vec2()*self.z}
    fn world(self, p:Pos2) -> Pos2 {((p-self.origin)/self.z).to_pos2()}
    fn rect(self,r:Rect) -> Rect {Rect::from_min_max(self.screen(r.min),self.screen(r.max))}
}

impl Canvas {
    fn summary_controls(&mut self, ui:&egui::Ui, map:&Map, view:View, selected:&[String], area:Rect, can_pick:bool, actions:&mut Vec<Action>) -> (Vec<Rect>, bool) {
        let mut outlines = vec![];
        let mut over = false;
        let unit = view.z.max(1.);
        let pointer = ui.input(|i|i.pointer.interact_pos());
        for (i,owner) in map.nodes.iter().enumerate() {
            for summary in &owner.summaries {
                let label = map.nodes[summary.index].id();
                if !selected.iter().any(|id|id==label) {continue;}
                let mut r=view.rect(map.range_bounds(i,summary.range.clone())).expand(2.*unit);
                let Some(pointer)=pointer else {outlines.push(r); continue};
                for (start,at) in [(true,r.center_top()),(false,r.center_bottom())] {
                    if can_pick && Rect::from_center_size(at,Vec2::splat(16.*unit)).contains(pointer) {
                        over=true;
                        if self.summary_grab.is_none() && ui.input(|s|s.pointer.primary_pressed() && !s.key_down(egui::Key::Space)) {
                            self.summary_grab=Some((label.into(),start,pointer));
                        }
                    }
                }
                if let Some((_,top,press))=self.summary_grab.as_ref().filter(|g|g.0==label) {
                    let (lo,hi)=(*summary.range.start(),*summary.range.end());
                    let reversed=summary.range.clone().all(|j|map.reversed_lane(i,map.nodes[owner.kids[j]].side));
                    let start=*top ^ reversed;
                    let fixed=if start {hi} else {lo};
                    // KA: use a lane only if it contains the entire existing summary.
                    let side=map.nodes[owner.kids[fixed]].side;
                    let same_side=|idx:usize| map.nodes[owner.kids[idx]].side==side;
                    let confined=summary.range.clone().all(same_side);
                    let candidates:Box<dyn Iterator<Item=usize>>=if start {Box::new((0..=hi).rev())} else {Box::new(lo..owner.kids.len())};
                    let mut index=fixed;
                    let y=view.world(pointer).y;
                    let mut limit=fixed;
                    let mut passed=true;
                    for j in candidates.take_while(|&j|!confined || same_side(j)) {
                        limit=j;
                        let anchor=map.nodes[owner.kids[j]].rect.center().y;
                        passed &= if *top {y<=anchor} else {y>=anchor};
                        if passed {index=j;}
                    }
                    let edge=view.rect(map.range_bounds(i,limit..=limit));
                    let anchor=view.rect(map.nodes[owner.kids[fixed]].rect);
                    if *top {r.min.y=pointer.y.max(edge.top()-2.*unit).min(anchor.top()).min(r.max.y);}
                    else {r.max.y=pointer.y.min(edge.bottom()+2.*unit).max(anchor.bottom()).max(r.min.y);}
                    let (a,b)=if start {(index,hi)} else {(lo,index)};
                    if ui.input(|s|s.pointer.primary_released()) && area.contains(pointer) && pointer.distance(*press)>2. && (a,b)!=(lo,hi) {
                        actions.push(Action::ResizeSummary(label.into(),a,b));
                    }
                }
                outlines.push(r);
            }
        }
        (outlines,over)
    }
    pub(crate) fn release_title_focus(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.editing.take() {
            ctx.memory_mut(|m| m.surrender_focus(id));
            self.title_composing = false;
            self.save_after_edit = None;
        }
    }
    pub fn fit(&mut self) {self.pending_fit = true;}
    pub fn cancel_drag(&mut self) {if self.summary_grab.take().is_some() || self.drag.take().is_some() || self.marquee.take().is_some() {self.panning=false;self.drag_cancelled=true;}}

    fn cached_map_for(&self, sheet: &Value) -> Option<&Map> {
        let cached = self.layout_cache.as_ref()?;
        let font_gen = self.measure_ctx.as_ref().map_or(0, crate::fonts::generation);
        if cached.key.layout == self.layout
            && cached.key.palette == self.palette
            && cached.key.font_gen == font_gen
            && cached.key.sheet_hash == hash_value(sheet)
        {
            Some(&cached.map)
        } else {
            None
        }
    }

    pub fn floating_sibling_position(&self, sheet: &Value, id: &str) -> Option<Pos2> {
        let owned;
        let map = if let Some(cached) = self.cached_map_for(sheet) {
            cached
        } else {
            let painter = self.measure_ctx.as_ref()?.debug_painter();
            owned = Map::build(&painter, sheet, self.layout, self.palette);
            &owned
        };
        let i = map.index_of(id)?;
        let node = &map.nodes[i];
        let bottom = map.nodes[i..node.end].iter().map(|n| n.rect.bottom()).fold(node.rect.bottom(), f32::max);
        Some(pos2(node.rect.center().x, bottom + 5. + node.rect.height() / 2.))
    }

    pub fn visible_ids(&self, sheet:&Value) -> Vec<String> {
        if let Some(cached) = self.cached_map_for(sheet) {
            return cached.nodes.iter().map(|n| n.id().to_owned()).collect();
        }
        let collect=|ctx:&egui::Context| Map::build(&ctx.debug_painter(),sheet,self.layout,self.palette).nodes.iter().map(|n|n.id().to_owned()).collect();
        if let Some(ctx)=&self.measure_ctx {return collect(ctx);}
        let mut ids=vec![]; let _=egui::Context::default().run(Default::default(),|ctx|ids=collect(ctx)); ids
    }

    pub fn topic_centers(&self, ctx: &egui::Context, sheet: &Value) -> HashMap<String, (f32, f32)> {
        if let Some(cached) = self.cached_map_for(sheet) {
            return cached.nodes.iter().map(|n| (n.id().to_owned(), (n.rect.center().x, n.rect.center().y))).collect();
        }
        Map::build(&ctx.debug_painter(), sheet, self.layout, self.palette)
            .nodes
            .into_iter()
            .map(|n| (n.id, (n.rect.center().x, n.rect.center().y)))
            .collect()
    }
    #[cfg(test)]
    pub fn show(&mut self, ui:&mut egui::Ui, sheet:&Value, selected:&str, edit:&mut Option<String>, doc:&Document) -> Vec<Action> {
        let selected_ids = [selected.to_owned()];
        self.show_with_selection(ui, sheet, selected, &selected_ids, edit, doc)
    }

    pub fn show_with_selection(&mut self, ui:&mut egui::Ui, sheet:&Value, selected:&str, selected_ids:&[String], edit:&mut Option<String>, doc:&Document) -> Vec<Action> {
        self.measure_ctx = Some(ui.ctx().clone());
        let (area, response) = ui.allocate_exact_size(ui.available_size_before_wrap().max(Vec2::splat(1.)), egui::Sense::click_and_drag());
        let p = ui.painter_at(area);
        let dark_ui = ui.visuals().dark_mode;
        let explicit_bg = Style::new(&sheet["theme"], "map", sheet).color("svg:fill");
        let paper = explicit_bg.unwrap_or(if dark_ui { Color::from_rgb(24, 26, 32) } else { Color::WHITE });
        let dark_paper = (0.299 * paper.r() as f32 + 0.587 * paper.g() as f32 + 0.114 * paper.b() as f32) < 96.0;
        p.rect_filled(area, 0., paper);
        let key = LayoutCacheKey {
            sheet_hash: hash_value(sheet),
            layout: self.layout,
            palette: self.palette,
            dark_paper,
            font_gen: crate::fonts::generation(ui.ctx()),
            ppp_bits: ui.ctx().pixels_per_point().to_bits(),
        };
        if self.layout_cache.as_ref().is_none_or(|c| c.key != key) {
            let built = Map::build_with_theme(&p, sheet, self.layout, self.palette, dark_paper);
            #[cfg(test)]
            { self.layout_builds += 1; }
            self.layout_cache = Some(LayoutCache { key, map: built });
        }
        let mut cached = self.layout_cache.take().unwrap();
        let map = &mut cached.map;
        self.inspector_widths.clear();
        let selected_set: std::collections::HashSet<_> = selected_ids.iter().map(String::as_str).collect();
        self.inspector_widths.extend(map.nodes.iter().filter(|n| selected_set.contains(n.id()))
            .map(|n| (n.id().to_owned(), n.rect.width())));
        self.inspector_sample=map.index_of(selected).map(|i| &map.nodes[i]).map(|n|(selected.to_owned(),TopicSample{width:n.rect.width(),font:n.font,bold:n.bold,fill:n.fill,ink:n.fg,border:n.border,line:n.line}));
        let mut actions = vec![];
        if map.nodes.is_empty() { self.layout_cache = Some(cached); return actions; }
        let key = sheet["id"].as_str().unwrap_or(map.nodes[0].id());
        let opening = self.images.begin(ui.ctx(), doc) || self.sheet.as_deref() != Some(key);
        if opening {
            self.sheet = Some(key.to_owned()); self.fit(); self.drag = None; self.summary_grab=None; self.marquee = None; self.editing = None; self.panning = false;
        }
        let explicit_fit = self.pending_fit;
        if explicit_fit && area.width()>1. && area.height()>1. {
            let mut bounds = map.bounds();
            for b in &map.boundaries { bounds = bounds.union(b.rect); }
            for rel in relationship_curves(map, sheet) {bounds = bounds.union(rel.bounds(&p));}
            let (padding, max_zoom) = if opening {
                (Vec2::splat(64.).min(area.size()*0.2), 1.)
            } else {
                (Vec2::splat(2. * 10.), MAX_ZOOM)
            };
            let room = area.size() - padding;
            self.zoom = (room.x/bounds.width().max(1.)).min(room.y/bounds.height().max(1.)).clamp(MIN_ZOOM, max_zoom);
            self.pan = -bounds.center().to_vec2()*self.zoom;
            if opening && map.classic && self.layout==0 && self.zoom==1. {
                // The opening two-sided view places the root in the visible page, clear of the scroll rails.
                let root_pan=vec2(-8.,2.5)-map.nodes[0].rect.center().to_vec2();
                if area.shrink2(padding*0.5).contains_rect(bounds.translate(area.center().to_vec2()+root_pan)) {self.pan=root_pan;}
            }
            self.pending_fit = false;
        }
        self.zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if response.contains_pointer() && !response.context_menu_opened() {
            if let Some(pt) = pointer {
                let (scale, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
                if scale != 1. {
                    let z = (self.zoom * scale).clamp(MIN_ZOOM, MAX_ZOOM);
                    let arm = pt - area.center() - self.pan;
                    self.pan += arm*(1. - z/self.zoom); self.zoom = z;
                } else if self.wheel_zoom && !ui.input(|i| i.modifiers.shift) && scroll.y.abs() > 0.01 {
                    let factor = (1.0 + scroll.y * 0.0025).clamp(0.75, 1.35);
                    let z = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
                    let arm = pt - area.center() - self.pan;
                    self.pan += arm * (1. - z / self.zoom);
                    self.zoom = z;
                } else { self.pan += scroll; }
            }
        }
        if let Some(n)=self.center_on.take().and_then(|id|map.index_of(&id).map(|i|&map.nodes[i])){self.pan=-n.rect.center().to_vec2()*self.zoom;}
        self.reveal_keyboard_selection(map, selected, area, p.clip_rect());
        let mut view = View {origin: area.center()+self.pan, z:self.zoom};
        let middle = egui::PointerButton::Middle;
        if ui.input(|i|i.key_pressed(egui::Key::Escape) || !i.focused) {self.cancel_drag();}
        let (summary_outlines,summary_hover)=self.summary_controls(ui,map,view,selected_ids,area,
            response.contains_pointer() && !self.drag_cancelled && self.drag.is_none() && !self.panning && edit.is_none(),&mut actions);
        let topic_lift = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down() && i.pointer.press_origin().zip(pointer).is_some_and(|(start,now)| (now-start).abs().max_elem()>4.));
        let pan_drag = response.drag_started_by(middle)
            || response.drag_started_by(egui::PointerButton::Secondary)
            || (topic_lift && ui.input(|s| s.key_down(egui::Key::Space)));
        let freeform = sheet["mindcraftFreeform"] == true;
        if self.summary_grab.is_none() && self.drag.is_none() && self.marquee.is_none() && !self.panning && !self.drag_cancelled && (topic_lift || pan_drag) {
            if let Some(start) = ui.input(|i| i.pointer.press_origin()) {
                let pt = view.world(start);
                if pan_drag {
                    self.panning = true;
                } else if let Some(i) = map.hit(pt,0..0).filter(|&i| (freeform || i != 0) && !map.nodes[i].summary) {
                    let n = &map.nodes[i];
                    self.drag = Some((n.id().to_owned(), n.rect.center()-pt));
                    if selected_set.len() <= 1 || !selected_set.contains(n.id()) {
                        actions.push(Action::Select(n.id().into()));
                    }
                } else if let Some(now) = pointer {
                    self.marquee = Some((start, now));
                }
            }
        }
        if let Some((start, _)) = self.marquee {
            if let Some(now) = pointer {
                self.marquee = Some((start, now));
            }
            if ui.input(|s| s.pointer.primary_released()) {
                let (a, b) = self.marquee.take().unwrap();
                let rect = Rect::from_two_pos(a, b);
                let additive = ui.input(|s| s.modifiers.shift || s.modifiers.command || s.modifiers.ctrl);
                let ids: Vec<String> = map.nodes.iter()
                    .filter(|n| !n.id().is_empty() && view.rect(n.rect).intersects(rect))
                    .map(|n| n.id().to_owned())
                    .collect();
                if !ids.is_empty() {
                    actions.push(Action::MarqueeSelect(ids, additive));
                }
            }
        }
        if self.panning {
            self.pan += response.drag_delta(); view.origin = area.center()+self.pan;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let mut target = None;
        let mut insertion = None;
        if self.drag.is_some() {
            if let Some(pt) = pointer.filter(|pt| area.contains(*pt)) {
                let edge = 46.0;
                let pull = |d: f32| if d < edge { (1. - d/edge).powi(2) * 9. } else { 0. };
                let drift = vec2(pull(pt.x - area.left()) - pull(area.right() - pt.x), pull(pt.y - area.top()) - pull(area.bottom() - pt.y));
                if drift != vec2(0., 0.) {
                    self.pan += drift;
                    view.origin = area.center() + self.pan;
                }
            }
        }
        let mut saved_rects: Vec<(usize, Rect)> = Vec::new();
        if let (Some((id, offset)), Some(pt)) = (&self.drag, pointer) {
            if let Some(i) = map.index_of(id) {
                let end = map.nodes[i].end;
                let world = view.world(pt);
                let (shift,copy,pin) = ui.input(|s|(s.modifiers.shift,s.modifiers.alt,s.modifiers.command && !s.modifiers.alt && !s.modifiers.shift));
                let main_free=map.nodes[i].parent==Some(0) && sheet["topicPositioning"]=="free";
                let floating_free=map.nodes[i].parent.is_none() && sheet["floatingTopicFlexible"]==true;
                let free = freeform || shift || pin || main_free || floating_free;
                if area.contains(pt) && !free {
                    // Over a topic: its middle reparents, its top/bottom quarter reorders next to it.
                    // Between topics: the whole gap belongs to the nearer sibling, so a drop in the
                    // middle of the gap reorders instead of tearing the branch out as a floating topic.
                    if let Some(j) = map.hit(world,i..end).filter(|&j|!map.contains_descendant(i, j)) {
                        let n = &map.nodes[j];
                        if n.parent.is_some() && !n.summary && !n.callout && (world.y-n.rect.center().y).abs() >= n.rect.height()*0.25 {
                            insertion = Some((j,world.y>n.rect.center().y));
                        } else {
                            target = Some(j);
                        }
                    } else {
                        let pad = 24.0/view.z;
                        let mut best: Option<(f32,usize)> = None;
                        for (j,n) in map.nodes.iter().enumerate() {
                            if (i..end).contains(&j) || n.parent.is_none() || n.summary || n.callout {continue;}
                            if map.contains_descendant(i, j) {continue;}
                            let reach = n.rect.height().max(24.) + pad;
                            let band = Rect::from_min_max(pos2(n.rect.left()-pad,n.rect.center().y-reach),pos2(n.rect.right()+pad,n.rect.center().y+reach));
                            if !band.contains(world) {continue;}
                            let d = (world.y-n.rect.center().y).abs();
                            if best.is_none_or(|(closest,_)| d < closest) {best=Some((d,j));}
                        }
                        if let Some((_,j)) = best {
                            insertion = Some((j,world.y>map.nodes[j].rect.center().y));
                        }
                    }
                }
                // Only a drop that is clearly away from every topic turns a branch into a floating one;
                // a near miss snaps back instead of detaching the branch.
                let clear = map.nodes.iter().enumerate().all(|(j,n)| (i..end).contains(&j) || !n.rect.expand(28.).contains(world));
                let mut center = world + *offset;
                // Free-moving topics clear occupied bounds unless layering is enabled. The preview
                // uses the same resolver as the layout, so dropping lands where the ghost was.
                if (main_free || floating_free) && sheet["topicOverlapping"]!="overlap" {
                    let size=map.nodes[i].rect.size();
                    let others:Vec<_>=map.nodes.iter().enumerate().filter(|(j,_)|!(i..end).contains(j)).map(|(_,n)|n.rect).collect();
                    let settled=settle_rect(Rect::from_center_size(center,size),&others,TOPIC_GAP);
                    center.y=settled.center().y;
                }
                let delta = center-map.nodes[i].rect.center();
                let mut j=i;
                while j<end {
                    let n=&mut map.nodes[j];
                    if j!=i && n.has_position {j=n.end;} else {saved_rects.push((j, n.rect)); n.rect=n.rect.translate(delta);j+=1;}
                }
                ui.ctx().set_cursor_icon(if copy {egui::CursorIcon::Copy} else {egui::CursorIcon::Grabbing});
                if ui.input(|s|s.pointer.primary_released()) && area.contains(pt) {
                    let previous=actions.len();
                    if freeform || pin || ((main_free || floating_free) && !shift) {actions.push(Action::Move(id.clone(),center.x,center.y));}
                    else if let Some((j,below)) = insertion {
                        let n=&map.nodes[j];
                        let after=below ^ n.parent.is_some_and(|owner|map.reversed_lane(owner,n.side));
                        actions.push(Action::Beside(id.clone(),n.id().into(),after));
                    }
                    else if let Some(t) = target { actions.push(Action::Reparent(id.clone(),map.nodes[t].id().into())); }
                    else if free || clear || map.nodes[i].parent.is_none() {actions.push(Action::Detach(id.clone(),center.x,center.y));}
                    if copy && actions.len()>previous {let drop=actions.pop().unwrap();actions.push(Action::CopyDrop(id.clone(),Box::new(drop)));}
                }
            }
        }
        let hover_pt = pointer.filter(|pt| area.contains(*pt) && response.contains_pointer()).map(|pt|view.world(pt));
        let hit = hover_pt.and_then(|pt|map.hit(pt,0..0));
        let click_hit = hit.or_else(|| hover_pt.and_then(|pt|hit_summary(map,pt,4./view.z)));
        let asset_target=hit.filter(|_| response.dnd_hover_payload::<crate::editor::marker_sidebar::SidebarAsset>().is_some());
        if let Some(i)=asset_target {if let Some(payload)=response.dnd_release_payload::<crate::editor::marker_sidebar::SidebarAsset>(){actions.push(Action::ApplyAsset(map.nodes[i].id().into(),(*payload).clone()));}}
        // Use screen bounds for both painting and picking: below 100% the plus keeps its size.
        let mut add_buttons = Vec::with_capacity(2);
        if self.show_quick_add && selected_ids.len()==1 && edit.is_none() && !self.panning && self.drag.is_none() && view.z > 0.3 {
            if let Some((index, n)) = map.nodes.iter().enumerate().find(|(_,n)| n.id()==selected && !n.callout) {
                let size = 20. * view.z.max(1.);
                let r = view.rect(n.rect);
                let side = if index == 0 { match self.layout {
                    1 => 1., 2 => -1., _ if n.kids.iter().filter(|&&i| map.nodes[i].side>0.).count() >= 3 => -1., _ => 1.,
                }} else {n.side};
                let fold_space = if n.can_fold() && (index != 0 || n.folded()) {17.*view.z} else {0.};
                let gap = 7. * view.z.max(1.);
                let child = r.center()+vec2(side*(r.width()/2.+gap+size/2.+fold_space),0.);
                add_buttons.push((Rect::from_center_size(child,Vec2::splat(size)),true));
                if n.parent.is_some() && !n.summary {
                    let sibling = r.center_bottom()+vec2(0.,gap+size/2.);
                    add_buttons.push((Rect::from_center_size(sibling,Vec2::splat(size)),false));
                }
            }
        }
        let badge = hover_pt.and_then(|pt| map.nodes.iter().rposition(|n| n.can_fold() && (n.folded() || n.id()==selected || n.rect.expand(22.).contains(pt)) && n.badge().distance(pt)<9.));
        let badge = badge.filter(|&i| i!=0 || map.nodes[i].folded() || selected!=map.nodes[i].id());
        if !self.panning && self.drag.is_none() && (click_hit.is_some() || badge.is_some()) { response.clone().on_hover_cursor(egui::CursorIcon::PointingHand); }
        if self.summary_grab.is_some() || summary_hover {ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);}
        let relations = relationship_curves(map, sheet);
        if let Some((ref rid, handle_idx)) = self.rel_grab.clone() {
            if let Some(pt) = pointer {
                let wpt = view.world(pt);
                if ui.input(|s| s.pointer.primary_released()) {
                    if let Some(rel) = relations.iter().find(|r| r.id == rid) {
                        let c0 = if handle_idx == 0 { wpt - rel.base[0].to_vec2() } else { rel.points[1] - rel.base[0].to_vec2() };
                        let c1 = if handle_idx == 1 { wpt - rel.base[1].to_vec2() } else { rel.points[2] - rel.base[1].to_vec2() };
                        actions.push(Action::MoveRelationControl(rid.clone(), [c0.x, c0.y], [c1.x, c1.y]));
                    }
                    self.rel_grab = None;
                }
            }
        } else if let Some(ref rid) = self.selected_rel {
            if let (Some(pt), Some(rel)) = (pointer, relations.iter().find(|r| r.id == rid)) {
                for (hi, cp) in [rel.points[1], rel.points[2]].into_iter().enumerate() {
                    if view.screen(cp).distance(pt) <= 8. {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        if ui.input(|s| s.pointer.primary_pressed()) {
                            self.rel_grab = Some((rid.clone(), hi));
                        }
                    }
                }
            }
        }
        let rel_hit = hover_pt.and_then(|pt| {
            relations.iter().find(|r| {
                let flat = r.polyline();
                flat.windows(2).any(|w| {
                    let d = w[1] - w[0];
                    let t = ((pt - w[0]).dot(d) / d.length_sq().max(f32::EPSILON)).clamp(0., 1.);
                    pt.distance(w[0] + d * t) <= 6. / view.z
                })
            }).map(|r| r.id.to_owned())
        });
        if self.summary_grab.is_none() && self.drag.is_none() && self.rel_grab.is_none() && !self.drag_cancelled && (response.clicked_by(egui::PointerButton::Primary) || response.double_clicked()) {
            if let Some(i) = badge {actions.push(Action::Toggle(map.nodes[i].id().into()));}
            else if let Some(i) = click_hit {
                self.selected_rel = None;
                let id = map.nodes[i].id();
                let modifiers = ui.input(|s| s.modifiers);
                actions.push(if modifiers.shift {
                    Action::RangeSelect(id.into())
                } else if modifiers.command || modifiers.ctrl {
                    Action::ToggleSelect(id.into())
                } else {
                    Action::Select(id.into())
                });
                if response.double_clicked() && !(modifiers.command || modifiers.ctrl || modifiers.shift) {actions.push(Action::Edit(id.into()));}
            } else if let Some(rid) = rel_hit.clone() {
                self.selected_rel = Some(rid.clone());
                if response.double_clicked() { actions.push(Action::EditRelation(rid)); }
            } else if response.double_clicked() {if let Some(pt)=hover_pt {actions.push(Action::Float(pt.x,pt.y));}}
            else { self.selected_rel = None; actions.push(Action::CanvasBackground); }
        }
        if response.secondary_clicked() {
            if hit.is_none() && rel_hit.is_some() {
                self.selected_rel = rel_hit;
                self.menu = (None, hover_pt.unwrap_or(Pos2::ZERO));
            } else {
                self.menu = (hit.map(|i|map.nodes[i].id().to_owned()), hover_pt.unwrap_or(Pos2::ZERO));
                if let Some(id)=&self.menu.0 {actions.push(Action::Select(id.clone()));}
            }
        }
        response.context_menu(|ui| {
            ui.spacing_mut().item_spacing = vec2(0., 2.);
            ui.set_min_width(188.);
            if let Some(n) = self.menu.0.as_ref().and_then(|id|map.index_of(id).map(|i|&map.nodes[i])) {
                let id=n.id();
                let mut item = |ui:&mut egui::Ui, icon: Option<char>, text:&str, hint: Option<&str>, action:Action| {
                    if crate::interface::menu_item(ui, icon, text, hint, true).clicked() { actions.push(action); ui.close_menu(); }
                };
                item(ui, Some('\u{e132}'), "编辑主题", None, Action::Edit(id.into()));
                if n.parent.is_some() && n.has_position {
                    item(ui, Some('\u{e14b}'), "恢复自动排版", None, Action::AutoPlace(id.into()));
                }
                item(ui, Some('\u{e140}'), "添加子主题", None, Action::Child(id.into()));
                if n.parent.is_some() && !n.summary {
                    item(ui, Some('\u{e140}'), "添加同级主题", None, Action::Sibling(id.into()));
                }
                if map.reorder_target(id, -1, true).is_some() || map.reorder_target(id, 1, true).is_some() {
                    if let Some((anchor, after)) = map.reorder_target(id, -1, true) {
                        item(ui, Some('\u{e04e}'), "上移", Some("⌥↑"), Action::Beside(id.into(), anchor, after));
                    }
                    if let Some((anchor, after)) = map.reorder_target(id, 1, true) {
                        item(ui, Some('\u{e046}'), "下移", Some("⌥↓"), Action::Beside(id.into(), anchor, after));
                    }
                } else {
                    if let Some((anchor, after)) = map.reorder_target(id, -1, false) {
                        item(ui, Some('\u{e04c}'), "左移", Some("⌥←"), Action::Beside(id.into(), anchor, after));
                    }
                    if let Some((anchor, after)) = map.reorder_target(id, 1, false) {
                        item(ui, Some('\u{e04d}'), "右移", Some("⌥→"), Action::Beside(id.into(), anchor, after));
                    }
                }
                if !n.callout { item(ui, Some('\u{e077}'), "插入标注", None, Action::AddCallout(id.into())); }
                item(ui, Some('\u{e0f0}'), "插入本地图片…", None, Action::InsertImage(id.into()));
                item(ui, Some('\u{e105}'), "设置超链接…", None, Action::EditField(id.into(),"超链接"));
                if !n.href.is_empty() { item(ui, Some('\u{e0b9}'), "打开超链接", None, Action::OpenLink(id.into())); }
                item(ui, Some('\u{e164}'), "插入公式 (LaTeX)…", None, Action::EditField(id.into(),"公式"));
                if n.can_fold() {
                    item(ui, Some('\u{e071}'), if n.folded(){"展开分支"}else{"折叠分支"}, None, Action::Toggle(id.into()));
                }
                if !n.kids.is_empty() { item(ui, Some('\u{e10b}'), "按标题排序子主题", None, Action::SortChildren(id.into())); }
                if id!=map.nodes[0].id() { item(ui, Some('\u{e256}'), "聚焦此分支 / 退出聚焦", None, Action::ToggleScope(id.into())); }
                crate::interface::menu_sep(ui);
                item(ui, Some('\u{e0a3}'), "复制样式", None, Action::CopyStyle(id.into()));
                item(ui, Some('\u{e087}'), "粘贴样式", None, Action::PasteStyle(id.into()));
                item(ui, Some('\u{e14b}'), "重置样式", None, Action::ResetStyle(id.into()));
                if id!=map.nodes[0].id() {
                    crate::interface::menu_sep(ui);
                    if crate::interface::menu_item_danger(ui, Some('\u{e18d}'), "删除主题", true).clicked() {
                        actions.push(Action::Delete(id.into()));
                        ui.close_menu();
                    }
                }
            } else if let Some(ref rid) = self.selected_rel {
                let rel_ref = relations.iter().find(|r| r.id == rid);
                if crate::interface::menu_item(ui, Some('\u{e132}'), "编辑联系线文字…", None, true).clicked() {
                    actions.push(Action::EditRelation(rid.clone())); ui.close_menu();
                }
                ui.menu_button("线形", |ui| {
                    let cur = rel_ref.map_or("curve", |r| r.line_class.as_str());
                    for (label, code) in [("曲线", "curve"), ("直线", "straight"), ("折线", "elbow")] {
                        if crate::interface::menu_check(ui, label, cur == code).clicked() {
                            actions.push(Action::StyleRelation(rid.clone(), "line-class".into(), code.into()));
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("线型", |ui| {
                    let cur = rel_ref.map_or("dash", |r| r.line_pattern.as_str());
                    for (label, code) in [("虚线", "dash"), ("实线", "solid"), ("点线", "dot"), ("长虚线", "longDash"), ("点划线", "dashDot")] {
                        if crate::interface::menu_check(ui, label, cur == code).clicked() {
                            actions.push(Action::StyleRelation(rid.clone(), "line-pattern".into(), code.into()));
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("起点箭头", |ui| {
                    let cur = rel_ref.map_or("none", |r| r.begin_arrow.as_str());
                    for (label, code) in [("无", "none"), ("箭头", "arrow"), ("实心三角", "triangle"), ("圆点", "dot"), ("菱形", "diamond")] {
                        if crate::interface::menu_check(ui, label, cur == code).clicked() {
                            actions.push(Action::StyleRelation(rid.clone(), "arrow-begin-class".into(), code.into()));
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("终点箭头", |ui| {
                    let cur = rel_ref.map_or("arrow", |r| r.end_arrow.as_str());
                    for (label, code) in [("无", "none"), ("箭头", "arrow"), ("实心三角", "triangle"), ("圆点", "dot"), ("菱形", "diamond")] {
                        if crate::interface::menu_check(ui, label, cur == code).clicked() {
                            actions.push(Action::StyleRelation(rid.clone(), "arrow-end-class".into(), code.into()));
                            ui.close_menu();
                        }
                    }
                });
                if crate::interface::menu_item(ui, Some('\u{e14b}'), "反转方向", None, true).clicked() {
                    actions.push(Action::FlipRelation(rid.clone())); ui.close_menu();
                }
                if crate::interface::menu_item(ui, Some('\u{e14b}'), "重置弯曲", None, true).clicked() {
                    actions.push(Action::ResetRelationControl(rid.clone())); ui.close_menu();
                }
                crate::interface::menu_sep(ui);
                if crate::interface::menu_item_danger(ui, Some('\u{e18d}'), "删除联系线", true).clicked() {
                    actions.push(Action::DeleteRelation(rid.clone())); self.selected_rel = None; ui.close_menu();
                }
            } else {
                if crate::interface::menu_item(ui, Some('\u{e140}'), "添加自由主题", None, true).clicked() {
                    actions.push(Action::Float(self.menu.1.x,self.menu.1.y)); ui.close_menu();
                }
                if crate::interface::menu_item(ui, Some('\u{e256}'), "适应画布", None, true).clicked() {
                    self.fit(); ui.close_menu();
                }
            }
        });
        if let Some((a, b)) = self.marquee {
            let r = Rect::from_two_pos(a, b);
            p.rect(r, 2., Color::from_rgba_unmultiplied(217, 70, 78, 28), Stroke::new(1.2_f32, FOCUS), egui::StrokeKind::Inside);
        }
        if response.drag_stopped() || !ui.input(|i|i.pointer.any_down()) {self.drag=None;self.panning=false;self.marquee=None;self.rel_grab=None;}
        if !ui.input(|i|i.pointer.any_down()) {self.drag_cancelled=false;self.summary_grab=None;}

        let floating_branches=map.nodes.iter().enumerate().skip(1).filter(|(_,n)|n.parent.is_none()).map(|(i,n)|{
            let branch=map.nodes[i..n.end].iter().fold(n.rect,|bounds,child|bounds.union(child.rect));
            (n.id(),n.rect,branch)
        });
        let mut zone_links=Vec::new();
        if !relations.is_empty() {
            let mut owners=HashMap::new();
            for (i,n) in map.nodes.iter().enumerate().skip(1).filter(|(_,n)|n.parent.is_none()) {
                for child in &map.nodes[i..n.end] {owners.insert(child.id(),n.id());}
            }
            for rel in &relations {
                if let (Some(&a),Some(&b))=(owners.get(rel.ends[0]),owners.get(rel.ends[1])) {
                    zone_links.push((a.to_owned(),b.to_owned(),rel.bounds(&p)));
                }
            }
        }
        crate::editor::zones::paint(&p,sheet,view.origin,view.z,floating_branches,zone_links);
        for boundary in &map.boundaries { boundary.paint(&p,view); }
        draw_edges(&p,map,view);
        draw_summaries(&p,map,view,selected_ids);
        for rel in &relations {
            rel.paint(&p, view, paper);
            if self.selected_rel.as_deref() == Some(rel.id) {
                let spts = rel.points.map(|pt| view.screen(pt));
                let handle_stroke = Stroke::new(1_f32, FOCUS);
                p.line_segment([spts[0], spts[1]], handle_stroke);
                p.line_segment([spts[3], spts[2]], handle_stroke);
                for cp in [spts[1], spts[2]] {
                    p.circle(cp, 5. * view.z.max(1.), Color::WHITE, Stroke::new(1.5_f32, FOCUS));
                }
            }
        }
        for (i,n) in map.nodes.iter().enumerate() {
            if !view.rect(n.rect.expand(22.)).intersects(p.clip_rect()) {continue;}
            let editing = edit.is_some() && n.id()==selected;
            let near = hover_pt.is_some_and(|pt|n.rect.expand(20.).contains(pt));
            let tex = n.image.as_ref().and_then(|im|self.images.visible(ui.ctx(),doc,&im.member));
            let dimmed = self.highlight_ids.as_ref().is_some_and(|set| !set.is_empty() && !set.contains(n.id()));
            draw_topic(&p, n, view, selected_ids.iter().any(|id| id == n.id()), target==Some(i)||asset_target==Some(i), near, editing, tex, Some((sheet,doc)), dimmed, dark_paper);
        }
        let unit=view.z.max(1.);
        let cyan=FOCUS;
        for r in summary_outlines {
            p.rect_stroke(r,2.*unit,Stroke::new(2.*unit,cyan),egui::StrokeKind::Middle);
            for pos in [r.center_top(),r.center_bottom()] {
                p.rect(Rect::from_center_size(pos,Vec2::splat(5.*unit)),0.,cyan,Stroke::new(unit,Color::WHITE),egui::StrokeKind::Outside);
            }
        }
        for (r,child) in add_buttons {
            let c = r.center(); let radius=r.width()/2.; let arm=radius*0.5;
            let btn=ui.interact(r,response.id.with(("add-topic",selected,child)),egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if child {"添加子主题"} else {"添加同级主题"});
            let hovered=btn.hovered();
            if btn.clicked() { actions.push(if child {Action::Child(selected.into())} else {Action::Sibling(selected.into())}); }
            p.circle_filled(c,radius,if hovered {Color::from_rgb(43,126,218)} else {Color::from_rgb(71,158,237)});
            let line=Stroke::new(radius*0.15,Color::WHITE);
            for axis in [vec2(arm,0.),vec2(0.,arm)] {p.line_segment([c-axis,c+axis],line);}
        }
        if let Some((j,after))=insertion {
            let r=view.rect(map.nodes[j].rect);
            let y=if after {r.bottom()+3.} else {r.top()-3.};
            let ink=Color::from_rgb(43,104,191);
            p.line_segment([pos2(r.left(),y),pos2(r.right(),y)],Stroke::new(2_f32,ink));
            p.circle_filled(pos2(r.left(),y),3.,ink);
        }
        if let Some(buffer) = edit.as_mut() {
            if let Some(n) = map.index_of(selected).map(|i| &map.nodes[i]) {
                let id = response.id.with(("edit",selected));
                let fresh = self.editing != Some(id);
                if fresh {
                    self.editing = Some(id);
                    ui.memory_mut(|m| m.request_focus(id));
                    let end = egui::text::CCursor::new(buffer.chars().count());
                    let start = if !self.typed_replacement && *buffer == n.raw_title {
                        egui::text::CCursor::new(0)
                    } else { end };
                    let mut state = egui::text_edit::TextEditState::default();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(start,end)));
                    state.store(ui.ctx(),id);
                    self.typed_replacement = false;
                }
                // Opening an inserted topic can deliver the same Enter/Tab that created it.
                // Explicitly match modifiers: consume_key(NONE, Enter) also matches Shift.
                let mut finish = None;
                ui.input_mut(|i| i.events.retain(|e| {
                    let egui::Event::Key {key, pressed:true, modifiers, ..} = e else { return true; };
                    match (*key, *modifiers) {
                        (egui::Key::Enter | egui::Key::Tab, egui::Modifiers::NONE) => {
                            if !fresh { finish = Some(true); } false
                        }
                        (egui::Key::Enter, egui::Modifiers::SHIFT) if fresh => false,
                        (egui::Key::Escape, egui::Modifiers::NONE) => {finish = Some(false); false}
                        _ => true,
                    }
                }));
                let topic_rect = view.rect(n.rect);
                let content = topic_rect.shrink2(n.pad*view.z);
                let mut r = n.image.as_ref().map_or(content, |im|im.split(content,view.z).1);
                let height=n.galley(&p,view.z).size().y;
                let top=r.center().y-(height+metadata_size(&p,n,view.z).y)*0.5;
                r.min.y=top; r.max.y=top+height;
                let width = (r.width()+12.).max(140.).min(area.width());
                let center=pos2(r.center().x.clamp(area.left()+width*0.5,(area.right()-width*0.5).max(area.left()+width*0.5)), r.center().y.clamp(area.top(),area.bottom()));
                let edit_size=vec2(width,(height+6.).max(28.));
                let (edit_bg, edit_fg) = if n.fill.a() > 200 {
                    (n.fill, n.fg)
                } else if dark_paper {
                    (Color::from_rgb(36, 40, 50), Color::from_rgb(242, 245, 250))
                } else {
                    (Color::WHITE, INK)
                };
                let mut child=ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(center,edit_size)).layout(egui::Layout::top_down(egui::Align::Center)));
                child.set_clip_rect(area.intersect(ui.clip_rect()));
                {
                    let v = child.visuals_mut();
                    v.extreme_bg_color = edit_bg;
                    v.override_text_color = Some(edit_fg);
                    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, FOCUS);
                }
                let editor = egui::TextEdit::multiline(buffer).id(id).desired_rows(1).lock_focus(true)
                    .background_color(edit_bg).text_color(edit_fg)
                    .horizontal_align(n.align).vertical_align(egui::Align::Center).min_size(edit_size)
                    .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT,egui::Key::Enter))
                    .font(FontId::proportional((n.font*view.z).max(13.))).desired_width(width);
                let out=editor.show(&mut child);
                if !self.title_composing {
                    if let Some(as_copy) = self.save_after_edit.take() {
                        finish = Some(true);
                        actions.insert(0, Action::Save(as_copy));
                    }
                }
                if let Some(commit) = finish.or_else(|| (!fresh && !out.response.has_focus()).then_some(true)) {
                    actions.insert(0,if commit {Action::Commit(selected.into(),buffer.clone())} else {Action::Cancel});
                    self.release_title_focus(ui.ctx());
                }
            } else {actions.insert(0,Action::Cancel);self.release_title_focus(ui.ctx());}
        } else {
            self.release_title_focus(ui.ctx());
            if !ui.ctx().wants_keyboard_input() && !response.context_menu_opened() {
                if let Some(n) = map.index_of(selected).map(|i| &map.nodes[i]) {
                    let rect = view.rect(n.rect).intersect(area);
                    if rect.is_positive() {
                        ui.output_mut(|o| {o.ime.get_or_insert(egui::output::IMEOutput {rect, cursor_rect: rect});});
                    }
                }
            }
        }
        for (j, r) in saved_rects {
            map.nodes[j].rect = r;
        }
        self.layout_cache = Some(cached);
        actions
    }
}

fn draw_edges(p:&Painter,map:&Map,v:View) {
    for parent in &map.nodes {
        if parent.kids.is_empty() { continue; }
        let s = Stroke::new((parent.line.width.max(2.0)) * v.z, parent.accent);
        match parent.structure {
            LayoutKind::TimelineHorizontal => {
                let start = v.screen(pos2(parent.rect.right(), parent.rect.center().y));
                let last_x = parent.kids.iter().map(|&k| map.nodes[k].rect.center().x).fold(parent.rect.right(), f32::max);
                let end = v.screen(pos2(last_x + 12., parent.rect.center().y));
                p.line_segment([start, end], s);
            }
            LayoutKind::TimelineVertical => {
                let start = v.screen(pos2(parent.rect.center().x, parent.rect.bottom()));
                let last_y = parent.kids.iter().map(|&k| map.nodes[k].rect.center().y).fold(parent.rect.bottom(), f32::max);
                let end = v.screen(pos2(parent.rect.center().x, last_y + 12.));
                p.line_segment([start, end], s);
            }
            LayoutKind::FishboneLeft | LayoutKind::FishboneRight => {
                let dir = if parent.structure == LayoutKind::FishboneLeft { 1. } else { -1. };
                let sx = if dir > 0. { parent.rect.right() } else { parent.rect.left() };
                let start = v.screen(pos2(sx, parent.rect.center().y));
                let tail_x = if dir > 0. {
                    parent.kids.iter().map(|&k| map.nodes[k].rect.center().x).fold(sx, f32::max) + 20.
                } else {
                    parent.kids.iter().map(|&k| map.nodes[k].rect.center().x).fold(sx, f32::min) - 20.
                };
                p.line_segment([start, v.screen(pos2(tail_x, parent.rect.center().y))], s);
            }
            LayoutKind::BraceRight => {
                let top = parent.kids.iter().map(|&k| map.nodes[k].rect.top()).fold(f32::INFINITY, f32::min);
                let bot = parent.kids.iter().map(|&k| map.nodes[k].rect.bottom()).fold(f32::NEG_INFINITY, f32::max);
                let min_left = parent.kids.iter().map(|&k| map.nodes[k].rect.left()).fold(f32::INFINITY, f32::min);
                let mid_x = (parent.rect.right() + min_left) * 0.5;
                let mid_y = parent.rect.center().y;
                let pts = [
                    pos2(min_left - 6., top),
                    pos2(mid_x, top + 6.),
                    pos2(mid_x, mid_y - 4.),
                    pos2(parent.rect.right(), mid_y),
                    pos2(mid_x, mid_y + 4.),
                    pos2(mid_x, bot - 6.),
                    pos2(min_left - 6., bot),
                ];
                p.add(egui::Shape::line(pts.map(|pt| v.screen(pt)).to_vec(), s));
            }
            _ => {}
        }
    }

    for n in &map.nodes {
        if n.summary || n.callout { continue; }
        let Some(parent)=n.parent.map(|i|&map.nodes[i]) else {continue;};
        let stroke = Stroke::new(n.line.width*v.z, n.line.color);
        if stroke.is_empty() || n.line_pattern=="none" {continue;}
        match parent.structure {
            LayoutKind::OrgDown | LayoutKind::OrgUp => {
                let dir = if parent.structure == LayoutKind::OrgDown { 1. } else { -1. };
                let a = v.screen(pos2(parent.rect.center().x, parent.rect.center().y + dir * parent.rect.height() * 0.5));
                let b = v.screen(pos2(n.rect.center().x, n.rect.center().y - dir * n.rect.height() * 0.5));
                let my = (a.y + b.y) * 0.5;
                patterned_line(p, vec![a, pos2(a.x, my), pos2(b.x, my), b], stroke, &n.line_pattern, v.z);
                continue;
            }
            LayoutKind::TreeRight | LayoutKind::TreeLeft => {
                let dir = if parent.structure == LayoutKind::TreeRight { 1. } else { -1. };
                let trunk_x = if dir > 0. { parent.rect.left() + 14. } else { parent.rect.right() - 14. };
                let child_x = if dir > 0. { n.rect.left() } else { n.rect.right() };
                let a = v.screen(pos2(trunk_x, parent.rect.bottom()));
                let corner = v.screen(pos2(trunk_x, n.rect.center().y));
                let b = v.screen(pos2(child_x, n.rect.center().y));
                patterned_line(p, vec![a, corner, b], stroke, &n.line_pattern, v.z);
                continue;
            }
            LayoutKind::TimelineHorizontal => {
                let spine_pt = v.screen(pos2(n.rect.center().x, parent.rect.center().y));
                let cy = if n.rect.center().y < parent.rect.center().y { n.rect.bottom() } else { n.rect.top() };
                p.line_segment([spine_pt, v.screen(pos2(n.rect.center().x, cy))], stroke);
                p.circle_filled(spine_pt, 4. * v.z, parent.accent);
                continue;
            }
            LayoutKind::TimelineVertical => {
                let spine_pt = v.screen(pos2(parent.rect.center().x, n.rect.center().y));
                let cx = if n.rect.center().x > parent.rect.center().x { n.rect.left() } else { n.rect.right() };
                p.line_segment([spine_pt, v.screen(pos2(cx, n.rect.center().y))], stroke);
                p.circle_filled(spine_pt, 4. * v.z, parent.accent);
                continue;
            }
            LayoutKind::FishboneLeft | LayoutKind::FishboneRight => {
                let dir = if parent.structure == LayoutKind::FishboneLeft { 1. } else { -1. };
                let sx = n.rect.center().x - dir * 18.;
                let spine_pt = v.screen(pos2(sx, parent.rect.center().y));
                let cy = if n.rect.center().y < parent.rect.center().y { n.rect.bottom() } else { n.rect.top() };
                p.line_segment([spine_pt, v.screen(pos2(n.rect.center().x, cy))], stroke);
                continue;
            }
            LayoutKind::BraceRight => continue,
            _ => {}
        }
        let side=if n.rect.center().x >= parent.rect.center().x {1.} else {-1.};
        let parent_edge=parent.rect.center().x+parent.rect.width()*0.5*side;
        let classic_curve=n.classic && parent.depth==0 && n.line_class.is_empty();
        let a=v.screen(pos2(if classic_curve {parent.rect.center().x+parent.rect.width()*0.25*side} else {parent_edge},parent.anchor_y()));
        let b=v.screen(pos2(n.rect.center().x-n.rect.width()*0.5*side,n.anchor_y()));
        let dx=(b.x-a.x).abs()*0.52;
        let pts=if classic_curve {[a,a,b-vec2(dx*1.35*side,0.),b]} else {[a,a+vec2(dx*side,0.),b-vec2(dx*side,0.),b]};
        if !Rect::from_points(&pts).expand(3.).intersects(p.clip_rect()) {continue;}
        let curve=egui::epaint::CubicBezierShape::from_points_stroke(pts,false,Color::TRANSPARENT,stroke);
        let tapered = map.tapered && parent.depth == 0 && n.line_class.is_empty();
        let hand_drawn = map.hand_drawn;
        if tapered || hand_drawn {
            // Both styles are shaped in map units: sampling the screen-space curve made the
            // ribbon and the wobble change shape on every zoom level.
            let (aw, bw) = (v.world(a), v.world(b));
            let wdx = (bw.x - aw.x).abs() * 0.52;
            let wctrl = if classic_curve {
                [aw, aw, bw - vec2(wdx * 1.35 * side, 0.), bw]
            } else {
                [aw, aw + vec2(wdx * side, 0.), bw - vec2(wdx * side, 0.), bw]
            };
            // `stroke.width` is already `v.z`-scaled for painting; the brushes place their own
            // geometry through `v`, so they take the width the sheet asks for and multiply once.
            if tapered {
                tapered_branch(p, &v, wctrl, stroke.color, n.line.width);
            } else {
                for (path, ink_width, alpha) in sketch_passes(&v, wctrl, &n.id, n.line.width) {
                    p.add(egui::Shape::line(path, Stroke::new(ink_width, stroke.color.gamma_multiply(alpha))));
                }
            }
        } else {
            match n.line_class.as_str() {
                "straight" => patterned_line(p,vec![a,b],stroke,&n.line_pattern,v.z),
                "elbow" => {let x=(a.x+b.x)*0.5; patterned_line(p,vec![a,pos2(x,a.y),pos2(x,b.y),b],stroke,&n.line_pattern,v.z);},
                "bracket" => {let x=branch_rail(a.x,b.x,side,v.z); patterned_line(p,vec![a,pos2(x,a.y),pos2(x,b.y),b],stroke,&n.line_pattern,v.z);},
                "roundedElbow" => rounded_elbow(p,a,b,stroke,&n.line_pattern,v.z),
                "" if n.classic && parent.depth>0 => rounded_elbow(p,a,b,stroke,&n.line_pattern,v.z),
                _ if !matches!(n.line_pattern.as_str(),"solid"|"") => patterned_line(p,curve.flatten(Some(0.5)),stroke,&n.line_pattern,v.z),
                _ => {p.add(curve);},
            }
        }
        draw_endpoint(p,b,side,&n.endpoint,stroke,v.z);
    }
}

// Space left between topics that had to be pushed apart.
const TOPIC_GAP: f32 = 10.0;

// Slides a rect away from everything it collides with, on the side it already leans to, so a
// topic flicked upwards settles above its neighbour instead of jumping below the whole map.
fn settle_rect(mut rect: Rect, occupied: &[Rect], gap: f32) -> Rect {
    for _ in 0..64 {
        let Some(hit) = occupied.iter().copied().find(|r| r.intersects(rect)) else { break };
        let push = (hit.height() + rect.height()) * 0.5 + gap;
        let dy = if rect.center().y < hit.center().y { -push } else { push };
        rect = rect.translate(vec2(0., dy));
    }
    rect
}

// The bracket keeps its upright right next to the parent, so siblings line up into one rail.
fn branch_rail(a_x:f32,b_x:f32,side:f32,z:f32) -> f32 {
    let span=(b_x-a_x).abs();
    a_x+side*(16.*z).min(span*0.5)
}

fn bezier_at(ctrl:[Pos2;4],t:f32) -> Pos2 {
    let u=1.-t;
    let w=[u*u*u,3.*u*u*t,3.*u*t*t,t*t*t];
    let mut x=0.;
    let mut y=0.;
    for (k,p) in ctrl.iter().enumerate() {
        x+=p.x*w[k];
        y+=p.y*w[k];
    }
    pos2(x,y)
}

fn bezier_tangent(ctrl:[Pos2;4],t:f32) -> Vec2 {
    let u=1.-t;
    let d=(ctrl[1]-ctrl[0])*(3.*u*u)+(ctrl[2]-ctrl[1])*(6.*u*t)+(ctrl[3]-ctrl[2])*(3.*t*t);
    if d.length()<1e-4 {Vec2::X} else {d.normalized()}
}

// One stable phase per topic, so a branch wobbles the same way on every frame and zoom level.
fn sketch_phase(id:&str) -> f32 {
    let mut h:u32=2_166_136_261;
    for b in id.bytes() {
        h=(h^b as u32).wrapping_mul(16_777_619);
    }
    (h%628) as f32*0.01
}

// Three incommensurate waves faded out at both ends: the line reads as drawn by hand but still
// leaves and arrives exactly on the parent and child baselines. `slide` offsets the whole stroke
// along its normal so several passes can overlap into uneven ink.
fn sketch_branch(v:&View,ctrl:[Pos2;4],phase:f32,amp:f32,slide:f32) -> Vec<Pos2> {
    let steps=40;
    (0..=steps).map(|i| {
        let t=i as f32/steps as f32;
        let norm=bezier_tangent(ctrl,t).rot90();
        let wave=(t*5.1+phase).sin()*0.5+(t*9.7+phase*1.3).sin()*0.32+(t*17.3+phase*2.1).sin()*0.18;
        // `sin(pi)` is a hair below zero in f32; clamp before the root so the last point stays real.
        let ends=(t*std::f32::consts::PI).sin().max(0.).sqrt();
        v.screen(bezier_at(ctrl,t)+norm*((wave*amp+slide)*ends))
    }).collect()
}

// Three passes over the same curve, each a little off and a little thinner or fainter: a quick
// pen stroke is never one clean line.
// `width` is the sheet's line width in map units: the wobble rides through `v` with the rest of
// the drawing, while the pen widths below are screen pixels and are scaled exactly once.
fn sketch_passes(v:&View,ctrl:[Pos2;4],id:&str,width:f32) -> Vec<(Vec<Pos2>,f32,f32)> {
    let phase=sketch_phase(id);
    let pen=width*v.z;
    let amp=(width*1.7).clamp(1.4,3.4);
    vec![
        (sketch_branch(v,ctrl,phase,amp,-0.7*width),(pen*0.55).max(0.6),0.55),
        (sketch_branch(v,ctrl,phase+1.1,amp*0.8,0.15*width),pen.max(0.8),1.0),
        (sketch_branch(v,ctrl,phase+2.6,amp*1.15,0.75*width),(pen*0.4).max(0.45),0.40),
    ]
}

// A tapered branch is a filled ribbon. epaint only fills convex outlines, so the band is emitted
// as a triangle strip rather than one outline that would fold over its own bend.
// `width` arrives in map units like `sketch_passes`; the ribbon is built in map units too, so
// the only zoom factor applied is the one `v` adds.
fn tapered_branch(p:&Painter,v:&View,ctrl:[Pos2;4],color:Color,width:f32) {
    let steps=48;
    // A tapered branch reads as a wedge only when the parent end is clearly fatter than the
    // ordinary line, and the child end almost vanishes.
    let root=(width*1.9).max(2.6);
    let tip=(width*0.14).max(0.22);
    let mut mesh=egui::Mesh::default();
    for i in 0..=steps {
        let t=i as f32/steps as f32;
        let pt=bezier_at(ctrl,t);
        let norm=bezier_tangent(ctrl,t).rot90();
        let hw=tip+(root-tip)*(1.-t).powf(1.4);
        mesh.colored_vertex(v.screen(pt+norm*hw),color);
        mesh.colored_vertex(v.screen(pt-norm*hw),color);
    }
    for i in 0..steps as u32 {
        let k=i*2;
        mesh.add_triangle(k,k+1,k+2);
        mesh.add_triangle(k+1,k+3,k+2);
    }
    p.add(egui::Shape::mesh(mesh));
}

fn draw_endpoint(p:&Painter,b:Pos2,side:f32,endpoint:&str,stroke:Stroke,z:f32) {
    let s = if side < 0. { -1.0_f32 } else { 1.0 };
    match endpoint.rsplit('.').next().unwrap_or("") {
        "triangle" => {let back=b-vec2(8.*z*s,0.);p.add(egui::Shape::convex_polygon(vec![b,back+vec2(0.,4.*z),back-vec2(0.,4.*z)],stroke.color,Stroke::NONE));}
        "dot" => {p.circle_filled(b-vec2(3.*z*s,0.),3.*z,stroke.color);}
        "square" => {let q=3.6*z;p.rect_filled(Rect::from_center_size(b-vec2(q*s,0.),vec2(2.*q,2.*q)),0.5*z,stroke.color);}
        "diamond" => {let q=4.2*z;let c=b-vec2(q*s,0.);p.add(egui::Shape::convex_polygon(vec![c+vec2(q,0.),c+vec2(0.,q),c-vec2(q,0.),c-vec2(0.,q)],stroke.color,Stroke::NONE));}
        "bar" => {let half=4.5*z;p.line_segment([b-vec2(0.,half),b+vec2(0.,half)],Stroke::new(stroke.width.max(1.5),stroke.color));}
        "circle" => {p.circle_stroke(b-vec2(3.4*z*s,0.),3.2*z,Stroke::new(stroke.width.max(1.4),stroke.color));}
        _ => {}
    }
}

// Siblings share the stem to the halfway rail. Only the bend into the child's baseline is rounded.
fn rounded_elbow(p:&Painter,a:Pos2,b:Pos2,stroke:Stroke,pattern:&str,z:f32) {
    let x=(a.x+b.x)*0.5;
    let radius=(10.*z).min((a.x-b.x).abs()*0.5).min((a.y-b.y).abs());
    let bend=pos2(x,b.y);
    let enter=bend+vec2(0.,radius*(a.y-b.y).signum());
    let leave=bend+vec2(radius*(b.x-a.x).signum(),0.);
    let mut points=vec![a,pos2(x,a.y),enter];
    if radius>0. {let curve=egui::epaint::CubicBezierShape::from_points_stroke([enter,enter.lerp(bend,0.5523),leave.lerp(bend,0.5523),leave],false,Color::TRANSPARENT,stroke);
        points.extend(curve.flatten(Some(0.25)).into_iter().skip(1));}
    points.push(b); patterned_line(p,points,stroke,pattern,z);
}

fn patterned_line(p:&Painter,points:Vec<Pos2>,stroke:Stroke,pattern:&str,z:f32) {
    if stroke.is_empty() || pattern=="none" {return;}
    let cycle:&[(f32,f32)]=match pattern {
        "dash" => &[(3.5,2.)],
        "longDash" => &[(9.,3.)],
        "dot" => &[(1.,2.)],
        "dashDot" => &[(7.,2.5),(1.,2.5)],
        _ => {p.add(egui::Shape::line(points,stroke));return;}
    };
    let unit=(z.max(stroke.width)).max(0.5);
    p.extend(dashed_polyline(&points,stroke,cycle,unit));
}

// Each entry of `cycle` is one (dash, gap) pair in `unit` lengths, so patterns with more
// than one dash length (dot-dash) stay a single walker.
fn dashed_polyline(points:&[Pos2],stroke:Stroke,cycle:&[(f32,f32)],unit:f32) -> Vec<egui::Shape> {
    let mut out=Vec::new();
    let mut idx=0usize;
    let mut on=true;
    let mut want=(cycle[0].0*unit).max(0.5);
    let mut run:Vec<Pos2>=Vec::new();
    for pair in points.windows(2) {
        let (a,b)=(pair[0],pair[1]);
        let delta=b-a;
        let len=delta.length();
        if len<=f32::EPSILON {continue;}
        let dir=delta/len;
        let mut t=0.0_f32;
        while t<len-1e-4 {
            let step=want.min(len-t);
            let start=a+dir*t;
            let end=a+dir*(t+step);
            if on {
                if run.is_empty() {run.push(start);}
                run.push(end);
            }
            t+=step;
            want-=step;
            if want<=1e-4 {
                if on {
                    if run.len()>=2 {out.push(egui::Shape::line(std::mem::take(&mut run),stroke));}
                    run.clear();
                    on=false;
                    want=(cycle[idx].1*unit).max(0.5);
                } else {
                    idx=(idx+1)%cycle.len();
                    on=true;
                    want=(cycle[idx].0*unit).max(0.5);
                    run.clear();
                    run.push(end);
                }
            }
        }
        if on && run.last()!=Some(&b) {run.push(b);}
    }
    if run.len()>=2 {out.push(egui::Shape::line(run,stroke));}
    out
}

// A hand-drawn border: the outline is resampled and pushed in and out along its own normal so the
// edge looks inked rather than measured.
fn sketch_outline(path:&[Pos2],z:f32,phase:f32) -> Vec<Pos2> {
    let mut out:Vec<Pos2>=Vec::new();
    let step=(11.*z).max(4.);
    for i in 0..path.len().saturating_sub(1) {
        let (a,b)=(path[i],path[i+1]);
        let len=(b-a).length();
        if len<0.01 {continue;}
        let normal=(b-a).normalized().rot90();
        let segs=((len/step).ceil() as usize).max(1);
        for k in 0..segs {
            let t=k as f32/segs as f32;
            let seed=phase+i as f32*1.7;
            let wave=(t*3.1+seed).sin()*0.55+(t*7.7+seed*1.9).sin()*0.45;
            out.push(a+(b-a)*t+normal*(wave*1.1*z));
        }
    }
    out
}

fn topic_body(p:&Painter,n:&Node,r:Rect,radius:f32,z:f32) {
    let border=Stroke::new(n.border.width*z,n.border.color);
    if n.shape=="underline" {
        p.rect_filled(r,0.,n.fill);
        patterned_line(p,vec![r.left_bottom(),r.right_bottom()],border,&n.border_pattern,z);
        return;
    }
    if n.shape=="stack" {
        let off = vec2(3., 3.) * z;
        p.rect(r.translate(off), radius, n.fill.gamma_multiply(0.85), if n.border_pattern=="none" {Stroke::NONE} else {border}, egui::StrokeKind::Inside);
        p.rect(r, radius, n.fill, if n.border_pattern=="none" {Stroke::NONE} else {border}, egui::StrokeKind::Inside);
        return;
    }
    let radius=match n.shape.as_str() {"rect"=>0.,"ellipserect"|"ellipticrectangle"=>r.height()*0.5,_=>radius};
    let sketchy = n.hand_drawn && n.border_pattern != "none";
    if !sketchy && !matches!(n.shape.as_str(),"diamond"|"hexagon"|"ellipse"|"parallelogram"|"cloud") && !matches!(n.border_pattern.as_str(),"dot"|"dash") {
        p.rect(r,radius,n.fill,if n.border_pattern=="none" {Stroke::NONE} else {border},egui::StrokeKind::Inside);
        return;
    }
    let mut path=match n.shape.as_str() {
        "diamond"=>vec![r.center_top(),r.right_center(),r.center_bottom(),r.left_center()],
        "parallelogram"=>{let skew=(r.width()*0.12).min(18.*z); vec![r.left_top()+vec2(skew,0.),r.right_top(),r.right_bottom()-vec2(skew,0.),r.left_bottom()]},
        "cloud"=>(0..48).map(|i| { let a = i as f32 * std::f32::consts::TAU / 48.; let bump = 1. + 0.08 * (a * 7.).sin().abs(); r.center() + Vec2::angled(a) * r.size() * 0.5 * bump }).collect(),
        "hexagon"=>{let d=(r.height()*0.26).min(r.width()*0.22);vec![r.left_top()+vec2(d,0.),r.right_top()-vec2(d,0.),r.right_center(),r.right_bottom()-vec2(d,0.),r.left_bottom()+vec2(d,0.),r.left_center()]},
        "ellipse"=>(0..64).map(|i|r.center()+Vec2::angled(i as f32*std::f32::consts::TAU/64.)*r.size()*0.5).collect(),
        _=>{let mut pts=Vec::new();egui::epaint::tessellator::path::rounded_rectangle(&mut pts,r,egui::epaint::CornerRadiusF32::same(radius));pts},
    };
    p.add(egui::Shape::convex_polygon(path.clone(),n.fill,Stroke::NONE));
    path.push(path[0]);
    if sketchy {
        let ink = border.width.max(1.2*z);
        let phase = sketch_phase(&n.id);
        // The wobble must not swallow the line type: a dashed or dotted border stays dashed.
        patterned_line(p,sketch_outline(&path,z,phase),Stroke::new(ink,border.color),&n.border_pattern,z);
        patterned_line(p,sketch_outline(&path,z,phase+1.7),Stroke::new(ink*0.7,border.color.gamma_multiply(0.45)),&n.border_pattern,z);
    } else {
        patterned_line(p,path,border,&n.border_pattern,z);
    }
}

pub(crate) fn paint_example_preview(p:&Painter,r:Rect,sheet:&Value) {
    let map=Map::build(p,sheet,0,0);let bounds=map.bounds();
    let z=(r.width()/bounds.width().max(1.)).min(r.height()/bounds.height().max(1.));
    let v=View{origin:r.center()-bounds.center().to_vec2()*z,z};
    let p=p.with_clip_rect(r);
    for boundary in &map.boundaries { boundary.paint(&p, v); }
    draw_edges(&p,&map,v);
    draw_summaries(&p,&map,v,&[]);
    for rel in relationship_curves(&map, sheet) { rel.paint(&p, v, Color::WHITE); }
    for n in &map.nodes{draw_topic(&p,n,v,false,false,false,false,None,None,false,false);}
}

fn draw_topic(p:&Painter,n:&Node,v:View,selected:bool,drop:bool,near:bool,editing:bool,texture:Option<&egui::TextureHandle>,marker_source:Option<(&Value,&Document)>, dimmed:bool, dark_paper:bool) {
    let r=v.rect(n.rect); let z=v.z;
    let radius=(if n.classic {8.} else if n.depth==0 {9.} else {6.})*z;
    if selected || drop || near {
        let c=if drop {rgb(0x09866a)} else if selected {FOCUS} else {tint(n.accent,0.5)};
        p.rect_stroke(r.expand(if drop {4.} else {2.}),if n.classic {4.*z} else {radius+2.},Stroke::new(if drop {2.5_f32} else if n.classic {2.} else {1.4},c),egui::StrokeKind::Outside);
    }
    topic_body(p,n,r,radius,z);
    if dimmed {
        p.rect_filled(r, radius, Color::from_rgba_unmultiplied(255, 255, 255, 185));
    }
    if n.callout {
        let tail = vec![
            r.left_bottom() + vec2(6.*z, -1.*z),
            r.left_bottom() + vec2(-6.*z, 9.*z),
            r.left_bottom() + vec2(15.*z, -1.*z),
        ];
        p.add(egui::Shape::convex_polygon(tail, n.fill, Stroke::new(n.border.width*z, n.border.color)));
    }
    let mut content=r.shrink2(n.pad*z);
    if let Some(im)=&n.image {
        let (slot,text)=im.split(content,z);content=text;
        if let Some(tex)=texture {
            let sz=tex.size_vec2();let scale=(slot.width()/sz.x).min(slot.height()/sz.y);
            p.image(tex.id(),Rect::from_center_size(slot.center(),sz*scale),Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color::WHITE);
        } else {
            p.rect_stroke(slot,2.*z,Stroke::new(z,n.fg.gamma_multiply(0.25)),egui::StrokeKind::Inside);
        }
    }
    if !editing {
        let fg=n.fg;
        let galley=n.galley(p,z);
        let meta=metadata_size(p,n,z);
        let top=content.center().y-(galley.size().y+meta.y)*0.5;
        let ink=if galley.mesh_bounds.is_positive(){galley.mesh_bounds}else{galley.rect};
        let x=match n.align {egui::Align::Min=>content.left()-ink.left(),egui::Align::Max=>content.right()-ink.right(),egui::Align::Center=>content.center().x-ink.center().x};
        let title_y=top+galley.size().y*0.5-ink.center().y;
        let meta_y=top+galley.size().y+4.*z;
        // egui 0.31 has no font-weight axis; embolden the same glyphs to retain CJK fallback.
        if n.bold {p.galley(pos2(x+n.font*z*0.035,title_y),galley.clone(),fg);}
        p.galley(pos2(x,title_y),galley,fg);
        if meta.y>0. {
            let mut x=content.center().x-meta.x*0.5;
            let mut icons=0.;
            for id in n.markers.iter().map(String::as_str) {
                let rect=Rect::from_min_size(pos2(x,meta_y),Vec2::splat(14.*z));
                if let Some((sheet,doc))=marker_source {crate::editor::marker_sidebar::paint_document_marker(p,rect,id,sheet,doc);}
                else {crate::editor::marker_sidebar::paint_marker(p,rect,id);}
                x+=17.*z;icons+=17.*z;
            }
            if n.note {
                let o=pos2(x+1.*z,meta_y+1.*z);
                let q=|x,y|o+vec2(x,y)*z;
                let s=Stroke::new(z.max(0.5),fg);
                p.add(egui::Shape::line(vec![q(0.,0.),q(6.,0.),q(9.,3.),q(9.,11.),q(0.,11.),q(0.,0.)],s));
                p.line_segment([q(2.,5.),q(7.,5.)],s); p.line_segment([q(2.,8.),q(6.,8.)],s);
                x+=16.*z;icons+=16.*z;
            }
            if !n.href.is_empty() {
                let c = pos2(x + 7.*z, meta_y + 7.*z);
                p.text(c, egui::Align2::CENTER_CENTER, '\u{e105}', FontId::new(12.*z, egui::FontFamily::Name("lucide".into())), fg);
                x += 16.*z; icons += 16.*z;
            }
            if n.has_attachment {
                let c = pos2(x + 7.*z, meta_y + 7.*z);
                p.text(c, egui::Align2::CENTER_CENTER, '\u{e131}', FontId::new(12.*z, egui::FontFamily::Name("lucide".into())), fg);
                x += 16.*z; icons += 16.*z;
            }
            if let Some(eq) = &n.equation {
                let g = p.layout_no_wrap(eq.clone(), FontId::proportional(11.*z), fg);
                let pill_r = Rect::from_min_size(pos2(x, meta_y), g.size() + vec2(8.*z, 2.*z));
                p.rect_filled(pill_r, 3.*z, fg.gamma_multiply(0.12));
                p.galley(pill_r.min + vec2(4.*z, 1.*z), g, fg);
                x += pill_r.width() + 4.*z;
                icons += pill_r.width() + 4.*z;
            }
            if !n.labels.is_empty() {
                let label=p.layout(n.labels.clone(),FontId::proportional(11.*z),fg,(n.wrap*z-icons).max(20.*z));
                let center=pos2(x+label.size().x*0.5,meta_y+(meta.y-5.*z)*0.5);
                let ink=if label.mesh_bounds.is_positive(){label.mesh_bounds}else{label.rect};
                p.galley(center-ink.center().to_vec2(),label,fg);
            }
        }
    }
    if n.can_fold() && (n.folded() || ((near || selected) && !(selected && n.depth==0))) {
        let c=v.screen(n.badge());
        let badge_bg = if dark_paper { Color::from_rgb(34, 38, 46) } else { Color::WHITE };
        let luma = 0.299 * n.accent.r() as f32 + 0.587 * n.accent.g() as f32 + 0.114 * n.accent.b() as f32;
        let badge_fg = if dark_paper && luma < 110.0 { Color::from_rgb(196, 204, 218) } else { n.accent };
        let s=Stroke::new((1.2*z).max(0.65),badge_fg);
        p.circle(c,6.7*z,badge_bg,s); p.line_segment([c-vec2(3.*z,0.),c+vec2(3.*z,0.)],s);
        if n.folded() {p.line_segment([c-vec2(0.,3.*z),c+vec2(0.,3.*z)],s);}
    }
}

fn draw_rel_arrow(p: &Painter, tip: Pos2, dir: Vec2, kind: &str, stroke: Stroke, z: f32) {
    if dir.length_sq() < 1e-6 || kind == "none" {
        return;
    }
    let dir = dir.normalized();
    let back = tip - dir * 8.0 * z;
    let wing = dir.rot90() * 3.8 * z;
    match kind {
        "triangle" => {
            p.add(egui::Shape::convex_polygon(vec![tip, back + wing, back - wing], stroke.color, Stroke::NONE));
        }
        "dot" => {
            p.circle_filled(tip - dir * 4.0 * z, 3.6 * z, stroke.color);
        }
        "diamond" => {
            let mid = tip - dir * 5.0 * z;
            let tail = tip - dir * 10.0 * z;
            p.add(egui::Shape::convex_polygon(vec![tip, mid + wing, tail, mid - wing], stroke.color, Stroke::NONE));
        }
        _ => {
            p.add(egui::Shape::line(vec![back + wing, tip, back - wing], stroke));
        }
    }
}

struct Relation<'a> {
    id:&'a str, ends:[&'a str;2], base:[Pos2;2], points:[Pos2;4], title:&'a str, stroke:Stroke,
    line_class: String, line_pattern: String, begin_arrow: String, end_arrow: String,
    text: Color, font:f32
}
impl Relation<'_> {
    fn curve(&self) -> egui::epaint::CubicBezierShape {egui::epaint::CubicBezierShape::from_points_stroke(self.points,false,Color::TRANSPARENT,Stroke::NONE)}
    fn polyline(&self) -> Vec<Pos2> {
        match self.line_class.as_str() {
            "straight" => vec![self.points[0], self.points[3]],
            "elbow" => {
                let mx = (self.points[1].x + self.points[2].x) * 0.5;
                vec![self.points[0], pos2(mx, self.points[0].y), pos2(mx, self.points[3].y), self.points[3]]
            }
            _ => self.curve().flatten(Some(0.6)),
        }
    }
    fn midpoint(&self) -> Pos2 {
        match self.line_class.as_str() {
            "straight" => self.points[0].lerp(self.points[3], 0.5),
            "elbow" => {
                let mx = (self.points[1].x + self.points[2].x) * 0.5;
                pos2(mx, (self.points[0].y + self.points[3].y) * 0.5)
            }
            _ => self.curve().sample(0.5),
        }
    }
    fn bounds(&self,p:&Painter) -> Rect {
        let mut r=Rect::from_points(&self.polyline());
        if !self.title.is_empty() {let g=p.layout(self.title.into(),FontId::proportional(self.font),self.text,180.);r=r.union(Rect::from_center_size(self.midpoint(),g.size()+Vec2::splat(8.)));} r
    }
    fn paint(&self, p: &Painter, v: View, paper: Color) {
        let z=v.z; let color=self.stroke.color;
        let line: Vec<Pos2> = self.polyline().into_iter().map(|pt| v.screen(pt)).collect();
        if line.len() < 2 || !Rect::from_points(&line).expand(100.*z).intersects(p.clip_rect()) {return;}
        let stroke=Stroke::new(self.stroke.width*z,color);
        patterned_line(p, line.clone(), stroke, &self.line_pattern, z);
        draw_rel_arrow(p, line[0], line[0] - line[1], &self.begin_arrow, stroke, z);
        let last = line.len() - 1;
        draw_rel_arrow(p, line[last], line[last] - line[last - 1], &self.end_arrow, stroke, z);
        if !self.title.is_empty() {
            let g=p.layout(self.title.into(),FontId::proportional(self.font*z),self.text,180.*z);
            let r=Rect::from_center_size(v.screen(self.midpoint()),g.size());p.rect_filled(r.expand(3.*z),2.*z,paper);p.galley(r.min,g,self.text);
        }
    }
}
fn relationship_curves<'a>(map:&Map,sheet:&'a Value) -> Vec<Relation<'a>> {
    let Some(rels)=sheet["relationships"].as_array().filter(|a|!a.is_empty()) else {return vec![];};
    rels.iter().filter_map(|rel| {
        let a=map.index_of(field(rel,"end1Id")).map(|i|map.nodes[i].rect)?;
        let target=map.index_of(field(rel,"end2Id")).map(|i|&map.nodes[i])?;
        let b=target.rect;
        let d=b.center()-a.center();
        let bend=(d.length()*0.20).clamp(36.,140.);
        let normal=if d.length_sq()>1. { let v=d.normalized().rot90(); if v.y>0. {-v} else {v} } else {vec2(0.,-1.)};
        let base_c1 = a.center()+d*0.28+normal*bend;
        let base_c2 = b.center()-d*0.28+normal*bend;
        let (mut c1, mut c2) = (base_c1, base_c2);
        if a==b {c1=a.left_top()-vec2(36.,48.); c2=a.right_top()+vec2(36.,-48.);}
        if let Some(cp0) = rel["controlPoints"]["0"].as_object() {
            if let (Some(dx), Some(dy)) = (cp0.get("x").and_then(Value::as_f64), cp0.get("y").and_then(Value::as_f64)) {
                c1 = base_c1 + vec2(dx as f32, dy as f32);
            }
        }
        if let Some(cp1) = rel["controlPoints"]["1"].as_object() {
            if let (Some(dx), Some(dy)) = (cp1.get("x").and_then(Value::as_f64), cp1.get("y").and_then(Value::as_f64)) {
                c2 = base_c2 + vec2(dx as f32, dy as f32);
            }
        }
        let rim=|r:Rect, toward:Pos2| {let v=toward-r.center(); r.center()+v/(v.x.abs()/(r.width()*0.5)).max(v.y.abs()/(r.height()*0.5)).max(0.0001)};
        let style = Style::new(&sheet["theme"],"relationship",rel);
        let mut stroke = style.stroke("line-color","line-width",Stroke::new(1.4_f32,rgb(0x7d738c)));
        if sheet["relationshipAutoColor"]=="follow-target-topic" {stroke.color=if target.fill.a()>=128 {target.fill} else {target.line.color};}
        let line_class = match style.text("line-class").rsplit('.').next().unwrap_or("") {
            "straight" => "straight",
            "elbow" | "roundedElbow" => "elbow",
            _ => "curve",
        }.to_owned();
        let line_pattern = match style.text("line-pattern") {
            "" => "dash",
            other => other,
        }.to_owned();
        let begin_arrow = match style.text("arrow-begin-class").rsplit('.').next().unwrap_or("") {
            "" => "none",
            other => other,
        }.to_owned();
        let end_arrow = match style.text("arrow-end-class").rsplit('.').next().unwrap_or("") {
            "" => "arrow",
            other => other,
        }.to_owned();
        let (p0, p3) = if line_class == "straight" {
            (rim(a, b.center()), rim(b, a.center()))
        } else {
            (rim(a, c1), rim(b, c2))
        };
        Some(Relation{id:field(rel,"id"), ends:[field(rel,"end1Id"),field(rel,"end2Id")], base:[base_c1,base_c2], points:[p0,c1,c2,p3],title:field(rel,"title"),stroke,
            line_class, line_pattern, begin_arrow, end_arrow,
            text:style.color("fo:color").unwrap_or(if map.dark_paper { rgb(0xe8ebf0) } else { stroke.color }),
            font:style.length("fo:font-size").unwrap_or(12.).clamp(4.,160.)})
    }).collect()
}

pub(crate) struct ExportNode {
    pub rect: Rect,
    pub title: String,
    pub wrapped_lines: Vec<String>,
    pub shape: String,
    pub fill: Color,
    pub border: Stroke,
    pub border_pattern: String,
    pub fg: Color,
    pub font: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub align: egui::Align,
    pub pad: Vec2,
    pub font_family: String,
    pub cjk_font: String,
    pub classic: bool,
    pub depth: usize,
    pub callout: bool,
    pub image_member: Option<String>,
    pub image_slot: Option<Rect>,
    pub labels: String,
    pub equation: Option<String>,
}

pub(crate) struct ExportEdge {
    pub from: Pos2,
    pub to: Pos2,
    pub c1: Pos2,
    pub c2: Pos2,
    pub stroke: Stroke,
    pub class: String,
    pub pattern: String,
    pub endpoint: String,
}

pub(crate) struct ExportBoundary {
    pub rect: Rect,
    pub title: String,
    pub fill: Color,
    pub stroke: Stroke,
    pub text: Color,
    pub font: f32,
    pub shape: String,
    pub dashed: bool,
}

pub(crate) struct ExportRelation {
    pub points: [Pos2; 4],
    pub title: String,
    pub stroke: Stroke,
    pub line_class: String,
    pub line_pattern: String,
    pub begin_arrow: String,
    pub end_arrow: String,
    pub text: Color,
    pub font: f32,
}

pub(crate) struct ExportScene {
    pub bounds: Rect,
    pub paper: Color,
    pub nodes: Vec<ExportNode>,
    pub edges: Vec<ExportEdge>,
    pub boundaries: Vec<ExportBoundary>,
    pub summaries: Vec<([Pos2; 7], Pos2, Stroke)>,
    pub relations: Vec<ExportRelation>,
}

pub(crate) fn export_scene(ctx: &egui::Context, sheet: &Value, layout: usize, palette: usize) -> ExportScene {
    let p = ctx.debug_painter();
    let paper = Style::new(&sheet["theme"], "map", sheet).color("svg:fill").unwrap_or(Color::WHITE);
    let map = Map::build(&p, sheet, layout, palette);
    let boundaries = &map.boundaries;
    let relations = relationship_curves(&map, sheet);
    let mut bounds = map.bounds();
    for b in boundaries { bounds = bounds.union(b.rect); }
    for rel in &relations { bounds = bounds.union(rel.bounds(&p)); }
    if !bounds.is_positive() {
        bounds = Rect::from_center_size(Pos2::ZERO, vec2(400., 240.));
    }
    bounds = bounds.expand(24.);
    if std::env::var_os("MINDCRAFT_EXPORT_PROBE").is_some() {
        let sample = p.layout("城市漫步".to_owned(), egui::FontId::proportional(13.0), egui::Color32::WHITE, f32::INFINITY);
        eprintln!("PROBE scene nodes={} first_w={:.1} cjk_w={:.1} bounds={:.1}x{:.1}", map.nodes.len(), map.nodes.first().map(|n| n.rect.width()).unwrap_or(-1.), sample.size().x, bounds.width(), bounds.height());
    }

    let mut edges = Vec::new();
    for n in &map.nodes {
        if n.summary { continue; }
        let Some(parent) = n.parent.map(|i| &map.nodes[i]) else { continue; };
        let side = if n.rect.center().x >= parent.rect.center().x { 1. } else { -1. };
        let parent_edge = parent.rect.center().x + parent.rect.width() * 0.5 * side;
        let classic_curve = n.classic && parent.depth == 0 && n.line_class.is_empty();
        let a = pos2(if classic_curve { parent.rect.center().x + parent.rect.width() * 0.25 * side } else { parent_edge }, parent.anchor_y());
        let b = pos2(n.rect.center().x - n.rect.width() * 0.5 * side, n.anchor_y());
        let dx = (b.x - a.x).abs() * 0.52;
        let (c1, c2) = if classic_curve { (a, b - vec2(dx * 1.35 * side, 0.)) } else { (a + vec2(dx * side, 0.), b - vec2(dx * side, 0.)) };
        edges.push(ExportEdge {
            from: a, to: b, c1, c2, stroke: n.line,
            class: if n.line_class.is_empty() && n.classic && parent.depth > 0 { "roundedElbow".into() } else { n.line_class.clone() },
            pattern: n.line_pattern.clone(),
            endpoint: n.endpoint.clone(),
        });
    }

    let mut summaries = Vec::new();
    for (i, owner) in map.nodes.iter().enumerate() {
        for s in &owner.summaries {
            let (pts, tip) = summary_path(&map, i, s);
            summaries.push((pts, tip, s.stroke));
        }
    }

    let nodes = map.nodes.iter().map(|n| {
        let galley = n.galley(&p, 1.);
        let mut wrapped_lines: Vec<String> = galley.rows.iter().map(|r| r.text().to_owned()).collect();
        if wrapped_lines.is_empty() {
            wrapped_lines.push(crate::rich_text::strip_inline_markup(n.title()));
        }
        let image_member = n.image.as_ref().map(|im| im.member.clone());
        let image_slot = n.image.as_ref().map(|im| im.split(n.rect.shrink2(n.pad), 1.).0);
        ExportNode {
            rect: n.rect,
            title: crate::rich_text::strip_inline_markup(n.title()),
            wrapped_lines,
            shape: n.shape.clone(),
            fill: n.fill,
            border: n.border,
            border_pattern: n.border_pattern.clone(),
            fg: n.fg,
            font: n.font,
            bold: n.bold,
            italic: n.italic,
            underline: n.underline,
            strike: n.strike,
            align: n.align,
            pad: n.pad,
            font_family: n.font_family.clone(),
            cjk_font: n.cjk_font.clone(),
            classic: n.classic,
            depth: n.depth,
            callout: n.callout,
            image_member,
            image_slot,
            labels: n.labels.clone(),
            equation: n.equation.clone(),
        }
    }).collect();

    ExportScene {
        bounds,
        paper,
        nodes,
        edges,
        boundaries: boundaries.iter().map(|b| ExportBoundary {
            rect: b.rect, title: b.title.clone(), fill: b.fill, stroke: b.stroke, text: b.text, font: b.font,
            shape: b.shape.clone(), dashed: b.dashed,
        }).collect(),
        summaries,
        relations: relations.into_iter().map(|r| ExportRelation {
            points: r.points, title: r.title.to_owned(), stroke: r.stroke,
            line_class: r.line_class, line_pattern: r.line_pattern,
            begin_arrow: r.begin_arrow, end_arrow: r.end_arrow,
            text: r.text, font: r.font,
        }).collect(),
    }
}

pub(crate) fn export_shapes_ex(ctx: &egui::Context, sheet: &Value, _doc: &Document, layout: usize, palette: usize, max_dim: f32, desired_scale: f32, transparent_bg: bool) -> (Vec<egui::epaint::ClippedShape>, u32, u32, Color) {
    let scene = export_scene(ctx, sheet, layout, palette);
    let b = scene.bounds;
    let fit = desired_scale.min(max_dim / b.width().max(1.)).min(max_dim / b.height().max(1.));
    let scale = fit.max(0.25);
    // When the scene fits inside `max_dim`, the long side must land on it exactly. Multiplying
    // back out is not bit-exact (x86 contracts the multiply into an FMA, aarch64 does not), so
    // `ceil` could overshoot by a pixel and hand back an image one pixel over the requested
    // bound. Only clamp in that case: the 0.25 floor below deliberately renders huge scenes
    // larger than `max_dim` rather than crushing them into illegible pixels.
    let limit = if scale > fit { u32::MAX } else { max_dim.max(1.) as u32 };
    let w = ((b.width() * scale).ceil().max(1.) as u32).min(limit);
    let h = ((b.height() * scale).ceil().max(1.) as u32).min(limit);
    let out_rect = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32));
    let view = View { origin: pos2(-b.left() * scale, -b.top() * scale), z: scale };
    let frame = if transparent_bg { egui::Frame::NONE } else { egui::Frame::NONE.fill(scene.paper) };
    let out = ctx.run(egui::RawInput { screen_rect: Some(out_rect), ..Default::default() }, |ctx| {
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let p = ui.painter_at(out_rect);
            let map = Map::build(&p, sheet, layout, palette);
            let relations = relationship_curves(&map, sheet);
            let floating_branches = map.nodes.iter().enumerate().skip(1).filter(|(_, n)| n.parent.is_none()).map(|(i, n)| {
                let branch = map.nodes[i..n.end].iter().fold(n.rect, |bounds, child| bounds.union(child.rect));
                (n.id(), n.rect, branch)
            });
            crate::editor::zones::paint(&p, sheet, view.origin, view.z, floating_branches, vec![]);
            for boundary in &map.boundaries { boundary.paint(&p, view); }
            draw_edges(&p, &map, view);
            draw_summaries(&p, &map, view, &[]);
            for rel in relations { rel.paint(&p, view, Color::WHITE); }
            for n in &map.nodes {
                draw_topic(&p, n, view, false, false, false, false, None, None, false, false);
            }
        });
    });
    (out.shapes, w, h, scene.paper)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn city_walk_matches_unstyled_reference_at_unit_zoom() {
        let doc = Document::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/城市漫步.xmind"))).unwrap();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let map = Map::build(&ctx.debug_painter(), &doc.sheets[0], 0, 0);
            let topic = |name| map.nodes.iter().find(|n| n.title() == name).unwrap();
            let close = |got: Vec2, want: Vec2| assert!((got-want).abs().max_elem() <= 2., "{got:?} expected {want:?}");
            let root = topic("城市漫步");
            let cjk=ctx.fonts(|f|f.has_glyphs(&FontId::proportional(30.),"城市漫步"));
            if cjk {close(root.rect.size(), vec2(182.,76.));}
            assert_eq!(root.fill,rgb(0x3949ab));
            for (name,x,y) in [("清晨市集",197_f32,-65.),("沿河慢走",197.,65.),("午后书店",-197.,65.),("日落天台",-197.,-65.)] {
                let n=topic(name);
                let center_x=if cjk {x} else {x.signum()*(50.+(root.rect.width()+n.rect.width())*0.5)};
                close(n.rect.center()-root.rect.center(),vec2(center_x,y));
                if cjk {close(n.rect.size(),vec2(112.,48.));}
                assert_eq!(n.fill,rgb(0xeeeeee));
            }
            let leaf=topic("挑一束花");
            if cjk {close(leaf.rect.right_bottom()-root.rect.center(),vec2(347.,-85.));}
            assert_eq!(leaf.shape,"underline");
            assert_eq!(leaf.fill, Color::TRANSPARENT);
        });
    }

    #[test]
    fn classic_yields_to_topic_overrides_free_positions_and_sheet_palettes() {
        let mut sheet=json!({"rootTopic":{"id":"root","children":{"attached":[{"id":"parent","children":{"attached":[
            {"id":"leaf","title":"Pinned","position":{"x":400,"y":125},"style":{"properties":{"svg:fill":"#aadd33","shape-class":"org.xmind.topicShape.rect","fo:font-size":"24px","line-width":"5px"}}}
        ]}}]}}});
        let _=egui::Context::default().run(Default::default(),|ctx| {
            let p=ctx.debug_painter(); let map=Map::build(&p,&sheet,0,0); let leaf=&map.nodes[2];
            assert_eq!(leaf.rect.center(),pos2(400.,125.));
            assert_eq!((leaf.fill,leaf.shape.as_str(),leaf.font,leaf.line.width),(rgb(0xaadd33),"rect",24.,5.));
            sheet["style"]["properties"]["multi-line-colors"]=json!("#227766 #3366cc");
            let themed=Map::build(&p,&sheet,0,0);
            assert_eq!(themed.nodes[1].fill,rgb(0x227766));
            assert_eq!(themed.nodes[2].fill,rgb(0xaadd33));
        });
    }

    #[test]
    fn fixed_width_and_compact_spacing_apply_to_imported_maps() {
        let mut sheet=json!({"rootTopic":{"id":"r","customWidth":280,"children":{"attached":[{"id":"a"},{"id":"b"}]}}});
        let _=egui::Context::default().run(Default::default(),|ctx|{
            let p=ctx.debug_painter();
            let map=Map::build(&p,&sheet,1,0);
            assert!((map.nodes[0].rect.width()-280.).abs()<0.01);
            let gap=map.nodes[2].rect.top()-map.nodes[1].rect.bottom();
            let left=map.nodes[1].rect.left();
            sheet["compactLayoutModeLevel"]=json!("Second");
            let compact=Map::build(&p,&sheet,1,0);
            assert!(compact.nodes[2].rect.top()-compact.nodes[1].rect.bottom()<gap);
            assert!(compact.nodes[1].rect.left()<left);
        });
    }

    #[test]
    fn explicit_fit_centers_map_and_leaves_ten_points_on_limiting_axis() {
        let sheet = json!({"id":"sheet","rootTopic":{"id":"r","title":"Root","children":{"attached":[{"id":"a","title":"Child"}]}}});
        let ctx = egui::Context::default();
        let mut canvas = Canvas::default();
        let doc = Document::blank();
        for size in [vec2(500., 400.), vec2(500., 400.), vec2(800., 140.)] {
            let opening = canvas.sheet.is_none();
            canvas.fit();
            let _ = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let area = ui.available_rect_before_wrap();
                    canvas.show(ui, &sheet, "r", &mut None, &doc);
                    if opening { assert!(canvas.zoom <= 1.); return; }
                    let bounds = Map::build(ui.painter(), &sheet, canvas.layout, canvas.palette).bounds();
                    let view = View { origin: area.center() + canvas.pan, z: canvas.zoom };
                    let fitted = view.rect(bounds);
                    assert!((fitted.center() - area.center()).length() < 0.01);
                    let margin = (fitted.left() - area.left()).min(fitted.top() - area.top());
                    assert!((margin - 10.).abs() < 0.01, "margin = {margin}");
                });
            });
        }
    }

    #[test]
    fn root_plus_is_clickable_only_above_thirty_percent() {
        use egui::{Event, Modifiers, PointerButton};
        let sheet=json!({"rootTopic":{"id":"root","title":"Root"}});
        let doc=Document::blank();
        for zoom in [0.3, 0.5, 1.0] {
            let mut c=Canvas::default(); let mut edit=None; let ctx=egui::Context::default();
            let mut frame=|events| {
                let mut actions=vec![]; let mut plus=Pos2::ZERO;
                let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(800.,500.))),events,..Default::default()},|ctx| {
                    egui::CentralPanel::default().show(ctx,|ui| {
                        let origin=ui.available_rect_before_wrap().center();
                        c.zoom=zoom; c.pending_fit=false;
                        actions=c.show(ui,&sheet,"root",&mut edit,&doc);
                        let m=Map::build(ui.painter(),&sheet,0,0);
                        plus=View{origin:origin+c.pan,z:c.zoom}.screen(m.nodes[0].rect.right_center())+vec2(17.,0.);
                    });
                }); (plus,actions)
            };
            frame(vec![]); // Opening the workbook first applies its initial viewport.
            let (p,_) = frame(vec![]);
            frame(vec![Event::PointerMoved(p)]);
            let button=|pressed| Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
            frame(vec![button(true)]);
            let (_,actions)=frame(vec![button(false)]);
            assert_eq!(actions, if zoom>0.3 {vec![Action::Child("root".into())]} else {vec![Action::CanvasBackground]}, "zoom {zoom}");
        }
    }
    #[test]
    fn summary_handle_drag_commits_only_on_release() {
        for (start,shrink,cancel) in [(true,false,false),(false,false,false),(true,true,false),(false,true,false),(true,false,true)] {
            let (lo,hi)=if shrink {(0,2)} else {(1,1)};
            let dest=if shrink {1} else if start {0} else {2};
            let range=if start^shrink {(0,1)} else {(1,2)};
            check_summary_drag(1,(lo,hi),start,Some(dest),cancel,(!cancel).then_some(range));
        }
    }
    #[test]
    fn summary_drag_respects_containing_half_or_full_range() {
        check_summary_drag(0,(1,2),false,None,false,Some((1,3)));
        check_summary_drag(0,(1,2),true,Some(0),false,Some((0,2)));
        check_summary_drag(0,(0,1),false,None,false,None);
        check_summary_drag(0,(2,3),true,None,false,None);
        check_summary_drag(0,(2,2),true,Some(3),false,Some((2,3)));
        check_summary_drag(0,(3,3),false,Some(2),false,Some((2,3)));
    }
    fn check_summary_drag(layout:usize,(lo,hi):(usize,usize),start:bool,dest:Option<usize>,cancel:bool,expected:Option<(usize,usize)>) {
            use egui::{Event, Modifiers, PointerButton};
            let mut sheet=json!({"rootTopic":{"id":"r","children":{"attached":[{"id":"a"},{"id":"b"},{"id":"c"},{"id":"d"}],"summary":[{"id":"label"}]},"summaries":[{"topicId":"label"}]}});
            sheet["rootTopic"]["summaries"][0]["range"]=format!("({lo},{hi})").into();
            let ctx=egui::Context::default(); let mut c=Canvas::default(); c.layout=layout;
            let doc=Document::blank(); let mut edit=None;
            let mut frame=|events| {
                let mut pts=[Pos2::ZERO;2]; let mut actions=vec![];
                let _=ctx.run(egui::RawInput{events,screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(840.,560.))),..Default::default()},|ctx|{
                    egui::CentralPanel::default().show(ctx,|ui|{
                        let center=ui.available_rect_before_wrap().center();
                        actions=c.show(ui,&sheet,"label",&mut edit,&doc);
                        let m=Map::build(ui.painter(),&sheet,layout,0);
                        let v=View{origin:center+c.pan,z:c.zoom};
                        let body=v.rect(m.range_bounds(0,lo..=hi));
                        let from=if start {body.center_top()} else {body.center_bottom()};
                        let sign=if start {-1.} else {1.};
                        pts=[from,dest.map_or(from+vec2(0.,24.*sign),|j|v.screen(m.nodes[m.nodes[0].kids[j]].rect.center())+vec2(0.,sign))];
                    });
                }); (pts,actions)
            };
            let ([from,to],_)=frame(vec![]);
            let button=|pos,pressed| Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
            frame(vec![Event::PointerMoved(from),button(from,true)]);
            assert!(frame(vec![Event::PointerMoved(to)]).1.is_empty(),"drag must preview without selecting or moving a branch");
            if cancel {
                frame(vec![Event::Key{key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}]);
            }
            assert_eq!(frame(vec![button(to,false)]).1,expected.map(|(a,b)|Action::ResizeSummary("label".into(),a,b)).into_iter().collect::<Vec<_>>());
    }
    struct DragHarness { ctx: egui::Context, c: Canvas, doc: Document }
    impl DragHarness {
        fn new(layout: usize) -> Self {
            Self { ctx: egui::Context::default(), c: Canvas { layout, ..Canvas::default() }, doc: Document::blank() }
        }
        fn frame(&mut self, sheet: &Value, events: Vec<egui::Event>) -> (Vec<Action>, Vec<(String, Rect)>, Vec<(Color, f32, Rect)>) {
            let mut edit = None;
            let mut actions = vec![];
            let mut rects = vec![];
            let mut strokes = vec![];
            let doc = &self.doc;
            let c = &mut self.c;
            let output = self.ctx.clone().run(
                egui::RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(840., 560.))), ..Default::default() },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let center = ui.available_rect_before_wrap().center();
                        actions = c.show(ui, sheet, "a", &mut edit, doc);
                        let map = Map::build(ui.painter(), sheet, c.layout, 0);
                        let view = View { origin: center + c.pan, z: c.zoom };
                        for n in map.nodes.iter().skip(1) {
                            rects.push((n.id().to_owned(), view.rect(n.rect)));
                        }
                    });
                },
            );
            fn walk(shape: &egui::Shape, out: &mut Vec<(Color, f32, Rect)>) {
                match shape {
                    egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, out) },
                    egui::Shape::Rect(r) => if r.stroke.width > 0. { out.push((r.stroke.color, r.stroke.width, r.rect)); },
                    egui::Shape::LineSegment { points, stroke } => out.push((stroke.color, stroke.width, Rect::from_two_pos(points[0], points[1]))),
                    _ => {}
                }
            }
            for clipped in &output.shapes { walk(&clipped.shape, &mut strokes); }
            (actions, rects, strokes)
        }
        fn rects(&mut self, sheet: &Value) -> Vec<(String, Rect)> { self.frame(sheet, vec![]).1 }
        fn drag(&mut self, sheet: &Value, from: Pos2, to: Pos2) -> Vec<Action> {
            let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            self.c.cancel_drag();
            self.frame(sheet, vec![egui::Event::PointerMoved(from), press(from, true)]);
            self.frame(sheet, vec![egui::Event::PointerMoved(to)]);
            self.frame(sheet, vec![press(to, false)]).0
        }
        fn drop_frame(&mut self, sheet: &Value, from: Pos2, to: Pos2) -> (Vec<(String, Rect)>, Vec<(Color, f32, Rect)>) {
            let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            self.c.cancel_drag();
            self.frame(sheet, vec![egui::Event::PointerMoved(from), press(from, true)]);
            let (_, rects, strokes) = self.frame(sheet, vec![egui::Event::PointerMoved(to)]);
            // Release so the next drag starts from a clean pointer state.
            self.frame(sheet, vec![press(to, false)]);
            (rects, strokes)
        }
    }

    #[test]
    fn dropping_between_siblings_reorders_and_a_near_miss_does_not_detach() {
        let sheet = json!({"id":"gap","rootTopic":{"id":"root","title":"Root","children":{"attached":[
            {"id":"a","title":"Alpha"},{"id":"b","title":"Bravo"},
            {"id":"c","title":"Charlie"},{"id":"d","title":"Delta"}]}}});
        let mut h = DragHarness::new(1);
        let rects = h.rects(&sheet);
        let r = |id: &str| rects.iter().find(|x| x.0 == id).unwrap().1;
        // The gap between two stacked siblings is the whole band between them: dropping there reorders,
        // and the branch is never torn out as a floating topic.
        assert_eq!(
            h.drag(&sheet, r("d").center(), pos2(r("a").center().x, r("a").top() - 5.)),
            vec![Action::Beside("d".into(), "a".into(), false)]
        );
        assert_eq!(
            h.drag(&sheet, r("a").center(), pos2(r("d").center().x, r("d").bottom() + 5.)),
            vec![Action::Beside("a".into(), "d".into(), true)]
        );
        // The middle of a gap, nowhere near a topic edge, is still an insertion.
        assert_eq!(
            h.drag(&sheet, r("d").center(), pos2(r("b").center().x, (r("a").bottom() + r("b").top()) / 2.)),
            vec![Action::Beside("d".into(), "a".into(), true)]
        );
        // Dropping on a topic still reparents, and only real empty canvas floats the branch.
        assert_eq!(h.drag(&sheet, r("d").center(), r("b").center()), vec![Action::Reparent("d".into(), "b".into())]);
        assert!(matches!(
            h.drag(&sheet, r("d").center(), pos2(770., 520.)).as_slice(),
            [Action::Detach(id, _, _)] if id == "d"
        ));
        // The drop affordances are painted, not only computed: a blue line in the gap, the teal
        // drop highlight on the topic that would become the new parent.
        let ink = Color::from_rgb(43, 104, 191);
        let drop_ink = Color::from_rgb(9, 134, 106);
        let stroked = |shots: Vec<(Color, f32, Rect)>, color: Color| shots.into_iter().filter(|(c, _, _)| *c == color).map(|(_, w, r)| (w, r)).collect::<Vec<_>>();
        let (live, shots) = h.drop_frame(&sheet, r("d").center(), pos2(r("a").center().x, r("a").top() - 5.));
        let at = |id: &str| live.iter().find(|x| x.0 == id).unwrap().1;
        let gap_line = stroked(shots, ink);
        assert_eq!(gap_line.len(), 1, "a gap drop paints exactly one insertion line");
        assert!((gap_line[0].0 - 2.).abs() < 0.01);
        assert!((gap_line[0].1.top() - (at("a").top() - 3.)).abs() <= 1.5);
        assert!((gap_line[0].1.width() - at("a").width()).abs() <= 1.5);
        let (live, shots) = h.drop_frame(&sheet, r("d").center(), r("b").center());
        let highlight = stroked(shots.clone(), drop_ink);
        assert_eq!(highlight.len(), 1, "hovering a topic paints the drop highlight instead of a line");
        assert!(highlight[0].0 > 2., "the drop highlight is heavier than a normal border");
        assert!((highlight[0].1.center() - live.iter().find(|x| x.0 == "b").unwrap().1.center()).length() <= 1.5);
        assert!(highlight[0].1.height() > live.iter().find(|x| x.0 == "b").unwrap().1.height());
        assert!(stroked(shots, ink).is_empty(), "a drop on a topic draws no insertion line");

        // The mind map splits siblings into a right and a left lane; the gap inside the left lane
        // reorders within that lane instead of jumping across the root.
        let mut h = DragHarness::new(0);
        let rects = h.rects(&sheet);
        let r = |id: &str| rects.iter().find(|x| x.0 == id).unwrap().1;
        assert!(r("d").center().x < r("a").center().x, "d is painted in the left lane");
        assert!(r("d").center().y < r("c").center().y, "the left lane is painted bottom-up from the file");
        // Dragging the top of the left lane below its sibling swaps them in the file, which paints
        // them the other way round: the drop must follow the picture, not the file order.
        assert_eq!(
            h.drag(&sheet, r("d").center(), pos2(r("c").center().x, r("c").bottom() - 4.)),
            vec![Action::Beside("d".into(), "c".into(), false)]
        );
    }

    #[test]
    fn reorder_target_steps_one_slot_inside_the_painted_lane() {
        type Row=(String,Pos2,Option<(String,bool)>,Option<(String,bool)>);
        let mind_map=json!({"rootTopic":{"id":"root","title":"Root","children":{"attached":[
            {"id":"a","title":"Alpha"},{"id":"b","title":"Bravo"},
            {"id":"c","title":"Charlie"},{"id":"d","title":"Delta"}]}}});
        let ctx=egui::Context::default();
        let scan=|sheet:&Value| -> Vec<Row> {
            let mut rows:Vec<Row>=vec![];
            let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(840.,560.))),..Default::default()},|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let map=Map::build(ui.painter(),sheet,0,0);
                    for n in map.nodes.iter().skip(1) {
                        rows.push((n.id().to_owned(),n.rect.center(),map.reorder_target(n.id(),-1,true),map.reorder_target(n.id(),1,true)));
                    }
                });
            });
            rows
        };
        let rows=scan(&mind_map);
        assert_eq!(rows.len(),4);
        let plan=|rows:&Vec<Row>| rows.iter().map(|r|(r.0.clone(),r.2.clone().map(|t|t.0),r.3.clone().map(|t|t.0))).collect::<Vec<_>>();
        let pos=|rows:&Vec<Row>,id:&str| rows.iter().find(|r|r.0==id).map(|r|r.1).unwrap_or(Pos2::ZERO);
        let order=["a","b","c","d"];
        let slot=|id:&str| order.iter().position(|x|*x==id).unwrap() as isize;
        let (mut ups,mut downs)=(0,0);
        for (id,_,up,down) in &rows {
            if let Some((anchor,_))=up {
                assert!(pos(&rows,anchor).y<pos(&rows,id).y,"{id}: 上移目标 {anchor} 并不在上方");
                assert_eq!((slot(anchor)-slot(id)).abs(),1,"{id}: 上移目标 {anchor} 不是相邻同级");
                ups+=1;
            }
            if let Some((anchor,_))=down {
                assert!(pos(&rows,anchor).y>pos(&rows,id).y,"{id}: 下移目标 {anchor} 并不在下方");
                assert_eq!((slot(anchor)-slot(id)).abs(),1,"{id}: 下移目标 {anchor} 不是相邻同级");
                downs+=1;
            }
        }
        // 右道自上而下 [a,b]，左道自上而下 [d,c]：每道只剩顶端不能上、底端不能下。
        assert_eq!((ups,downs),(2,2),"{:?}",plan(&rows));
        let side_by_side=json!({"rootTopic":{"id":"root","title":"Root","structureClass":"org.xmind.ui.org-chart.down","children":{"attached":[
            {"id":"a","title":"Alpha"},{"id":"b","title":"Bravo"},{"id":"c","title":"Charlie"}]}}});
        let rows=scan(&side_by_side);
        assert!(rows.iter().all(|r|r.2.is_none()&&r.3.is_none()),"横向堆叠的布局不该提供上下换序: {:?}",plan(&rows));
        let sideways=|sheet:&Value| -> Vec<(String,Option<String>,Option<String>)> {
            let mut out=vec![];
            let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(840.,560.))),..Default::default()},|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let map=Map::build(ui.painter(),sheet,0,0);
                    for n in map.nodes.iter().skip(1) {
                        out.push((n.id().to_owned(),
                            map.reorder_target(n.id(),-1,false).map(|t|t.0),
                            map.reorder_target(n.id(),1,false).map(|t|t.0)));
                    }
                });
            });
            out
        };
        let rows=sideways(&side_by_side);
        assert_eq!(rows,vec![
            ("a".to_owned(),None,Some("b".to_owned())),
            ("b".to_owned(),Some("a".to_owned()),Some("c".to_owned())),
            ("c".to_owned(),Some("b".to_owned()),None),
        ],"横向布局改用左右换序");
    }
    #[test]
    fn modifier_click_on_summary_bracket_extends_label_selection() {
        use egui::{Event, Modifiers, PointerButton};
        let sheet=json!({"rootTopic":{"id":"r","children":{"attached":[{"id":"a"},{"id":"b"}],"summary":[{"id":"first"},{"id":"second"}]},"summaries":[{"range":"(0,0)","topicId":"first"},{"range":"(1,1)","topicId":"second"}]}});
        let ctx=egui::Context::default(); let mut c=Canvas::default(); c.layout=1;
        let doc=Document::blank(); let mut edit=None;
        let mut frame=|events| {
            let mut click=Pos2::ZERO; let mut actions=vec![];
            let _=ctx.run(egui::RawInput{modifiers:Modifiers::COMMAND,events,screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(840.,560.))),..Default::default()},|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let center=ui.available_rect_before_wrap().center();
                    actions=c.show(ui,&sheet,"first",&mut edit,&doc);
                    let m=Map::build(ui.painter(),&sheet,1,0);
                    let body=m.range_bounds(0,1..=1);
                    click=View{origin:center+c.pan,z:c.zoom}.screen(body.right_center()+vec2(23.,0.));
                });
            }); (click,actions)
        };
        let (pt,_)=frame(vec![]); frame(vec![Event::PointerMoved(pt)]);
        let button=|pressed| Event::PointerButton{pos:pt,button:PointerButton::Primary,pressed,modifiers:Modifiers::COMMAND};
        frame(vec![button(true)]);
        assert_eq!(frame(vec![button(false)]).1,[Action::ToggleSelect("second".into())]);
    }
    #[test]
    fn pointer_drag_distinguishes_sibling_child_and_empty_space() {
        use egui::{Event, Modifiers, PointerButton};
        let sheet=json!({"rootTopic":{"id":"root","title":"Root","children":{"attached":[{"id":"a","title":"Alpha"},{"id":"b","title":"Bravo"}]}}});
        for mode in 0..4 {
            let ctx=egui::Context::default();let mut c=Canvas::default();c.layout=1;
            let doc=Document::blank();let mut edit=None;
            let mut frame=|events| {
                let mut actions=vec![];let mut r=[Rect::NOTHING;2];
                let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(840.,560.))),events,..Default::default()},|ctx|{
                    egui::CentralPanel::default().show(ctx,|ui|{
                        let center=ui.available_rect_before_wrap().center();
                        actions=c.show(ui,&sheet,"a",&mut edit,&doc);
                        let map=Map::build(ui.painter(),&sheet,1,0);let v=View{origin:center+c.pan,z:c.zoom};
                        r=[v.rect(map.nodes[1].rect),v.rect(map.nodes[2].rect)];
                    });
                });(r,actions)
            };
            let ([a,b],_)=frame(vec![]);let from=a.center();
            let to=match mode {0=>b.center_bottom()-vec2(0.,1.),1=>b.center(),_=>pos2(705.,410.)};
            let button=|pos,pressed| Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
            frame(vec![Event::PointerMoved(from)]);frame(vec![button(from,true)]);
            let (_,begin)=frame(vec![Event::PointerMoved(to)]);assert!(begin.contains(&Action::Select("a".into())));
            if mode==3 {frame(vec![key(egui::Key::Escape,Modifiers::NONE)]);}
            let (_,drop)=frame(vec![button(to,false)]);
            match mode {
                0=>assert_eq!(drop,[Action::Beside("a".into(),"b".into(),true)]),
                1=>assert_eq!(drop,[Action::Reparent("a".into(),"b".into())]),
                2=>assert!(matches!(drop.as_slice(),[Action::Detach(id,_,_)] if id=="a")),
                _=>assert!(drop.is_empty()),
            }
        }
    }
    #[test]
    fn painted_chinese_lines_center_in_text_column_with_image_and_label() {
        let sheet=json!({"rootTopic":{"id":"r","title":"周末路线\n家","style":{"properties":{"fo:font-weight":"normal"}},"labels":["标签"],"image":{"src":"xap:resources/test.png","align":"top","width":190,"height":60}}});
        let ctx=egui::Context::default(); crate::interface::style(&ctx);
        let mut slot=Rect::NOTHING;
        let out=ctx.run(Default::default(),|ctx|{egui::CentralPanel::default().show(ctx,|ui|{
            let map=Map::build(ui.painter(),&sheet,0,0); let n=&map.nodes[0];
            let view=View {origin:pos2(300.,250.),z:1.};
            slot=n.image.as_ref().unwrap().split(view.rect(n.rect).shrink2(n.pad),1.).1;
            draw_topic(ui.painter(),n,view,false,false,false,false,None,None,false,false);
        });});
        let mut rows=0;
        for item in out.shapes { if let egui::Shape::Text(t)=item.shape {
            for row in &t.galley.rows {
                let bounds=row.visuals.mesh_bounds.translate(t.pos.to_vec2());
                assert!((bounds.center().x-slot.center().x).abs()<3.,"{bounds:?} {slot:?}");
                assert!(slot.expand(2.).contains_rect(bounds)); rows+=1;
            }
        }}
        assert_eq!(rows,3);
    }

    #[test]
    fn topic_preview_reserves_space_for_title_task_and_labels() {
        let theme=json!({"rootTopic":{"id":"r","image":{"src":"xap:resources/example.png","align":"right"},"title":"Title","labels":["label"],"markers":[{"markerId":"task-half"}]}});
        let _=egui::Context::default().run(Default::default(),|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                let map=Map::build(ui.painter(),&theme,0,0);let n=&map.nodes[0];
                assert_eq!(n.labels,"50% · label");
                let (img,text)=n.image.as_ref().unwrap().split(n.rect.shrink2(n.pad),1.);
                assert!(img.left()>text.right() && n.rect.contains_rect(img));assert!(text.width()+0.1>=n.galley(ui.painter(),1.).size().x);
            });
        });
        assert_eq!(task_label(&json!({"extensions":[{"provider":"org.xmind.ui.task","content":{"status":"todo"}}]})), Some("待办"));
        assert_eq!(task_label(&json!({"markers":[{"markerId":"task-done"}]})),Some("已完成"));
    }

    #[test]
    fn replacing_workbook_with_same_sheet_id_drops_textures_and_stale_results() {
        let ctx=egui::Context::default();let first=Document::blank();let mut second=Document::blank();second.sheets=first.sheets.clone();
        let mut cache=ImageCache::default();assert!(cache.begin(&ctx,&first));
        let (tx,rx)=std::sync::mpsc::channel();cache.pending=Some((first.resource_id,"resources/a.png".into(),rx));
        cache.entries.insert("resources/b.png".into(),(None,1));
        assert!(!cache.begin(&ctx,&first.clone()));assert!(cache.begin(&ctx,&second));assert!(cache.entries.is_empty());
        tx.send(Some(image::RgbaImage::new(1,1))).unwrap();assert!(!cache.begin(&ctx,&second));assert!(cache.pending.is_none() && cache.entries.is_empty());
    }

    #[test]
    fn inline_edit_keeps_initiating_key_and_commit_key_separate() {
        let ctx = egui::Context::default();
        let mut canvas = Canvas::default();
        let sheet = json!({"rootTopic":{"id":"r","title":"old"}});
        let doc = Document::blank();
        let mut edit = Some("x".to_owned()); // parent already consumed the initiating Text event
        let mut frame = |events: Vec<egui::Event>| {
            let mut actions = Vec::new();
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    actions = canvas.show(ui, &sheet, "r", &mut edit, &doc);
                });
            });
            (edit.clone().unwrap(), actions)
        };
        use egui::{Key, Modifiers};
        assert_eq!(frame(vec![key(Key::Enter, Modifiers::NONE)]), ("x".into(), vec![]));
        assert_eq!(frame(vec![egui::Event::Text("y".into())]).0, "xy");
        assert_eq!(frame(vec![key(Key::Enter, Modifiers::SHIFT)]).0, "xy\n");
        assert_eq!(frame(vec![key(Key::Tab, Modifiers::NONE)]).1, [Action::Commit("r".into(), "xy\n".into())]);
        assert!(frame(vec![key(Key::Tab, Modifiers::NONE)]).1.is_empty());
        assert_eq!(frame(vec![key(Key::Enter, Modifiers::NONE)]).1, [Action::Commit("r".into(), "xy\n".into())]);
    }

    #[test]
    fn imported_summary_uses_topic_ref_and_only_its_attached_range() {
        let sheet = json!({"theme":{"summaryTopic":{"properties":{"fo:font-size":"30pt","svg:fill":"#33aa88"}}},
            "rootTopic":{"id":"r", "summaries":[{"id":"s","topicId":"st","range":"(0,0)"}],
            "boundaries":[{"id":"b1","range":"(0,0)"},{"id":"b2","range":"(0,8)"},{"id":"b3","range":"master"}],
            "children":{"attached":[{"id":"a"},{"id":"b"}],"summary":[{"id":"st","title":"Conclusion","style":{"properties":{"svg:fill":"#123456"}}}]}}});
        let _ = egui::Context::default().run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let m = Map::build(ui.painter(), &sheet, 1, 0);
                let summary = m.nodes.iter().find(|n|n.id()=="st").expect("linked summary topic");
                assert_eq!(summary.fill, rgb(0x123456));
                assert!(summary.font >= 30.);
                assert!(summary.rect.left() > m.nodes[1].rect.right());
                assert_eq!(summary.rect.center().y, m.nodes[1].rect.center().y);
                let boundaries = &m.boundaries;
                assert_eq!(boundaries.len(), 2);
                assert!(boundaries[0].rect.contains(summary.rect.center()));
                assert!(boundaries[1].rect.contains(m.nodes[1].rect.center()));
                assert!(!boundaries[1].rect.contains(m.nodes[2].rect.center()));
            });
        });
    }

    #[test]
    fn all_professional_layouts_and_mixed_branches_place_without_overlap() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let p = ctx.debug_painter();

        for (_, class) in crate::layouts::ALL {
            let sheet = json!({
                "rootTopic": {
                    "id": "r", "title": "Root", "structureClass": class,
                    "children": { "attached": [
                        {"id":"a","title":"Alpha","children":{"attached":[{"id":"a1","title":"A1"}]}},
                        {"id":"b","title":"Beta","children":{"attached":[{"id":"b1","title":"B1"}]}},
                        {"id":"c","title":"Gamma"}
                    ]}
                }
            });
            let map = Map::build(&p, &sheet, 0, 0);
            assert_eq!(map.nodes.len(), 6, "layout {class}");
            for n in &map.nodes {
                assert!(n.rect.is_positive() && n.rect.center().x.is_finite() && n.rect.center().y.is_finite());
            }
            for i in 0..map.nodes.len() {
                for j in (i + 1)..map.nodes.len() {
                    assert!(!map.nodes[i].rect.intersects(map.nodes[j].rect), "overlap in {class}: {} vs {}", map.nodes[i].id(), map.nodes[j].id());
                }
            }
        }

        // Mixed per-branch structures: MindMap root with OrgDown child A and TreeRight child B
        let mixed = json!({
            "rootTopic": {
                "id": "r", "title": "Root", "structureClass": "org.xmind.ui.map.clockwise",
                "children": { "attached": [
                    {"id":"a","title":"OrgBranch","structureClass":"org.xmind.ui.org-chart.down",
                     "children":{"attached":[{"id":"a1","title":"A1"},{"id":"a2","title":"A2"}]}},
                    {"id":"b","title":"TreeBranch","structureClass":"org.xmind.ui.tree.right",
                     "children":{"attached":[{"id":"b1","title":"B1"},{"id":"b2","title":"B2"}]}}
                ]}
            }
        });
        let map = Map::build(&p, &mixed, 0, 0);
        let a = map.nodes.iter().find(|n| n.id() == "a").unwrap();
        let a1 = map.nodes.iter().find(|n| n.id() == "a1").unwrap();
        let a2 = map.nodes.iter().find(|n| n.id() == "a2").unwrap();
        assert!(a1.rect.top() > a.rect.bottom() && (a1.rect.center().y - a2.rect.center().y).abs() < 1.);
        assert!(a2.rect.left() > a1.rect.right());

        let b = map.nodes.iter().find(|n| n.id() == "b").unwrap();
        let b1 = map.nodes.iter().find(|n| n.id() == "b1").unwrap();
        let b2 = map.nodes.iter().find(|n| n.id() == "b2").unwrap();
        assert!(b1.rect.top() > b.rect.bottom() && b2.rect.top() > b1.rect.bottom());
    }

    #[test]
    fn summary_topic_shows_child_plus_button_and_inserts_child() {
        let sheet = json!({
            "rootTopic": {
                "id": "r",
                "title": "中心主题",
                "summaries": [{"id": "sum-rel", "topicId": "st", "range": "(0,1)"}],
                "children": {
                    "attached": [{"id": "a", "title": "A"}, {"id": "b", "title": "B"}],
                    "summary": [{"id": "st", "title": "概要节点"}]
                }
            }
        });
        let doc = Document::demo();
        let mut canvas = Canvas::default();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut edit = None;
        let mut pos = None;
        let run = |c: &mut Canvas, e: &mut Option<String>, events: Vec<egui::Event>| {
            let mut out_actions = vec![];
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                events,
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    out_actions = c.show(ui, &sheet, "st", e, &doc);
                });
            });
            out_actions
        };
        let _ = run(&mut canvas, &mut edit, vec![]);
        let frame = ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
            ..Default::default()
        }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = canvas.show(ui, &sheet, "st", &mut edit, &doc);
            });
        });
        for item in &frame.shapes {
            if let egui::Shape::Circle(c) = &item.shape {
                if c.fill == Color::from_rgb(71, 158, 237) {
                    pos = Some(c.center);
                }
            }
        }
        let btn = pos.expect("summary topic child + button");
        let actions = run(&mut canvas, &mut edit, vec![
            egui::Event::PointerMoved(btn),
            egui::Event::PointerButton { pos: btn, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            egui::Event::PointerButton { pos: btn, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]);
        assert_eq!(actions, vec![Action::Child("st".into())]);
    }

    #[test]
    fn topic_font_family_reaches_the_node_and_falls_back_to_the_default() {
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let sheet = json!({
            "id": "fonts",
            "rootTopic": {
                "id": "root",
                "title": "Root",
                "children": { "attached": [
                    { "id": "a", "title": "Alpha", "style": { "properties": { "fo:font-family": "Menlo" } } },
                    { "id": "b", "title": "Bravo" },
                    { "id": "c", "title": "Charlie", "style": { "properties": { "cjk-font-family": "Songti SC", "fo:font-family": "NeverMind" } } }
                ] }
            }
        });
        let mut seen = vec![];
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let p = ui.painter().clone();
                    let map = Map::build(&p, &sheet, 0, 0);
                    seen = map.nodes.iter().map(|n| (n.title().to_owned(), n.font_family.to_owned())).collect();
                });
            });
        }
        let family = |t: &str| seen.iter().find(|(title, _)| title == t).map(|(_, f)| f.clone()).unwrap_or_default();
        assert_eq!(family("Alpha"), "Menlo");
        assert_eq!(family("Bravo"), "");
        assert_eq!(family("Charlie"), "NeverMind");
    }


    fn map_for(sheet: &Value) -> Map {
        let ctx = egui::Context::default();
        let mut built = None;
        let _ = ctx.run(
            egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 600.))), ..Default::default() },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let p = ui.painter().clone();
                    built = Some(Map::build(&p, sheet, 0, 0));
                });
            },
        );
        built.expect("map")
    }

    fn float_rects(map: &Map) -> Vec<Rect> {
        ["f1", "f2", "f3"].iter().filter_map(|id| map.index_of(id).map(|i| map.nodes[i].rect)).collect()
    }

    fn stacked_sheet(overlap: bool) -> Value {
        let mut sheet = serde_json::json!({"class":"sheet","title":"t","rootTopic":{"id":"root","title":"Root","children":{
            "attached":[{"id":"a","title":"A"}],
            "detached":[
                {"id":"f1","title":"浮动一","position":{"x":-60.,"y":120.}},
                {"id":"f2","title":"浮动二","position":{"x":-40.,"y":124.}},
                {"id":"f3","title":"浮动三","position":{"x":-20.,"y":128.}}
            ]}}});
        if overlap {
            sheet["topicOverlapping"] = serde_json::json!("overlap");
        }
        sheet
    }

    #[test]
    fn floating_topics_only_lie_on_top_of_each_other_when_the_sheet_allows_it() {
        let loose = float_rects(&map_for(&stacked_sheet(false)));
        assert_eq!(loose.len(), 3, "the fixture must keep all three floating topics");
        for (i, a) in loose.iter().enumerate() {
            for b in loose.iter().skip(i + 1) {
                assert!(!a.intersects(*b), "主题层叠关闭时浮动主题仍然叠在一起: {a:?} vs {b:?}");
            }
        }
        let stacked = float_rects(&map_for(&stacked_sheet(true)));
        assert!(stacked[0].intersects(stacked[1]) && stacked[1].intersects(stacked[2]), "主题层叠开启时应保留存储坐标: {stacked:?}");
    }

    #[test]
    fn settling_keeps_x_and_moves_a_topic_to_the_side_it_leans_to() {
        let blocker = Rect::from_min_size(pos2(0., 0.), vec2(100., 40.));
        let below = settle_rect(Rect::from_min_size(pos2(10., 10.), vec2(100., 40.)), &[blocker], 10.);
        assert!(!below.intersects(blocker));
        assert!(below.top() >= blocker.bottom(), "下方的主题继续向下让位");
        assert!((below.center().x - 60.).abs() < 0.01, "避让只改纵向位置");
        let above = settle_rect(Rect::from_min_size(pos2(10., -30.), vec2(100., 40.)), &[blocker], 10.);
        assert!(above.bottom() <= blocker.top(), "上方的主题继续向上让位");
    }

    #[test]
    fn hand_drawn_branches_keep_their_shape_at_every_zoom() {
        let ctrl = [pos2(0., 0.), pos2(40., 0.), pos2(120., 60.), pos2(180., 60.)];
        let near = View { origin: Pos2::ZERO, z: 1. };
        let far = View { origin: pos2(37., -11.), z: 2. };
        let one = sketch_branch(&near, ctrl, 0.7, 3.0, -1.4);
        let two = sketch_branch(&far, ctrl, 0.7, 3.0, -1.4);
        assert_eq!(one.len(), two.len());
        for (a, b) in one.iter().zip(two.iter()) {
            let back = far.world(*b);
            assert!((*a - back).length() < 0.001, "手绘线的形状不能随缩放改变: {a:?} vs {back:?}");
        }
        assert!((one[0] - ctrl[0]).length() < 0.001, "起点必须落在父主题边缘");
        assert!((one[one.len() - 1] - ctrl[3]).length() < 0.001, "终点必须落在子主题边缘");
        let mid = one.len() / 2;
        assert!((one[mid] - bezier_at(ctrl, 0.5)).length() > 0.3, "中段必须真的抖起来");
    }

    #[test]
    fn sketch_outline_wobbles_but_stays_inside_the_topic() {
        let outline = vec![pos2(0., 0.), pos2(100., 0.), pos2(100., 40.), pos2(0., 40.), pos2(0., 0.)];
        let ink = sketch_outline(&outline, 1., 0.3);
        assert!(ink.len() > 20, "边框要被重新采样成手绘折线");
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(100., 40.)).expand(2.);
        assert!(ink.iter().all(|p| bounds.contains(*p)), "手绘边框不能跑到主题外面");
        let wobble = ink.iter().map(|p| (p.y).abs().min((p.y - 40.).abs())).fold(0., f32::max);
        assert!(wobble > 0.2, "边框必须抖起来");
    }

    #[test]
    fn tapered_branches_narrow_from_the_parent_to_the_child() {
        let shapes = painted_shapes(|p| {
            tapered_branch(p, &View { origin: Pos2::ZERO, z: 1. }, [pos2(0., 50.), pos2(60., 50.), pos2(120., 50.), pos2(180., 50.)], Color::WHITE, 2.);
        });
        let mesh = shapes.iter().find_map(|s| if let egui::Shape::Mesh(m) = s { Some(m.clone()) } else { None }).expect("渐细分支应该画成一条带状网格");
        let widths: Vec<f32> = (0..mesh.vertices.len() / 2)
            .map(|i| (mesh.vertices[i * 2].pos - mesh.vertices[i * 2 + 1].pos).length())
            .collect();
        assert!(widths.len() > 8);
        assert!(widths[0] > widths[widths.len() / 2] && widths[widths.len() / 2] > *widths.last().unwrap(), "宽度要从父主题到子主题单调递减: {:?}", widths);
        assert!(widths[0] >= 3.0, "父端要明显比普通线粗");
        assert!(*widths.last().unwrap() < 1.5, "子端要细成一条线与主题相接");
    }

    // A floating topic drags its children with it, so a neighbour has to stay clear of the whole
    // subtree; measuring only the parent let a wide child end up underneath the next topic.
    #[test]
    fn settling_keeps_whole_subtrees_apart_not_just_the_topics() {
        let sheet = serde_json::json!({"class":"sheet","title":"t","rootTopic":{"id":"root","title":"Root","children":{
            "attached":[{"id":"a","title":"A"}],
            "detached":[
                {"id":"f1","title":"浮动一","position":{"x":120.,"y":0.},"children":{"attached":[
                    {"id":"f1a","title":"很多字的很宽的子主题"},{"id":"f1b","title":"另一半很宽的子主题"}]}},
                {"id":"f2","title":"浮动二","position":{"x":124.,"y":2.},"children":{"attached":[
                    {"id":"f2a","title":"同样很宽的子主题甲"},{"id":"f2b","title":"同样很宽的子主题乙"}]}}
            ]}}});
        let map = map_for(&sheet);
        let subtree = |root: &str| -> Vec<Rect> {
            let i = map.index_of(root).expect(root);
            let end = map.nodes[i].end.max(i + 1).min(map.nodes.len());
            map.nodes[i..end].iter().map(|n| n.rect).collect()
        };
        for left in subtree("f1") {
            for right in subtree("f2") {
                assert!(!left.intersects(right), "两个浮动主题的子树叠在一起了: {left:?} vs {right:?}");
            }
        }
    }

    fn tapered_sheet() -> Value {
        serde_json::json!({"class":"sheet","title":"t","style":{"properties":{"line-tapered":"tapered"}},
            "rootTopic":{"id":"root","title":"Root","children":{"attached":[
                {"id":"a","title":"子主题"},{"id":"b","title":"另一个"}]}}})
    }

    // Measured through `draw_edges` so the width the sheet asks for is what the brushes receive.
    fn painted_mesh_widths(map: &Map, z: f32) -> Vec<f32> {
        let b = map.bounds();
        let v = View { origin: pos2(120., 80.) - b.center().to_vec2() * z, z };
        let shapes = painted_shapes(|p| draw_edges(p, map, v));
        let mesh = shapes.iter().find_map(|s| if let egui::Shape::Mesh(m) = s { Some(m.clone()) } else { None }).expect("mesh");
        (0..mesh.vertices.len() / 2).map(|i| (mesh.vertices[i * 2].pos - mesh.vertices[i * 2 + 1].pos).length()).collect()
    }

    // The ribbon is built in map units from the sheet's line width, so zooming in must thicken it
    // once (screen width == map width * z), not twice.
    #[test]
    fn tapered_branches_thicken_once_per_zoom_level() {
        let map = map_for(&tapered_sheet());
        let one = painted_mesh_widths(&map, 1.);
        let two = painted_mesh_widths(&map, 2.);
        let ratio = two[0] / one[0];
        assert!((ratio - 2.0).abs() < 0.05, "放大一倍，楔形只应该粗一倍: {ratio}");
    }

    fn border_longest_stroke(pattern: &str) -> f32 {
        let mut sheet = serde_json::json!({"class":"sheet","title":"t","mindcraftHandDrawn":true,"rootTopic":{"id":"root","title":"Root","style":{"properties":{"border-line-pattern":pattern}}}});
        sheet["rootTopic"]["style"]["properties"]["border-line-pattern"] = serde_json::json!(pattern);
        let map = map_for(&sheet);
        let node = &map.nodes[0];
        let (r, radius, z) = (node.rect, 8., 1.);
        painted_shapes(|p| topic_body(p, node, r, radius, z))
            .into_iter()
            .map(|s| match s {
                egui::Shape::LineSegment { points, .. } => (points[0] - points[1]).length(),
                egui::Shape::Path(p) => p.points.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>(),
                _ => 0.,
            })
            .fold(0.0_f32, f32::max)
    }

    fn border_shape_count(pattern: &str) -> usize {
        let mut sheet = serde_json::json!({"class":"sheet","title":"t","mindcraftHandDrawn":true,"rootTopic":{"id":"root","title":"Root","style":{"properties":{"border-line-pattern":pattern}},"children":{"attached":[{"id":"a","title":"A","style":{"properties":{"border-line-pattern":pattern}}}]}}});
        sheet["rootTopic"]["style"]["properties"]["border-line-pattern"] = serde_json::json!(pattern);
        let map = map_for(&sheet);
        let node = &map.nodes[0];
        let (r, radius, z) = (node.rect, 8., 1.);
        painted_shapes(|p| topic_body(p, node, r, radius, z))
            .into_iter()
            .filter(|s| !matches!(s, egui::Shape::Rect(_)))
            .count()
    }

    #[test]
    fn hand_drawn_borders_keep_their_line_pattern() {
        let solid = border_shape_count("solid");
        let dash = border_shape_count("dash");
        assert!(dash > solid * 2, "手绘边框不能把虚线吃掉: solid={solid} dash={dash}");
        // …and no single stroke may run round the whole topic, which is what an unpatterned
        // outline would do.
        let longest = border_longest_stroke("dash");
        let perimeter = border_longest_stroke("solid");
        assert!(longest < perimeter * 0.9, "虚线应该被切成小段: longest={longest} solid={perimeter}");
    }

    fn painted_shapes(f: impl FnOnce(&egui::Painter)) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        let mut f = Some(f);
        let out = ctx.run(
            egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(240., 160.))), ..Default::default() },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let p = ui.painter().clone();
                    if let Some(f) = f.take() {
                        f(&p);
                    }
                });
            },
        );
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    fn painted_len(shapes: &[egui::Shape]) -> f32 {
        shapes
            .iter()
            .map(|s| match s {
                egui::Shape::Path(p) => p.points.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>(),
                egui::Shape::LineSegment { points, .. } => (points[1] - points[0]).length(),
                _ => 0.,
            })
            .sum()
    }

    // The inspector must never offer a branch option the renderer ignores — that is exactly how
    // "点了没反应" happens. Each table is checked against the codes the painter switches on.
    #[test]
    fn every_branch_option_in_the_inspector_is_handled_by_the_painter() {
        use crate::editor::format_sidebar::{BRANCHES, ENDPOINTS, PATTERNS};
        let classes = ["curve", "straight", "elbow", "roundedElbow", "bracket"];
        for (label, code) in BRANCHES {
            let short = code.rsplit('.').next().unwrap_or("");
            assert!(classes.contains(&short), "分支形状「{label}」({code}) 没有对应的渲染分支");
        }
        assert_eq!(BRANCHES.len(), classes.len(), "渲染分支与菜单项数量不一致，说明有一边漏了");
        let base = painted_shapes(|_| {}).len();
        let ends = ["none", "triangle", "dot", "square", "diamond", "bar", "circle"];
        for (label, code) in ENDPOINTS {
            let short = code.rsplit('.').next().unwrap_or("");
            assert!(ends.contains(&short), "终点「{label}」({code}) 没有对应的渲染分支");
            let drawn = painted_shapes(|p| draw_endpoint(p, pos2(120., 80.), 1., code, Stroke::new(2_f32, Color::BLACK), 1.)).len() - base;
            if short == "none" {
                assert_eq!(drawn, 0, "终点「{label}」不该画任何东西");
            } else {
                assert!(drawn >= 1, "终点「{label}」({code}) 什么都没画出来");
            }
        }
        for (label, code) in PATTERNS {
            let drawn = painted_shapes(|p| patterned_line(p, vec![pos2(10., 10.), pos2(210., 10.)], Stroke::new(2_f32, Color::BLACK), code, 1.)).len() - base;
            match *code {
                "none" => assert_eq!(drawn, 0, "线型「{label}」不该画线"),
                "solid" => assert_eq!(drawn, 1, "线型「{label}」应是一条连续的线"),
                _ => assert!(drawn > 3, "线型「{label}」({code}) 应画成多段虚线而不是一条实线"),
            }
        }
    }

    #[test]
    fn dash_patterns_keep_their_own_rhythm() {
        let pts = vec![pos2(0., 0.), pos2(220., 0.)];
        let run = |cycle: &[(f32, f32)]| dashed_polyline(&pts, Stroke::new(2_f32, Color::BLACK), cycle, 2.);
        let dash = run(&[(3.5, 2.)]);
        let expected = 220. * 3.5 / 5.5;
        assert!((painted_len(&dash) - expected).abs() < 8., "虚线覆盖长度 {:.1}，期望约 {expected:.1}", painted_len(&dash));
        let dot = run(&[(1., 2.)]);
        assert!(painted_len(&dot) < painted_len(&dash), "点线应比虚线更稀");
        let dash_dot = run(&[(7., 2.5), (1., 2.5)]);
        let dash_count = dash.len();
        let dash_dot_count = dash_dot.len();
        assert!(dash_dot_count > dash_count / 2, "点划线每周期有两段，不应比虚线少一半以上");
        assert_ne!(dash_count, dash_dot_count, "点划线必须与普通虚线区分开");
        assert!((painted_len(&dash_dot) - 220. * 8. / 13.).abs() < 10., "点划线覆盖率不对");
    }

    #[test]
    fn bracket_rail_sits_next_to_the_parent_and_siblings_share_it() {
        let a = 100.;
        let near = branch_rail(a, 260., 1., 1.);
        let far = branch_rail(a, 300., 1., 1.);
        assert_eq!(near, far, "同一父节点的兄弟必须共用同一条竖线，才会连成一个括号");
        assert!(near > a && near < 260.);
        assert!(branch_rail(a, 120., 1., 1.) < 120., "跨度很窄时竖线不能越过子主题边缘");
        assert!(branch_rail(a, 260., -1., 1.) < a, "左侧分支的竖线方向相反");
    }

    #[test]
    fn layout_cache_hits_on_pan_zoom_and_invalidates_on_edit_or_style() {
        let mut sheet = json!({
            "id": "s1",
            "rootTopic": {
                "id": "r",
                "title": "Root",
                "children": { "attached": [{"id": "a", "title": "Alpha"}, {"id": "b", "title": "Beta"}] }
            }
        });
        let doc = Document::demo();
        let mut canvas = Canvas::default();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut edit = None;
        let mut run = |s: &Value, c: &mut Canvas| {
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 600.))),
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = c.show(ui, s, "r", &mut edit, &doc);
                });
            });
        };
        run(&sheet, &mut canvas);
        assert_eq!(canvas.layout_builds, 1);

        // Panning & zooming must reuse the cached layout without rebuilding.
        canvas.pan += vec2(40., -20.);
        canvas.zoom = 1.4;
        run(&sheet, &mut canvas);
        run(&sheet, &mut canvas);
        assert_eq!(canvas.layout_builds, 1);

        // Editing a title invalidates the sheet hash and rebuilds once.
        sheet["rootTopic"]["children"]["attached"][0]["title"] = json!("Alpha Edited");
        run(&sheet, &mut canvas);
        assert_eq!(canvas.layout_builds, 2);

        // Changing layout/palette invalidates the cache.
        canvas.layout = 1;
        run(&sheet, &mut canvas);
        assert_eq!(canvas.layout_builds, 3);
    }

    #[test]
    fn drag_preview_does_not_corrupt_cached_layout_rects() {
        let sheet = json!({
            "id": "s1",
            "rootTopic": {
                "id": "r",
                "title": "Root",
                "children": { "attached": [{"id": "a", "title": "Alpha"}, {"id": "b", "title": "Beta"}] }
            }
        });
        let doc = Document::demo();
        let mut canvas = Canvas::default();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut edit = None;
        let mut run = |c: &mut Canvas, events: Vec<egui::Event>| {
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 600.))),
                events,
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = c.show(ui, &sheet, "a", &mut edit, &doc);
                });
            });
        };
        run(&mut canvas, vec![]);
        let orig_rect = canvas.cached_map_for(&sheet).unwrap().nodes[1].rect;
        let screen_a = View { origin: Pos2::new(450., 300.) + canvas.pan, z: canvas.zoom }.screen(orig_rect.center());

        // Start dragging node "a" across the canvas without releasing.
        run(&mut canvas, vec![
            egui::Event::PointerMoved(screen_a),
            egui::Event::PointerButton { pos: screen_a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ]);
        run(&mut canvas, vec![
            egui::Event::PointerMoved(screen_a + vec2(120., 80.)),
        ]);
        // Cached rect must remain unmutated after the drag preview frame ends.
        let after_drag_rect = canvas.cached_map_for(&sheet).unwrap().nodes[1].rect;
        assert_eq!(orig_rect, after_drag_rect);
        assert_eq!(canvas.layout_builds, 1);
    }

    #[test]
    fn large_3000_node_map_reuses_cache_on_subsequent_frames() {
        let mut children = Vec::with_capacity(3000);
        for i in 0..300 {
            let mut sub = Vec::with_capacity(9);
            for j in 0..9 {
                sub.push(json!({ "id": format!("n-{i}-{j}"), "title": format!("节点 {i}.{j}") }));
            }
            children.push(json!({
                "id": format!("b-{i}"),
                "title": format!("分支 {i}"),
                "children": { "attached": sub }
            }));
        }
        let sheet = json!({
            "id": "large-3k",
            "rootTopic": { "id": "root", "title": "3000 节点测试", "children": { "attached": children } }
        });
        let doc = Document::demo();
        let mut canvas = Canvas::default();
        let ctx = egui::Context::default();
        crate::interface::style(&ctx);
        let mut edit = None;
        let mut run = |c: &mut Canvas| {
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
                ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = c.show(ui, &sheet, "root", &mut edit, &doc);
                });
            });
        };
        run(&mut canvas);
        assert!(canvas.cached_map_for(&sheet).unwrap().nodes.len() >= 3000);
        assert_eq!(canvas.layout_builds, 1);
        canvas.pan += vec2(30., 15.);
        run(&mut canvas);
        run(&mut canvas);
        assert_eq!(canvas.layout_builds, 1);
    }
}
