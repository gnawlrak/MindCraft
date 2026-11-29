//! Built-in marker groups, single-group replacement rules, and procedural
//! geometric illustrations and stickers.
use super::{at, at_mut, Editor, Path};
use eframe::egui::{self, *};
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};
#[path = "custom_markers.rs"]
mod custom_markers;
pub(crate) use custom_markers::paint_document_marker;

const GROUPS: &[(&str, &[&str])] = &[
    ("标签", &["tag-red","tag-orange","tag-yellow","tag-green","tag-blue","tag-dark-purple","tag-grey"]),
    ("优先级", &["priority-1","priority-2","priority-3","priority-4","priority-5","priority-6","priority-7"]),
    ("任务", &["task-start","task-oct","task-3oct","task-half","task-5oct","task-7oct","task-done"]),
    ("旗帜", &["flag-red","flag-orange","flag-yellow","flag-green","flag-blue","flag-purple","flag-gray"]),
    ("星星", &["star-red","star-orange","star-yellow","star-green","star-blue","star-purple","star-gray"]),
    ("人像", &["people-red","people-orange","people-yellow","people-green","people-blue","people-purple","people-gray"]),
    ("符号", &["c_symbol_heart","c_symbol_like","c_symbol_dislike","symbol-pin","symbol-idea","symbol-lightning","c_symbol_hourglass","c_symbol_telephone","c_symbol_pen","c_symbol_music","symbol-entertainment","symbol-100","c_symbol_flight","symbol-run","symbol-exclam","symbol-question"]),
];

pub(crate) fn topic_markers(node: &Value) -> impl Iterator<Item = &str> {
    node["markers"].as_array().into_iter().flatten().filter_map(|m| m["markerId"].as_str())
}

pub(crate) fn legend_entries(sheet: &Value) -> Vec<(&str, String)> {
    if sheet["legend"]["visibility"] != "visible" { return vec![]; }
    fn visit<'a>(node: &'a Value, out: &mut std::collections::BTreeSet<&'a str>) {
        out.extend(topic_markers(node));
        for group in super::GROUPS { for child in super::kids(node, group) { visit(child, out); } }
    }
    let mut used=std::collections::BTreeSet::new();visit(&sheet["rootTopic"],&mut used);
    let mut ordered=Vec::new();
    for id in GROUPS.iter().flat_map(|(_, ids)|ids.iter().copied()) {if used.remove(id){ordered.push(id);}}
    ordered.extend(used);
    ordered.into_iter().map(|id|(id,sheet["legend"]["markers"][id]["name"].as_str().or_else(||custom_markers::definition(sheet,id)?["name"].as_str()).map(str::to_owned).unwrap_or_else(||marker_label(id)))).collect()
}

fn group(id: &str) -> Option<usize> {
    GROUPS.iter().position(|(_, ids)| ids.contains(&id)).or_else(|| match id {
        "priority-8"|"priority-9" => Some(1),
        "task-quarter"|"task-3quar"|"task-pause" => Some(2),
        _ => {
            let (kind, color) = id.split_once('-')?;
            if !matches!(color,"red"|"orange"|"yellow"|"green"|"blue"|"purple"|"grey"|"gray"|"dark-blue"|"dark-purple"|"dark-green"|"dark-gray") {return None;}
            match kind {"tag"=>Some(0),"flag"=>Some(3),"star"=>Some(4),"people"=>Some(5),_=>None}
        }
    })
}

fn color(hex: u32) -> Color32 { Color32::from_rgb((hex>>16) as u8,(hex>>8) as u8,hex as u8) }
fn marker_color(id: &str) -> Color32 {
    let val = id.split_once('-').map(|(_,v)|v).unwrap_or("");
    color(match val {"red"|"1"=>0xc94b58,"orange"|"2"=>0xd77732,"yellow"|"3"=>0xb6861a,"green"|"dark-green"|"4"=>0x268264,"blue"|"dark-blue"|"5"=>0x427bbb,"purple"|"dark-purple"|"6"=>0x8264ab,"gray"|"grey"|"dark-gray"|"7"=>0x747a82,_ if group(id)==Some(2)=>0x348674,_=>0x536d8a})
}
fn symbol(id:&str) -> (&str, char) {
    match id {"c_symbol_heart"=>("爱心",'\u{e0f5}'),"c_symbol_like"=>("赞同",'\u{e189}'),"c_symbol_dislike"=>("反对",'\u{e188}'),"symbol-pin"=>("图钉",'\u{e258}'),"symbol-idea"=>("灵感",'\u{e1c1}'),"symbol-lightning"=>("闪电",'\u{e1b3}'),"c_symbol_hourglass"=>("沙漏",'\u{e295}'),"c_symbol_telephone"=>("电话",'\u{e136}'),"c_symbol_pen"=>("笔",'\u{e132}'),"c_symbol_music"=>("音乐",'\u{e125}'),"symbol-entertainment"=>("娱乐",'\u{e29a}'),"symbol-100"=>("满分",'⑩'),"c_symbol_flight"=>("航班",'\u{e1dd}'),"symbol-run"=>("运动",'\u{e21d}'),"symbol-exclam"=>("注意",'\u{e07b}'),"symbol-question"=>("疑问",'\u{e082}'),_ =>(id,'\u{e182}')}
}
fn progress(id: &str) -> Option<u8> {
    Some(match id.strip_prefix("task-")? {"start"=>0,"oct"=>1,"quarter"=>2,"3oct"=>3,"half"=>4,"5oct"=>5,"3quar"=>6,"7oct"=>7,"done"=>8,_=>return None})
}
pub(crate) fn marker_label(id:&str) -> String {
    let Some(g)=group(id) else {return id.to_owned()};
    if let Some(p)=progress(id){return format!("任务进度 · {}%",f32::from(p)*12.5);}
    if g==6 {return symbol(id).0.to_owned();}
    let suffix=id.split_once('-').map(|(_,s)|s).unwrap_or(id);
    let tint=match suffix {"red"=>"红色","orange"=>"橙色","yellow"=>"黄色","green"=>"绿色","blue"=>"蓝色","dark-purple"|"purple"=>"紫色","grey"|"gray"=>"灰色","pause"=>"暂停",other=>other};
    format!("{} · {}",GROUPS[g].0,tint)
}
pub(crate) fn paint_marker(p:&Painter, rect:Rect, id:&str) {
    let c=rect.center(); let s=rect.width().min(rect.height()); let r=s*0.36; let ink=marker_color(id);
    if let Some(n)=progress(id) {
        p.circle_stroke(c,r,Stroke::new((s*0.09).max(0.7),ink));
        if n==8 {p.circle_filled(c,r,ink);p.line_segment([c+vec2(-r*0.5,0.),c+vec2(-r*0.1,r*0.4)],Stroke::new(s*0.09,Color32::WHITE));p.line_segment([c+vec2(-r*0.1,r*0.4),c+vec2(r*0.56,-r*0.48)],Stroke::new(s*0.09,Color32::WHITE));}
        else {for i in 0..n*4 {let point=|j:u8| {let a=std::f32::consts::TAU*f32::from(j)/32.; c+vec2(a.sin(),-a.cos())*r};p.add(Shape::convex_polygon(vec![c,point(i),point(i+1)],ink,Stroke::NONE));}}
        return;
    }
    let g=group(id);
    if g==Some(1) {p.rect_filled(Rect::from_center_size(c,Vec2::splat(s*0.87)),s*0.19,ink);p.text(c,Align2::CENTER_CENTER,id.trim_start_matches("priority-"),FontId::proportional(s*0.72),Color32::WHITE);return;}
    let glyph=match g {Some(0)=>'\u{e182}',Some(3)=>'\u{e0d6}',Some(4)=>'\u{e179}',Some(5)=>'\u{e19e}',Some(6)=>symbol(id).1,_=>'?' };
    let family=FontFamily::Name("lucide".into());
    if id=="symbol-100" {p.text(c,Align2::CENTER_CENTER,"100",FontId::proportional(s*0.52),ink);}
    else if glyph as u32 >= 0xe000 && p.fonts(|f| f.families().contains(&family)) {p.text(c,Align2::CENTER_CENTER,glyph,FontId::new(s*0.91,family),ink);}
    else {p.circle_stroke(c,r,Stroke::new(1.0_f32,ink));p.text(c,Align2::CENTER_CENTER,"?",FontId::proportional(s*0.7),ink);}
}

// Marker mutations touch only markerId records in the indicated built-in group.
// Other groups and unfamiliar extension data survive edits and round trips.
fn changed_markers(node:&Value,id:&str,remove:bool)->Option<Value> {
    if node.get("markers").is_some_and(|v|!v.is_array()) {return None;}
    let original=node["markers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let has=topic_markers(node).any(|m|m==id);
    if remove!=has {return None;}
    let mut next=original.to_vec();
    if remove {next.retain(|m|m["markerId"].as_str()!=Some(id));}
    else {let g=group(id)?;next.retain(|m|m["markerId"].as_str().and_then(group)!=Some(g));next.push(json!({"markerId":id}));}
    Some(Value::Array(next))
}

// Independent geometric print collection; the exact same pixels back the
// sidebar preview, canvas and embedded workbook member.
#[derive(Clone,Copy)]
struct Art {name:&'static str, group:&'static str, tags:&'static str, shape:u8, palette:[u32;3]}
const ARTS:&[Art]=&[
    Art{name:"晨光山谷",group:"山野",tags:"山 日出 nature mountain sunrise",shape:0,palette:[0xf1dcc2,0xb96d4c,0x4a6770]},
    Art{name:"林间小径",group:"山野",tags:"树 森林 forest trail",shape:1,palette:[0xe1ead6,0x89ac8d,0x355c52]},
    Art{name:"雪线",group:"山野",tags:"山 雪 mountain snow",shape:0,palette:[0xdcebf2,0x8babc4,0x516b8c]},
    Art{name:"松林",group:"山野",tags:"树 森林 pine",shape:1,palette:[0xf3e3bf,0xb09962,0x687849]},
    Art{name:"夜航",group:"海岸",tags:"舟 船 海 moon sea ocean boat",shape:2,palette:[0x637d95,0xd3b786,0x29495d]},
    Art{name:"潮汐",group:"海岸",tags:"波浪 海 water waves",shape:3,palette:[0xdcecec,0x83b8bf,0x447587]},
    Art{name:"白帆",group:"海岸",tags:"帆船 sail sun boat",shape:2,palette:[0xf2e4cf,0xe7b36d,0x577d87]},
    Art{name:"晚潮",group:"海岸",tags:"落日 海浪 sunset waves",shape:3,palette:[0xf1c6ac,0xdd917e,0x716c88]},
    Art{name:"指南针",group:"旅行",tags:"",shape:4,palette:[0xf4e9d5,0xc66d58,0x36546a]},
    Art{name:"帆船",group:"旅行",tags:"",shape:5,palette:[0xf2dcba,0xce7157,0x396d83]},
    Art{name:"笔记本",group:"文具",tags:"",shape:6,palette:[0xf8e6be,0x71a698,0x385d60]},
    Art{name:"铅笔",group:"文具",tags:"",shape:7,palette:[0xe5be88,0xc98b49,0x5c6171]},
];
impl Art {
    fn sticker(self)->bool {self.shape>=4}
    fn dimensions(self)->(u32,u32) {if self.sticker(){(80,80)}else{(160,100)}}
    fn pixels(self)->RgbaImage {
        let (w,h)=self.dimensions(); let [sky,mid,ink]=self.palette;
        // Work at double resolution for transparent and diagonal edges.
        let im=RgbaImage::from_fn(w*2,h*2, |px,py| {
            let x=(px as f32+0.5)/(2*w) as f32;let y=(py as f32+0.5)/(2*h) as f32;
            let disk=|cx:f32,cy:f32,r:f32| ((x-cx)*w as f32/h as f32).powi(2)+(y-cy).powi(2)<r*r;
            let tree=|cx:f32,base:f32,height:f32| y<base && y>base-height && (x-cx).abs()<(y-base+height)*0.45;
            let hue=match self.shape {
                0=>if y>0.66+(x-0.67).abs()*0.45 {ink} else if y>0.28+(x-0.29).abs()*1.08||y>0.48+(x-0.84).abs()*0.73 {mid} else if disk(0.71,0.28,0.125){0xfff2d4}else{sky},
                1=>if tree(0.66,0.9,0.7)||tree(0.25,0.89,0.51)||y>0.9-x*0.04 {ink}else if tree(0.41,0.83,0.52)||tree(0.87,0.85,0.55)||y>0.82+x*0.03{mid}else{sky},
                2=>if y>0.75+(x*9.).sin()*0.024 || ((0.60..0.73).contains(&y)&&(x-0.52).abs()<0.17-(y-0.6)*0.5){ink}else if (0.23..0.58).contains(&y)&&x<0.53&&x>0.53-(y-0.23)*0.46{0xfff2d4}else if disk(0.22,0.29,0.12){mid}else{sky},
                3=>if y>0.70+0.08*(x*6.+1.7).sin(){ink}else if y>0.5+0.08*(x*7.).sin(){mid}else if disk(0.67,0.25,0.12){0xfff2d4}else{sky},
                4=>if disk(0.5,0.5,0.41){if !disk(0.5,0.5,0.35){ink}else if (x-0.5+(y-0.5)*0.32).abs()<(0.29-(y-0.5).abs())*0.42{if y<0.5{mid}else{ink}}else{sky}}else{return Rgba([0;4])},
                5=>if y>0.62&&y<0.82&&(x-0.5).abs()<0.41-(y-0.62)*0.73{ink}else if x<0.51&&x>0.51-(y-0.10)*0.72&&y<0.59{mid}else if x>0.54&&x<0.54+(y-0.21)*0.64&&y<0.59{sky}else{return Rgba([0;4])},
                6=>if (0.17..0.85).contains(&x)&&(0.09..0.91).contains(&y){if x<0.26||y>0.86{ink}else if (0.35..0.74).contains(&x)&&((0.34..0.39).contains(&y)||(0.46..0.5).contains(&y)){sky}else{mid}}else{return Rgba([0;4])},
                _=>{let t=(x-y+1.)*0.5;let s=(x+y-1.).abs();if (0.09..0.85).contains(&t)&&s<0.16_f32.min((t-0.09)*1.4){if t<0.17||t>0.76{ink}else if t<0.27{sky}else{mid}}else{return Rgba([0;4])}}
            };Rgba([(hue>>16) as u8,(hue>>8) as u8,hue as u8,255])
        });image::imageops::resize(&im,w,h,image::imageops::FilterType::Triangle)
    }
}

#[derive(Default,Clone)]
struct Browser { category:usize, detail:Option<&'static str>, query:String }

#[derive(Clone,Debug,PartialEq)]
pub(crate) enum SidebarAsset {Marker(String), Art(&'static str), Custom(custom_markers::CustomAsset)}

fn marker_button(ui:&mut Ui,id:&str,active:bool,side:f32) -> Response {
    let label=marker_label(id);
    let r=ui.add_sized([side,side],Button::new("").frame(false).selected(active).sense(Sense::click_and_drag()));
    r.dnd_set_drag_payload(SidebarAsset::Marker(id.into()));
    r.widget_info(||WidgetInfo::selected(WidgetType::Button,ui.is_enabled(),active,&label));
    if active||r.hovered()||r.has_focus() {
        let dark = ui.visuals().dark_mode;
        let fill = if active {
            if dark { Color32::from_rgb(52, 74, 114) } else { color(0xe2edfb) }
        } else if dark {
            Color32::from_rgb(56, 61, 72)
        } else {
            color(0xf0f2f5)
        };
        ui.painter().rect_filled(r.rect, 4., fill);
    }
    paint_marker(ui.painter(),r.rect.shrink(2.),id);
    r.on_hover_text(label)
}

fn art_button(ui:&mut Ui,art:Art,width:f32) -> Response {
    let key=Id::new(("mindcraft-art-preview",art.name));
    let texture=ui.data(|d|d.get_temp::<TextureHandle>(key)).unwrap_or_else(||{
        let px=art.pixels();let im=ColorImage::from_rgba_unmultiplied([px.width() as usize,px.height() as usize],px.as_raw());
        let tex=ui.ctx().load_texture(art.name,im,TextureOptions::LINEAR);
        ui.data_mut(|d|d.insert_temp(key,tex.clone()));tex
    });
    let h=if art.sticker(){width}else{width*0.625};
    let r=ui.add(ImageButton::new((texture.id(),vec2(width,h))).frame(true).sense(Sense::click_and_drag()));
    r.dnd_set_drag_payload(SidebarAsset::Art(art.name));
    r.widget_info(||WidgetInfo::labeled(WidgetType::Button,ui.is_enabled(),art.name));r.on_hover_text(art.name)
}

impl Editor {
    pub(super) fn drop_asset(&mut self, target:String,asset:SidebarAsset) {
        if self.path_to(&target).is_none(){return;} self.rel=None;self.pick(target);
        match asset{SidebarAsset::Marker(id)=>self.change_marker(&id,false),SidebarAsset::Art(name)=>if let Some(a)=ARTS.iter().find(|a|a.name==name){self.set_art(*a);},SidebarAsset::Custom(asset)=>if let Err(e)=self.use_custom_asset(&asset){self.message=e;}}
    }
    fn marker_paths(&self)->Vec<Path> {self.selection_ids().iter().filter_map(|id|self.path_to(id)).collect()}

    fn change_marker(&mut self,id:&str,remove:bool) {
        let patches:Vec<_>=self.marker_paths().into_iter().filter_map(|path| {
            let markers=changed_markers(at(self.root(),&path),id,remove)?;Some((path,markers))
        }).collect();
        if !patches.is_empty(){self.mark();for (p,v) in patches {at_mut(self.root_mut(),&p)["markers"]=v;}}
    }

    fn set_art(&mut self,art:Art) {
        let paths=self.marker_paths(); if paths.is_empty(){return;}
        let Ok(src)=self.doc.embed_art(art.pixels()) else {self.message="无法嵌入图片".into();return;};
        let paths:Vec<_>=paths.into_iter().filter(|p| {let n=at(self.root(),p);n.get("image").is_none_or(Value::is_object)&&n["image"]["src"]!=src}).collect();
        if paths.is_empty(){return;}
        self.mark();let (w,h)=art.dimensions();
        for p in paths {let img=&mut at_mut(self.root_mut(),&p)["image"];img["src"]=json!(src);img["width"]=json!(w);img["height"]=json!(h);}
    }

    fn marker_groups(&mut self,ui:&mut Ui) {
        if !self.outline {
            let visible=self.sheet()["legend"]["visibility"]=="visible";
            let valid=self.sheet().get("legend").is_none_or(Value::is_object);
            let label=if visible{"隐藏图例"}else{"显示图例"};
            if ui.add_enabled_ui(valid,|ui|ui.add_sized([ui.available_width(),26.],Button::new(label))).inner.on_hover_text("显示画布使用的标记及其含义").clicked(){
                self.mark();self.doc.sheets[self.index]["legend"]["visibility"]=json!(if visible{"hidden"}else{"visible"});
            }
            ui.separator();
        }
        ScrollArea::vertical().id_salt("marker-panel-scroll").show(ui,|ui| {
            for &(name,ids) in GROUPS {
                egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),ui.make_persistent_id(("marker-group",name)),true)
                    .show_header(ui,|ui|ui.strong(name)).body_unindented(|ui|{
                        let w=ui.available_width(); let side=(w/7.).clamp(16.,26.);
                        for row in ids.chunks(7){ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x=((w-side*7.)/6.).max(0.);
                            for &id in row {
                                let active=topic_markers(self.node()).any(|s|s==id);
                                let r=marker_button(ui,id,active,side);
                                if r.clicked(){self.change_marker(id,false);}
                                r.context_menu(|ui|{if ui.button("移除此标记").clicked(){self.change_marker(id,true);ui.close_menu();}});
                            }
                        });}
                    });
                ui.add_space(4.);
            }
            custom_markers::panel(self,ui);
            // Also expose removal by name for unfamiliar and legacy IDs.
            let current:Vec<_>=topic_markers(self.node()).map(str::to_owned).collect();
            if !current.is_empty(){ui.separator();ui.menu_button("移除标记",|ui|{for id in current{let label=custom_markers::definition(self.sheet(),&id).and_then(|m|m["name"].as_str()).map(str::to_owned).unwrap_or_else(||marker_label(&id));if ui.button(label).clicked(){self.change_marker(&id,true);ui.close_menu();}}});}
        });
    }

    fn art_gallery(&mut self,ui:&mut Ui,b:&mut Browser,stickers:bool) {
        let groups=if stickers{["旅行","文具"]}else{["山野","海岸"]};
        if stickers {
            ui.horizontal(|ui|{ui.label("类别");ComboBox::from_id_salt("sticker-category").selected_text(["全部",groups[0],groups[1]][b.category]).show_ui(ui,|ui|{for (i,name) in ["全部",groups[0],groups[1]].iter().enumerate(){ui.selectable_value(&mut b.category,i,*name);}});});
        }else{ui.add(TextEdit::singleline(&mut b.query).hint_text("搜索插画").desired_width(f32::INFINITY));}
        ui.separator();
        let q=b.query.trim().to_lowercase();
        if !stickers {if let Some(g)=b.detail {if ui.button(format!("‹  {g}")).on_hover_text("返回全部插画").clicked(){b.detail=None;}}}
        let mode=(stickers,b.category,b.detail,!q.is_empty());
        ScrollArea::vertical().id_salt(("art-scroll",mode)).show(ui,|ui| {
            let mut found=false;
            for (i,name) in groups.into_iter().enumerate(){
                if stickers && b.category!=0 && b.category!=i+1 || !stickers && b.detail.is_some_and(|g|g!=name) {continue;}
                let items:Vec<_>=ARTS.iter().copied().filter(|a|a.group==name && (stickers||q.is_empty()||format!("{} {} {}",a.name,a.tags,a.group).contains(&q))).collect();
                if items.is_empty(){continue;} found=true;
                let draw=|ui:&mut Ui,limit:usize,editor:&mut Self|{
                    let w=if stickers{40.}else{((ui.available_width()-30.)/3.).clamp(28.,80.)};
                    let cols=if stickers{4}else{3};let available=ui.available_width();
                    for row in items[..items.len().min(limit)].chunks(cols){ui.horizontal(|ui|{ui.spacing_mut().item_spacing.x=((available-(w+4.)*cols as f32)/(cols-1) as f32).max(0.);ui.spacing_mut().button_padding=Vec2::splat(2.);for &item in row{if art_button(ui,item,w).clicked(){editor.set_art(item);}}});}
                };
                if stickers {egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),ui.make_persistent_id(("sticker-group",name)),true).show_header(ui,|ui|ui.strong(name)).body_unindented(|ui|draw(ui,usize::MAX,self));}
                else if b.detail.is_none()&&q.is_empty(){if ui.add_sized([ui.available_width(),25.],Button::new(format!("{name}    {}  ›",items.len())).frame(false)).clicked(){b.detail=Some(name);}draw(ui,3,self);}
                else{if b.detail.is_none(){ui.strong(name);}draw(ui,usize::MAX,self);}
                ui.add_space(8.);
            }
            if !found{ui.weak("未找到结果");}
        });
    }

    pub fn marker_sidebar(&mut self,ui:&mut egui::Ui) {
        let key=ui.make_persistent_id(("marker-tabs",self.doc.resource_id));
        let mut b=ui.data(|d|d.get_temp::<Browser>(key)).unwrap_or_default();
        self.marker_tab=crate::interface::sidebar_tabs(ui,&["标记","插画","贴纸"],self.marker_tab);
        ui.separator();
        let tab=self.marker_tab;
        if tab==0{self.marker_groups(ui);}else{self.art_gallery(ui,&mut b,tab==2);}
        ui.data_mut(|d|d.insert_temp(key,b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sticker_tab_pointer_click_embeds_the_previewed_image() {
        let mut editor=Editor::new(None,None);let ctx=egui::Context::default();
        let mut frame=|events|ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(270.,680.))),events,..Default::default()},|ctx|{
            CentralPanel::default().show(ctx,|ui|editor.marker_sidebar(ui));
        });
        let click=|pos:Pos2|vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE},Event::PointerButton{pos,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}];
        let first=frame(vec![]);
        let tab=first.shapes.iter().find_map(|s|match &s.shape{Shape::Text(t) if t.galley.text()=="贴纸"=>Some(t.pos+t.galley.size()*0.5),_=>None}).unwrap();
        frame(click(tab));let gallery=frame(vec![]);
        let tile=gallery.shapes.iter().find_map(|s|match &s.shape{Shape::Rect(r) if r.fill_texture_id()!=TextureId::default()=>Some(r.rect.center()),Shape::Mesh(m) if m.texture_id!=TextureId::default()=>Some(m.calc_bounds().center()),_=>None}).expect("sticker image tile");
        frame(click(tile));let src=editor.root()["image"]["src"].as_str().unwrap();
        let member=crate::document::Document::image_member(src).unwrap();
        assert_eq!(editor.doc.image_job(member).unwrap()().unwrap(),ARTS[8].pixels());
    }
    #[test]
    fn visible_legend_uses_custom_names_and_collapses_repeated_markers() {
        let mut sheet=json!({"rootTopic":{"markers":[{"markerId":"flag-red"}],"children":{"attached":[{"markers":[{"markerId":"flag-red"},{"markerId":"tag-blue"}]}]}},"legend":{"visibility":"visible","markers":{"flag-red":{"name":"交付"}}}});
        assert_eq!(legend_entries(&sheet),[("tag-blue",marker_label("tag-blue")),("flag-red","交付".into())]);
        sheet["legend"]["visibility"]=json!("hidden");assert!(legend_entries(&sheet).is_empty());
    }
    #[test]
    fn replacing_marker_across_selection_preserves_unknowns_and_undo() {
        let mut e=Editor::new(None,None);let child=e.root()["children"]["attached"][0]["id"].as_str().unwrap().to_owned();e.selection.push(child);
        e.root_mut()["markers"]=json!([{"markerId":"legacy-x","metadata":45},{"markerId":"priority-9"}]);
        let before=e.sheet().clone();e.change_marker("priority-2",false);let after=e.sheet().clone();
        assert_eq!(e.root()["markers"],json!([{"markerId":"legacy-x","metadata":45},{"markerId":"priority-2"}]));
        assert_eq!(e.root()["children"]["attached"][0]["markers"][0]["markerId"],"priority-2");
        e.change_marker("priority-2",false);e.history(true);assert_eq!(e.sheet(),&before);e.history(false);assert_eq!(e.sheet(),&after);
        e.change_marker("priority-2",true);assert_eq!(e.root()["markers"],json!([{"markerId":"legacy-x","metadata":45}]));
    }
    #[test]
    fn sticker_is_a_native_image_and_undo_restores_previous_image() {
        let mut e=Editor::new(None,None);e.root_mut()["image"]=json!({"src":"xap:resources/old.jpg","align":"left","unknown":1});
        let before=e.root()["image"].clone();e.set_art(ARTS[8]);let img=e.root()["image"].clone();assert_eq!(img["align"],"left");assert_eq!(img["unknown"],1);
        let key=crate::document::Document::image_member(img["src"].as_str().unwrap()).unwrap();assert_eq!(e.doc.image_job(key).unwrap()().unwrap(),ARTS[8].pixels());
        e.history(true);assert_eq!(e.root()["image"],before);e.history(false);assert_eq!(e.root()["image"],img);
    }
}
