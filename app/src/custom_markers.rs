//! Local custom marker library (`v1 library.json`, UUIDv4 keys,
//! `resources/<UUID>.<ext>`), 20 MiB input limit, 160 px max edge PNG
//! normalization, and lowercase SHA-256 content-addressed embedding in
//! `.xmind` workbooks (`customMarkerGroups` and topic `markerId` references).
use super::{at, at_mut, topic_markers, Editor};
use crate::document::Document;
use eframe::egui::{self, *};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::{Cursor,Read,Write}, path::{Path,PathBuf}, sync::{Arc,Mutex}, time::{SystemTime,UNIX_EPOCH}};

type Result<T> = std::result::Result<T,String>;
const INPUT_LIMIT:u64=20*1024*1024;
const INDEX_LIMIT:u64=4*1024*1024;
fn err(e:impl std::fmt::Display)->String{e.to_string()}
fn read_file(path:&Path,max:u64)->Result<Vec<u8>> {
    let f=fs::File::open(path).map_err(err)?;let mut bytes=Vec::new();f.take(max+1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64>max {Err("文件超出大小限制".into())}else{Ok(bytes)}
}
fn uuid()->Result<String> {
    let mut b=[0u8;16];
    #[cfg(unix)] fs::File::open("/dev/urandom").and_then(|mut f|f.read_exact(&mut b)).map_err(err)?;
    #[cfg(windows)] {#[link(name="bcrypt")] extern "system" {fn BCryptGenRandom(h:*mut std::ffi::c_void,b:*mut u8,n:u32,flags:u32)->i32;}
        if unsafe{BCryptGenRandom(std::ptr::null_mut(),b.as_mut_ptr(),16,2)}<0{return Err("无法生成标记 ID".into());}}
    b[6]=(b[6]&15)|64;b[8]=(b[8]&63)|128;
    let h=b.iter().map(|x|format!("{x:02x}")).collect::<String>();Ok(format!("{}-{}-{}-{}-{}",&h[..8],&h[8..12],&h[12..16],&h[16..20],&h[20..]))
}

// Hash stored bytes, including ancillary PNG chunks, not just decoded pixels.
fn sha256(bytes:&[u8])->String {
    const K:[u32;64]=[0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    let mut h=[0x6a09e667u32,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut msg=bytes.to_vec();msg.push(128);while msg.len()%64!=56{msg.push(0)}msg.extend_from_slice(&((bytes.len() as u64)*8).to_be_bytes());
    for block in msg.chunks_exact(64){let mut w=[0u32;64];for (i,b) in block.chunks_exact(4).enumerate(){w[i]=u32::from_be_bytes(b.try_into().unwrap());}
        for i in 16..64{let x=w[i-15];let y=w[i-2];w[i]=w[i-16].wrapping_add(x.rotate_right(7)^x.rotate_right(18)^(x>>3)).wrapping_add(w[i-7]).wrapping_add(y.rotate_right(17)^y.rotate_right(19)^(y>>10));}
        let mut v=h;for i in 0..64{let [a,b,c,d,e,f,g,z]=v;let t=z.wrapping_add(e.rotate_right(6)^e.rotate_right(11)^e.rotate_right(25)).wrapping_add((e&f)^(!e&g)).wrapping_add(K[i]).wrapping_add(w[i]);let u=(a.rotate_right(2)^a.rotate_right(13)^a.rotate_right(22)).wrapping_add((a&b)^(a&c)^(b&c));v=[t.wrapping_add(u),a,b,c,d.wrapping_add(t),e,f,g];}
        for (x,y) in h.iter_mut().zip(v){*x=x.wrapping_add(y);}}
    h.iter().map(|v|format!("{v:08x}")).collect()
}

fn decode(bytes:&[u8])->Result<image::DynamicImage>{
    let mut reader=image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(err)?;
    if !matches!(reader.format(),Some(image::ImageFormat::Png|image::ImageFormat::Jpeg)){return Err("支持 PNG 和 JPEG 图片".into());}
    let mut limits=image::Limits::default();limits.max_image_width=Some(8192);limits.max_image_height=Some(8192);limits.max_alloc=Some(96*1024*1024);reader.limits(limits);reader.decode().map_err(err)
}
fn normalized(bytes:Vec<u8>)->Result<Vec<u8>> {
    let im=decode(&bytes)?;let small=im.width()<=160&&im.height()<=160;
    if small && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len()<=8*1024*1024{return Ok(bytes)}
    let im=if small{im}else{im.thumbnail(160,160)};let mut out=Cursor::new(Vec::new());im.write_to(&mut out,image::ImageFormat::Png).map_err(err)?;Ok(out.into_inner())
}

fn app_root(isolated:bool)->Option<PathBuf>{
    if cfg!(test) {return None;}
    if let Some(path)=std::env::var_os("MINDCRAFT_MARKER_LIBRARY"){return Some(PathBuf::from(path)).filter(|p|p.is_absolute());}
    if isolated{return None;}
    let home=||std::env::var_os("HOME").map(PathBuf::from);
    let base=if cfg!(target_os="macos"){home()?.join("Library/Application Support")}else if cfg!(windows){PathBuf::from(std::env::var_os("LOCALAPPDATA")?)}else{std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(||home().map(|h|h.join(".local/share")))?};
    Some(base.join("Branchbook/markers"))
}
fn empty_index()->Value{json!({"version":1,"groups":[],"markers":{}})}
fn now()->u64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
fn array(v:&Value)->&[Value]{v.as_array().map(Vec::as_slice).unwrap_or_default()}
fn name(v:&Value)->&str{v["name"].as_str().unwrap_or("未命名")}

struct Library { root:Option<PathBuf>, index:Value, textures:HashMap<String,Option<TextureHandle>>, draft:Option<Draft>, warning:Option<String> }
enum Draft { New(String), RenameGroup(String,String), RenameMarker(String,String) }
impl Library {
    fn load(root:Option<PathBuf>)->Self{
        let index=root.as_deref().map(Self::read_index).unwrap_or_else(||Ok(empty_index()));
        let warning=index.as_ref().err().cloned();Self{root,index:index.unwrap_or_else(|_|empty_index()),textures:HashMap::new(),draft:None,warning}
    }
    fn read_index(root:&Path)->Result<Value>{
        let p=root.join("library.json");if !p.try_exists().map_err(err)?{return Ok(empty_index())}
        let v:Value=serde_json::from_slice(&read_file(&p,INDEX_LIMIT)?).map_err(err)?;
        if v["version"]!=1||!v["groups"].is_array()||!v["markers"].is_object() {return Err("无法识别标记库版本或结构".into());}Ok(v)
    }
    fn save(&mut self,v:Value)->Result<()> {
        let root=self.root.as_ref().ok_or("当前会话未启用本地标记库")?;fs::create_dir_all(root).map_err(err)?;
        if Self::read_index(root)?!=self.index{return Err("标记库已在其他窗口更改，请重新载入".into());}
        let tmp=root.join(format!(".{}.tmp",uuid()?));let body=serde_json::to_vec_pretty(&v).map_err(err)?;
        if body.len() as u64>INDEX_LIMIT{return Err("标记库索引过大".into())}
        let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp).map_err(err)?;f.write_all(&body).and_then(|_|f.sync_all()).map_err(err)?;drop(f);
        fs::rename(&tmp,root.join("library.json")).map_err(err)?;self.index=v;Ok(())
    }
    fn new_group(&mut self,label:&str)->Result<String>{let id=uuid()?;let mut v=self.index.clone();v["groups"].as_array_mut().unwrap().push(json!({"id":id,"name":label,"markerIds":[]}));self.save(v)?;Ok(id)}
    fn group_mut<'a>(v:&'a mut Value,id:&str)->Result<&'a mut Value>{v["groups"].as_array_mut().unwrap().iter_mut().find(|g|g["id"]==id).ok_or_else(||"标记组不存在".into())}
    fn rename(&mut self,id:&str,label:&str,is_group:bool)->Result<()> {let mut v=self.index.clone();let x=if is_group{Self::group_mut(&mut v,id)?}else{v["markers"].get_mut(id).filter(|m|m.is_object()).ok_or("标记不存在")?};x["name"]=json!(label);self.save(v)}
    fn import(&mut self,group:&str,path:&Path)->Result<String>{
        let png=normalized(read_file(path,INPUT_LIMIT)?)?;let id=uuid()?;let mut v=self.index.clone();let ids=Self::group_mut(&mut v,group)?["markerIds"].as_array_mut().ok_or("无效的标记组")?;ids.push(json!(id));
        let rel=format!("resources/{id}.png");let root=self.root.as_ref().ok_or("未配置本地标记库")?;let dest=root.join(&rel);fs::create_dir_all(root.join("resources")).map_err(err)?;
        let label=path.file_stem().and_then(|s|s.to_str()).filter(|s|!s.is_empty()).unwrap_or("标记");v["markers"][&id]=json!({"id":id,"name":label,"resourcePath":rel,"createdAt":now()});
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&dest).map_err(err)?;let written=f.write_all(&png).and_then(|_|f.sync_all()).map_err(err);drop(f);
        if let Err(e)=written.and_then(|_|self.save(v)){let _=fs::remove_file(dest);return Err(e);}Ok(id)
    }
    fn relocate(&mut self,id:&str,dest:Option<&str>)->Result<()> {
        let mut v=self.index.clone();if !v["markers"][id].is_object(){return Err("标记不存在".into());}
        if let Some(to)=dest{let _=Self::group_mut(&mut v,to)?;}
        for g in v["groups"].as_array_mut().unwrap(){if let Some(ids)=g["markerIds"].as_array_mut(){ids.retain(|m|m!=id);}}
        if let Some(to)=dest{Self::group_mut(&mut v,to)?["markerIds"].as_array_mut().ok_or("无效的标记组")?.push(json!(id));}else{v["markers"].as_object_mut().unwrap().remove(id);}
        let retired=dest.is_none().then(||self.resource_path(id).ok()).flatten();self.save(v)?;if let Some(p)=retired{let _=fs::remove_file(p);self.textures.remove(id);}Ok(())
    }
    fn delete_group(&mut self,id:&str)->Result<()> {
        let mut v=self.index.clone();let ids=array(&Self::group_mut(&mut v,id)?["markerIds"]).to_vec();v["groups"].as_array_mut().unwrap().retain(|g|g["id"]!=id);
        let mut retire=vec![];for key in ids.iter().filter_map(Value::as_str){if array(&v["groups"]).iter().any(|g|array(&g["markerIds"]).iter().any(|m|m==key)){continue;}
            if let Ok(p)=self.resource_path(key){retire.push((key,p));}v["markers"].as_object_mut().unwrap().remove(key);}
        self.save(v)?;for (key,p) in retire{let _=fs::remove_file(p);self.textures.remove(key);}Ok(())
    }
    fn resource_path(&self,id:&str)->Result<PathBuf>{
        if id.is_empty()||!id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'){return Err("无效的标记 ID".into());}
        let rel=self.index["markers"][id]["resourcePath"].as_str().ok_or("缺少标记资源")?;
        if !["png","jpg","jpeg"].iter().any(|ext|rel==format!("resources/{id}.{ext}")){return Err("不支持的标记资源路径".into());}Ok(self.root.as_ref().ok_or("未配置标记库")?.join(rel))
    }
    fn payload(&self,group:&str,id:&str)->Result<CustomAsset>{
        let v=&self.index["markers"][id];let bytes=normalized(read_file(&self.resource_path(id)?,INPUT_LIMIT)?)?;
        Ok(CustomAsset{group:group.into(),id:id.into(),name:name(v).into(),png:Arc::new(bytes)})
    }
    fn thumbnail(&mut self,ctx:&Context,id:&str)->Option<TextureHandle>{
        if let Some(t)=self.textures.get(id){return t.clone();}let tex=self.resource_path(id).ok().and_then(|p|read_file(&p,INPUT_LIMIT).ok()).and_then(|b|decode(&b).ok()).map(|im|{
            let px=im.thumbnail(64,64).into_rgba8();ctx.load_texture("local marker",ColorImage::from_rgba_unmultiplied([px.width() as usize,px.height() as usize],px.as_raw()),TextureOptions::LINEAR)
        });self.textures.insert(id.to_owned(),tex.clone());tex
    }
}

#[derive(Clone,Debug,PartialEq)]
pub(crate) struct CustomAsset {group:String,id:String,name:String,png:Arc<Vec<u8>>}
pub(crate) fn definition<'a>(sheet:&'a Value,id:&str)->Option<&'a Value>{array(&sheet["customMarkerGroups"]).iter().flat_map(|g|array(&g["markers"])).find(|m|m["id"]==id)}
impl Editor {
    pub(super) fn use_custom_asset(&mut self,asset:&CustomAsset)->Result<()> {
        let key=&asset.id;let sheet=self.sheet();if sheet.get("customMarkerGroups").is_some_and(|v|!v.is_array()){return Err("未知的工作簿标记组格式".into());}
        let mut groups=sheet.get("customMarkerGroups").cloned().unwrap_or(json!([]));
        let valid:Vec<_>=self.marker_paths().into_iter().filter(|p|at(self.root(),p).get("markers").is_none_or(Value::is_array)).collect();
        if valid.is_empty(){return Ok(());}
        let paths:Vec<_>=valid.into_iter().filter(|p|!topic_markers(at(self.root(),p)).any(|s|s==key)).collect();
        let needs_definition=!array(&groups).iter().filter(|g|g["id"]==asset.group).any(|g|array(&g["markers"]).iter().any(|m|m["id"]==asset.id));
        if paths.is_empty()&&!needs_definition{return Ok(());}
        // A document owns its snapshot; library edits never replace a foreign
        // or previously embedded record sharing this UUID.
        if needs_definition{let groups=groups.as_array_mut().unwrap();let n=groups.iter().position(|g|g["id"]==asset.group).unwrap_or_else(||{groups.push(json!({"id":asset.group,"markers":[]}));groups.len()-1});
            let list=groups[n]["markers"].as_array_mut().ok_or("未知的工作簿标记成员格式")?;
            let src=self.doc.embed_marker_png(&sha256(&asset.png),(*asset.png).clone())?;list.push(json!({"id":key,"name":asset.name,"resource":src}));self.doc.register_marker_def(self.index,&asset.group,key);}
        self.mark();self.doc.sheets[self.index]["customMarkerGroups"]=groups;for p in paths{let n=at_mut(self.root_mut(),&p);if n.get("markers").is_none(){n["markers"]=json!([]);}n["markers"].as_array_mut().unwrap().push(json!({"markerId":key}));}Ok(())
    }
}

fn thumb(p:&Painter,r:Rect,t:&TextureHandle){let size=t.size_vec2();let scale=(r.width()/size.x).min(r.height()/size.y);p.image(t.id(),Rect::from_center_size(r.center(),size*scale),Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);}

// One decode in flight per UI context. Workbooks with identical marker IDs
// may contain different pictures, so the key also identifies the workbook.
#[derive(Default)]
struct Images { busy:bool, textures:std::collections::VecDeque<((u64,String),Option<TextureHandle>)> }
pub(crate) fn paint_document_marker(p:&Painter,r:Rect,id:&str,sheet:&Value,doc:&Document){
    let member=definition(sheet,id).and_then(|m|m["resource"].as_str()).and_then(Document::image_member);
    if let Some(member)=member {
        let slot=Id::new("mindcraft-custom-workbook-icons");let ctx=p.ctx();
        let state=ctx.data_mut(|d|d.get_temp_mut_or_default::<Arc<Mutex<Images>>>(slot).clone());
        let key=(doc.resource_id,member.to_owned());let mut cache=state.lock().unwrap();
        if let Some((_,tex))=cache.textures.iter().find(|(k,_)|k==&key){if let Some(t)=tex{thumb(p,r,t);return;}}
        else if !cache.busy {if let Some(job)=doc.image_job(member){cache.busy=true;let state=state.clone();let ctx=ctx.clone();std::thread::spawn(move||{
            let t=job().map(|px|ctx.load_texture("workbook marker",ColorImage::from_rgba_unmultiplied([px.width() as usize,px.height() as usize],px.as_raw()),TextureOptions::LINEAR));
            let mut c=state.lock().unwrap();if c.textures.len()>=128{c.textures.pop_front();}c.textures.push_back((key,t));c.busy=false;drop(c);ctx.request_repaint();
        });}}
    }
    super::paint_marker(p,r,id);
}

enum Action {Import(String),Move(String,String),Remove(String),DeleteGroup(String),Use(String,String),Reload}
pub(super) fn panel(editor:&mut Editor,ui:&mut Ui){
    let isolated=editor.shot.is_some();let key=Id::new(("mindcraft-local-marker-library",isolated));
    let shared=ui.data(|d|d.get_temp::<Arc<Mutex<Library>>>(key)).unwrap_or_else(||{
        let lib=Arc::new(Mutex::new(Library::load(app_root(isolated))));ui.data_mut(|d|d.insert_temp(key,lib.clone()));lib
    });
    let mut lib=shared.lock().unwrap();let mut action=None;let groups=lib.index["groups"].as_array().cloned().unwrap_or_default();
    for group in &groups {
        let Some(gid)=group["id"].as_str() else{continue;};let label=name(group);
        let header=egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),ui.make_persistent_id(("custom-marker-group",gid)),true).show_header(ui,|ui|{
            let title=ui.add(Label::new(RichText::new(label).strong()).sense(Sense::click()));title.context_menu(|ui|{
                if ui.button("重命名组").clicked(){lib.draft=Some(Draft::RenameGroup(gid.into(),label.into()));ui.close_menu();}
                if ui.button("删除组").clicked(){action=Some(Action::DeleteGroup(gid.into()));ui.close_menu();}
            });
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if ui.small_button("＋").on_hover_text("导入标记图片").clicked(){action=Some(Action::Import(gid.into()));}});
        });
        header.body_unindented(|ui|{
            let ids=array(&group["markerIds"]);if ids.is_empty(){if ui.small_button("导入图片…").clicked(){action=Some(Action::Import(gid.into()));}return;}
            let width=ui.available_width();let side=(width/7.).clamp(16.,26.);
            for row in ids.chunks(7){ui.horizontal(|ui|{ui.spacing_mut().item_spacing.x=((width-side*7.)/6.).max(0.);
                for id in row.iter().filter_map(Value::as_str){let label=name(&lib.index["markers"][id]).to_owned();
                    let active=topic_markers(editor.node()).any(|s|s==id);let r=ui.add_sized([side,side],Button::new("").selected(active).frame(active).sense(Sense::click_and_drag()));
                    r.widget_info(||WidgetInfo::selected(WidgetType::Button,ui.is_enabled(),active,&label));
                    if ui.is_rect_visible(r.rect){if let Some(tex)=lib.thumbnail(ui.ctx(),id){thumb(ui.painter(),r.rect.shrink(2.),&tex);}else{super::paint_marker(ui.painter(),r.rect.shrink(2.),id);}}
                    if r.clicked(){action=Some(Action::Use(gid.into(),id.into()));}
                    if r.drag_started(){match lib.payload(gid,id){Ok(asset)=>r.dnd_set_drag_payload(super::SidebarAsset::Custom(asset)),Err(e)=>lib.warning=Some(e)}}
                    r.on_hover_text(&label).context_menu(|ui|{
                        if ui.button("重命名标记").clicked(){lib.draft=Some(Draft::RenameMarker(id.into(),label.clone()));ui.close_menu();}
                        ui.menu_button("移动到",|ui|{for other in &groups{if let Some(to)=other["id"].as_str().filter(|to|*to!=gid){if ui.button(name(other)).clicked(){action=Some(Action::Move(id.into(),to.into()));ui.close_menu();}}}});
                        if ui.button("从库中移除").clicked(){action=Some(Action::Remove(id.into()));ui.close_menu();}
                    });
                }
            });}
        });
    }
    ui.add_space(5.);
    if lib.draft.is_some(){let mut done=false;let mut cancel=false;
        ui.horizontal(|ui|{let text=match lib.draft.as_mut().unwrap(){Draft::New(s)|Draft::RenameGroup(_,s)|Draft::RenameMarker(_,s)=>s};let r=ui.add(TextEdit::singleline(text).desired_width((ui.available_width()-90.).max(50.)).hint_text("名称"));
            done=(r.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter))||ui.small_button("确定").clicked())&&!text.trim().is_empty();cancel=ui.small_button("取消").clicked()||ui.input(|i|i.key_pressed(Key::Escape));});
        if done {let result=match lib.draft.take().unwrap(){Draft::New(s)=>lib.new_group(s.trim()).map(|_|()),Draft::RenameGroup(id,s)=>lib.rename(&id,s.trim(),true),Draft::RenameMarker(id,s)=>lib.rename(&id,s.trim(),false)};if let Err(e)=result{lib.warning=Some(e);}}
        else if cancel{lib.draft=None;}
    }else if ui.add_enabled(lib.root.is_some(),Button::new("＋ 新建组")).clicked(){lib.draft=Some(Draft::New(String::new()));}
    if let Some(w)=&lib.warning{ui.colored_label(ui.visuals().error_fg_color,w);if ui.small_button("重新载入").clicked(){action=Some(Action::Reload);}}
    if let Some(action)=action{let result=match action {
        Action::Use(g,id)=>lib.payload(&g,&id).and_then(|asset|editor.use_custom_asset(&asset)),
        Action::Import(g)=>{let files=rfd::FileDialog::new().add_filter("PNG / JPEG", &["png","jpg","jpeg"]).pick_files().unwrap_or_default();let mut errors=Vec::new();for p in files{if let Err(e)=lib.import(&g,&p){errors.push(format!("{}: {e}",p.file_name().unwrap_or_default().to_string_lossy()));}}if errors.is_empty(){Ok(())}else{Err(errors.join("\n"))}},
        Action::Move(id,to)=>lib.relocate(&id,Some(&to)),Action::Remove(id)=>lib.relocate(&id,None),Action::DeleteGroup(id)=>lib.delete_group(&id),Action::Reload=>{let root=lib.root.clone();*lib=Library::load(root);return;}
    };lib.warning=result.err();}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sandbox()->PathBuf{let p=Path::new(env!("CARGO_MANIFEST_DIR")).join("target/custom-marker-tests").join(uuid().unwrap());fs::create_dir_all(&p).unwrap();p}
    fn png()->Vec<u8>{let mut c=Cursor::new(Vec::new());image::RgbaImage::from_pixel(12,7,image::Rgba([53,139,114,170])).write_to(&mut c,image::ImageFormat::Png).unwrap();c.into_inner()}
    #[test]
    fn sha_and_raster_import_match_native_rules(){
        assert_eq!(sha256(b"abc"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256(&vec![b'a';1000]),"41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
        let bytes=png();assert_eq!(normalized(bytes.clone()).unwrap(),bytes);
        let mut jpeg=Cursor::new(Vec::new());image::RgbImage::from_pixel(480,240,image::Rgb([10,150,202])).write_to(&mut jpeg,image::ImageFormat::Jpeg).unwrap();
        let result=normalized(jpeg.into_inner()).unwrap();assert_eq!(image::guess_format(&result).unwrap(),image::ImageFormat::Png);assert_eq!(decode(&result).unwrap().into_rgba8().dimensions(),(160,80));assert!(normalized(vec![12,33,4]).is_err());
    }
    #[test]
    fn custom_library_restart_move_rename_and_workbook_survive_removal(){
        assert!(app_root(false).is_none());assert!(app_root(true).is_none());
        let dir=sandbox();let root=dir.join("library");let file=dir.join("sample.png");let bytes=png();fs::write(&file,&bytes).unwrap();let mut lib=Library::load(Some(root.clone()));
        let a=lib.new_group("Personal").unwrap();let b=lib.new_group("Project").unwrap();assert_eq!(&a[14..15],"4");
        let marker=lib.import(&a,&file).unwrap();let mut idx=lib.index.clone();idx["extra"]=json!({"future":5});idx["markers"][&marker]["extension"]=json!([1,2]);lib.save(idx).unwrap();
        lib.rename(&marker,"Approved",false).unwrap();lib.rename(&b,"Team",true).unwrap();lib.relocate(&marker,Some(&b)).unwrap();drop(lib);
        let mut lib=Library::load(Some(root.clone()));assert_eq!(lib.index["extra"]["future"],5);assert_eq!(lib.index["groups"][0]["markerIds"],json!([]));assert_eq!(lib.index["groups"][1]["name"],"Team");assert_eq!(lib.index["groups"][1]["markerIds"],json!([marker]));assert_eq!(lib.index["markers"][&marker]["extension"],json!([1,2]));
        let asset=lib.payload(&b,&marker).unwrap();assert_eq!(asset.name,"Approved");assert_eq!(asset.png.as_slice(),bytes);
        let mut e=Editor::new(None,None);let old=json!({"id":"future-group","mode":"preserve","markers":[{"id":"unknown","name":"Other","resource":"vendor:asset","metadata":42}]});
        e.doc.sheets[0]["customMarkerGroups"]=json!([old]);e.doc.sheets[0]["rootTopic"]["markers"]=json!([{"markerId":"tag-green","keep":true}]);let child=e.root()["children"]["attached"][0]["id"].as_str().unwrap().to_owned();e.selection.push(child);
        let before=e.sheet().clone();e.use_custom_asset(&asset).unwrap();e.use_custom_asset(&asset).unwrap();assert_eq!(topic_markers(e.root()).count(),2);e.history(true);assert_eq!(e.sheet(),&before);e.history(false);
        let path=dir.join("marks.xmind");e.doc.save(&path).unwrap();lib.delete_group(&b).unwrap();assert!(!root.join(format!("resources/{marker}.png")).exists());
        assert!(Library::load(Some(root)).index["markers"].get(&marker).is_none());
        let doc=Document::open(&path).unwrap();let sheet=&doc.sheets[0];assert_eq!(sheet["customMarkerGroups"][0],old);assert_eq!(sheet["customMarkerGroups"][1]["id"],b);
        let src=format!("xap:resources/{}.png",sha256(&bytes));assert_eq!(definition(sheet,&marker).unwrap(),&json!({"id":marker,"name":"Approved","resource":src}));assert_eq!(sheet["rootTopic"]["markers"],json!([{"markerId":"tag-green","keep":true},{"markerId":marker}]));assert!(topic_markers(&sheet["rootTopic"]["children"]["attached"][0]).any(|id|id==marker));
        let member=Document::image_member(&src).unwrap();assert_eq!(doc.image_job(member).unwrap()().unwrap(),decode(&bytes).unwrap().into_rgba8());
        let ctx=Context::default();let mut rendered=false;
        for _ in 0..50 {let out=ctx.run(Default::default(),|ctx|{CentralPanel::default().show(ctx,|ui|{let (r,_)=ui.allocate_exact_size(Vec2::splat(28.),Sense::hover());paint_document_marker(ui.painter(),r,&marker,sheet,&doc);});});
            rendered=out.shapes.iter().any(|s|matches!(&s.shape,Shape::Mesh(m) if m.texture_id!=TextureId::default())||matches!(&s.shape,Shape::Rect(r) if r.fill_texture_id()!=TextureId::default()));if rendered{break;}std::thread::sleep(std::time::Duration::from_millis(4));}assert!(rendered,"embedded marker painted from reopened workbook");
        e.change_marker(&marker,true);let path=dir.join("marks-removed.xmind");e.doc.save(&path).unwrap();let cleaned=Document::open(&path).unwrap();assert!(definition(&cleaned.sheets[0],&marker).is_none());assert_eq!(cleaned.sheets[0]["customMarkerGroups"][0],old);
        let mut z=zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();assert!(z.by_name(member).is_err());
    }
    #[test]
    fn removes_member_independently_and_refuses_unrecognized_indexes(){
        let dir=sandbox();let img=dir.join("image.png");fs::write(&img,png()).unwrap();let mut lib=Library::load(Some(dir.clone()));let group=lib.new_group("A").unwrap();let a=lib.import(&group,&img).unwrap();let b=lib.import(&group,&img).unwrap();lib.relocate(&a,None).unwrap();
        assert_eq!(Library::load(Some(dir.clone())).index["groups"][0]["markerIds"],json!([b]));assert!(lib.resource_path(&b).unwrap().is_file());
        let future=br#"{"version":2,"keep":123}"#;fs::write(dir.join("library.json"),future).unwrap();let mut unknown=Library::load(Some(dir.clone()));assert!(unknown.warning.is_some());assert!(unknown.new_group("No").is_err());assert_eq!(fs::read(dir.join("library.json")).unwrap(),future);
    }
}
