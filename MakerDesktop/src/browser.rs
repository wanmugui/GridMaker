//! Platform boundary only: use Maker, Play, project IO and the egui frame unchanged.
use super::*;
use wasm_bindgen::prelude::*;
use std::cell::RefCell;
thread_local! {
 static FILES: RefCell<HashMap<String,Vec<u8>>> = RefCell::new(HashMap::new());
 static PENDING: RefCell<Option<String>> = const { RefCell::new(None) };
 static RUNNER: eframe::WebRunner = eframe::WebRunner::new();
 static SOLO: RefCell<bool> = const { RefCell::new(false) };
}
/// 打包版：跳过编辑器外壳，进窗口即进入试玩并隐藏工具栏/侧栏。
#[wasm_bindgen]
pub fn solo(on: bool) { SOLO.with(|s| *s.borrow_mut() = on); }
pub(super) fn standalone() -> bool { SOLO.with(|s| *s.borrow()) }

/// 打包版资源：页面注入的 gmPackAsset / gmPackAudio；编辑器网页版没有它们，自动回落 /api/download。
pub(super) fn pack_bytes(name: &str) -> Option<Vec<u8>> {
    let w = web_sys::window()?;
    let f = js_sys::Reflect::get(&w, &JsValue::from_str("gmPackAsset")).ok()?;
    if !f.is_function() { return None; }
    let f: js_sys::Function = f.dyn_into().ok()?;
    let out = f.call1(&JsValue::NULL, &JsValue::from_str(name)).ok()?;
    if out.is_null() || out.is_undefined() { return None; }
    Some(js_sys::Uint8Array::new(&out).to_vec())
}
pub(super) fn pack_audio(name: &str) -> Option<String> {
    let w = web_sys::window()?;
    let f = js_sys::Reflect::get(&w, &JsValue::from_str("gmPackAudio")).ok()?;
    if !f.is_function() { return None; }
    let f: js_sys::Function = f.dyn_into().ok()?;
    let out = f.call1(&JsValue::NULL, &JsValue::from_str(name)).ok()?;
    out.as_string()
}
pub(super) fn pack_audio_blob(name: &str) -> Option<String> {
    let w = web_sys::window()?;
    let f = js_sys::Reflect::get(&w, &JsValue::from_str("gmPackAudio")).ok()?;
    if !f.is_function() { return None; }
    let f: js_sys::Function = f.dyn_into().ok()?;
    let out = f.call1(&JsValue::NULL, &JsValue::from_str(name)).ok()?;
    out.as_string()
}
#[wasm_bindgen]
extern "C" {
 fn gmPick(kind:&str);
 #[wasm_bindgen(catch)] fn gmSave(name:&str,data:&str)->Result<(),JsValue>;
 fn gmStatus(map:usize,pos:usize,playing:bool,dirty:bool);
}
#[wasm_bindgen]
pub fn supply(name:String,data:Vec<u8>,open:bool){
 FILES.with_borrow_mut(|fs|fs.insert(name.clone(),data));
 if open {PENDING.with(|p|p.replace(Some(name)));}
}
#[wasm_bindgen]
pub async fn mount(canvas:web_sys::HtmlCanvasElement)->Result<(),JsValue>{
 console_error_panic_hook::set_once();
 let runner=RUNNER.with(Clone::clone);
 runner.start(canvas,Default::default(),Box::new(|cc|match Maker::new(&cc.egui_ctx,None){Ok(m)=>Ok(Box::new(m) as Box<dyn eframe::App>),Err(e)=>Err(e.into())})).await
}
thread_local! {
 static ACTION: RefCell<u8> = const { RefCell::new(0) };
 static LOAD_REQ: RefCell<Option<String>> = const { RefCell::new(None) };
 static SAVE_REQ: RefCell<Option<String>> = const { RefCell::new(None) };
}
#[wasm_bindgen]
pub fn command(n:u8){ACTION.with(|a|a.replace(n));}
/// 页面点选某条记录：把槽位号交给下一帧处理。
#[wasm_bindgen]
pub fn loadSlot(slot:String){LOAD_REQ.with(|r|*r.borrow_mut()=Some(slot));}
/// 页面点选某个槽位保存：同样延后到下一帧。
#[wasm_bindgen]
pub fn saveSlot(slot:String){SAVE_REQ.with(|r|*r.borrow_mut()=Some(slot));}
#[wasm_bindgen]
extern "C" {
 #[wasm_bindgen(catch)] fn gmSlot(slot:&str,label:&str,data:&str)->Result<String,JsValue>;
 #[wasm_bindgen(catch)] fn gmLoad(slot:&str)->Result<String,JsValue>;
 fn gmSlots()->String;
 fn gmNotice(msg:&str);
 fn gmOpenRecords(save:bool);
 fn gmCloseRecords();
}
/// 存档列表：只给槽位编号、摘要与时间，不含整份快照以便轻量刷新菜单。
pub(super) fn slots_json()->String{gmSlots()}
/// 读档：返回指定槽位的快照原文，空串代表空槽。
pub(super) fn read_slot(slot:&str)->Result<String,String>{
 gmLoad(slot).map_err(|_|"存储不可用".to_string())
}
/// 当前运行状态下的存档摘要：目标、地图与进度。
pub(super) fn summary(m:&Maker)->String{
 let Some(r)=&m.run else{return String::new()};
 let w=ix(&r.d["w"]);
 let goal=r.objectives().into_iter().find(|(_,done)|!done).map(|(name,_)|name)
  .unwrap_or_else(||st(&r.d["quest"]["objective"]).to_string());
 let map=map_name(&r.d,r.z);
 let pos=format!("{},{}",r.pos%w+1,r.pos/w+1);
 let steps=r.get("steps");
 let hp=r.get("hp");
 format!("目标：{goal}｜{map} · ({pos})｜生命 {hp} · 步数 {steps}")
}
fn control(m:&mut Maker,n:u8)->Result<&'static str,String>{
 if n==5 {m.run=None;m.play();return Ok("已重新开始")}
 let r=m.run.as_mut().ok_or("未开始")?;
 match n {
  6=>{
    m.record_open=true;gmOpenRecords(true);return Ok("")
  },
  7=>{
    m.record_open=true;gmOpenRecords(false);return Ok("")
  },
  8=>r.rewind()?,_=>return Err("未知操作".into())
 }
 m.tv.reset();m.tv.clear_heights();m.audio.stop();m.hud=Default::default();
 Ok(if n==7{"已读档"}else{"已回溯"})
}
/// 把当前进度写进指定槽位。
pub(super) fn save_slot(m:&mut Maker,slot:&str)->Result<(),String>{
 let Some(r)=&m.run else{return Err("未开始".into())};
 let text=r.snapshot(&m.d).to_string();
 gmSlot(slot,summary(m).as_str(),&text).map(|_|()).map_err(|_|"保存失败，请检查存储权限或空间".to_string())
}
/// 从指定槽位恢复运行；菜单与键位共用。
pub(super) fn load_slot(m:&mut Maker,slot:&str)->Result<(),String>{
 let text=read_slot(slot)?;
 if text.is_empty(){return Err("这个记录是空的".into())}
 let data:V=serde_json::from_str(&text).map_err(|_|"存档损坏".to_string())?;
 let r=Play::restore(&m.d,&data)?;
 m.run=Some(r);
 m.tv.reset();m.tv.clear_heights();m.audio.stop();m.hud=Default::default();
 m.slotsel=slot.to_string();
 m.record_open=false;
 Ok(())
}
pub(super) fn tick(m:&mut Maker){
 if let Some(name)=PENDING.with(|p|p.take()) {
   if m.confirm(){m.open(name.into())}
   if standalone() && m.run.is_none() { m.play() }
 }
 let n=ACTION.with(|a|a.take());
 if standalone() {
  if (n==7||n==6) && m.run.is_some() { m.record_open=true; gmOpenRecords(n==6); }
  else if n!=0 {match control(m,n){
   Ok("")=>{},
   Ok(msg)=>gmNotice(msg),
   Err(e)=>gmNotice(&e)
  }}
  if let Some(slot)=SAVE_REQ.with(|r|r.borrow_mut().take()) {
   match save_slot(m,&slot){Ok(())=>gmNotice("已保存到记录"),Err(e)=>gmNotice(&e)}
   gmCloseRecords();
  }
  if let Some(slot)=LOAD_REQ.with(|r|r.borrow_mut().take()) {
   if let Err(e)=load_slot(m,&slot){gmNotice(&e)}
   gmCloseRecords();
  }
 }
 let (z,i)=m.run.as_ref().map(|r|(r.z,r.pos)).unwrap_or((m.z,m.sel));
 gmStatus(z,i,m.run.is_some(),m.saved!=m.d);
}
pub(super) fn write_json(d:&V,path:&Path)->Result<(),String>{
 let name=path.file_name().and_then(|n|n.to_str()).ok_or("文件名无效")?;
 let data=serde_json::to_string(d).map_err(|e|e.to_string())?;
 gmSave(name,&data).map_err(|_|"浏览器保存失败，请检查空间或下载权限".to_string())?;
 supply(name.into(),data.into_bytes(),false);Ok(())
}
pub mod fs {
 use super::*;
 pub use std::fs::{read_dir,OpenOptions,File};
 pub fn read(p:impl AsRef<Path>)->std::io::Result<Vec<u8>>{
  let path=p.as_ref().to_string_lossy();
  FILES.with_borrow_mut(|fs|if path.starts_with("import/"){fs.remove(path.as_ref())}else{fs.get(path.as_ref()).cloned()}).ok_or_else(||std::io::Error::new(std::io::ErrorKind::NotFound,"未载入此文件"))
 }
 pub fn read_to_string(p:impl AsRef<Path>)->std::io::Result<String>{String::from_utf8(read(p)?).map_err(|_|std::io::ErrorKind::InvalidData.into())}
}
pub mod rfd {
 use super::*;
 #[derive(Default)] pub struct FileDialog { label:String,name:String }
 impl FileDialog {
  pub fn new()->Self{Self::default()}
  pub fn set_directory(self,_:impl AsRef<Path>)->Self{self}
  pub fn set_file_name(mut self,n:impl Into<String>)->Self{self.name=n.into();self}
  pub fn add_filter(mut self,k:&str,_:&[&str])->Self{self.label=k.into();self}
  pub fn pick_file(self)->Option<PathBuf>{
   if self.label!="GridMaker 工程" && self.label!="关卡文件" {
    let key=format!("import/{}",self.label);
    if FILES.with_borrow(|f|f.contains_key(&key)){return Some(key.into())}
   }
   gmPick(&self.label);None
  }
  pub fn save_file(self)->Option<PathBuf>{web_sys::window()?.prompt_with_message_and_default("下载到本地",&self.name).ok()??.split(['/', '\\']).next_back().filter(|n|!n.is_empty()).map(PathBuf::from)}
 }
 pub enum MessageButtons{YesNo}
 #[derive(PartialEq)] pub enum MessageDialogResult{Yes,No}
 pub struct MessageDialog(String);
 impl MessageDialog {
  pub fn new()->Self{Self(String::new())}
  pub fn set_title(self,_:&str)->Self{self}
  pub fn set_description(self,s:impl Into<String>)->Self{Self(s.into())}
  pub fn set_buttons(self,_:MessageButtons)->Self{self}
  pub fn show(self)->MessageDialogResult{if web_sys::window().is_some_and(|w|w.confirm_with_message(&self.0).unwrap_or(false)){MessageDialogResult::Yes}else{MessageDialogResult::No}}
 }
}
