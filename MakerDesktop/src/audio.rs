use super::*;
#[cfg(target_arch = "wasm32")]
#[path = "audio_web.rs"]
mod web;
#[cfg(target_arch = "wasm32")]
use web::Sink;
#[cfg(not(target_arch = "wasm32"))]
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
#[cfg(not(target_arch = "wasm32"))]
use std::io::BufReader;
pub const CUES: [(&str, &str); 38] = [
    ("placeBomb","放置炸弹"),
    ("explodeBomb","炸弹引爆"),
    ("breakWall", "破坏墙壁"),
    ("breakHard", "破坏强化墙"),
    ("dig", "开始挖掘"),
    ("stoneBreak", "岩石碎裂"),
    ("key", "钥匙"),
    ("trap", "陷阱"),
    ("floorChange", "换层"),
    ("buy", "购买"),
    ("combat", "进入战斗"),
    ("chest", "宝箱"),
    ("vault", "消耗金币"),
    ("toggle", "重置机关"),
    ("purify", "减压"),
    ("erosion", "侵蚀结晶"),
    ("slot", "抽奖"),
    ("battleHit", "战斗动作"),
    ("crack", "地面破裂"),
    ("catapult", "弹射"),
    ("star", "金色圆章"),
    ("step", "脚步"),
    ("block", "受阻"),
    ("open", "进入互动"),
    ("confirm", "确认选项"),
    ("cancel", "取消"),
    ("switch", "开关"),
    ("push", "推箱"),
    ("pickup", "拾取"),
    ("coin", "金币"),
    ("spark", "闪光"),
    ("portal", "传送与换图"),
    ("hit", "受击"),
    ("heal", "回复"),
    ("use", "使用与装备"),
    ("door", "门锁"),
    ("win", "通关"),
    ("lose", "失败"),
];
pub fn music(a: &V, z: usize) -> &str {
    a["maps"][z.to_string()]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| a["music"].as_str().filter(|s| !s.is_empty()))
        .unwrap_or(indexed_sound("music"))
}
fn gain(a: &V, k: &str, default: f64) -> f32 {
    if a["muted"] == true {
        return 0.;
    }
    (a["master"].as_f64().unwrap_or(75.).clamp(0., 100.)
        * a[k].as_f64().unwrap_or(default).clamp(0., 100.)
        / 10000.) as f32
}
fn allowed(k: &str) -> bool {
    !k.contains(['/', '\\', ':'])
        && matches!(
            Path::new(k)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "wav" | "mp3" | "ogg" | "flac"
        )
}
pub fn defaults() -> V {
    json!({
    "EventStateGetCoin":[{"frame":15,"sound":indexed_sound("spark")}],
    "EventStateGetStar":[{"frame":25,"sound":indexed_sound("spark")}],
    "EventIconHollowItemChip":[{"frame":14,"sound":indexed_sound("spark")}],

    "EventStateGetItem":[{"frame":19,"sound":indexed_sound("spark")}],
    "EventStateBattle":[{"frame":10,"sound":indexed_sound("battleHit")}],
    "EventIcon_AbyssChest_1_Open":[{"frame":12,"sound":indexed_sound("coin")}]
    })
}
#[derive(Default)]
pub struct Audio {
    #[cfg(not(target_arch = "wasm32"))]
    root: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    device: Option<(OutputStream, OutputStreamHandle)>,
    #[cfg(target_arch = "wasm32")]
    playback_error: std::rc::Rc<std::cell::Cell<Option<String>>>,
    failed: bool,
    music: Option<Sink>,
    track: String,
    voices: Vec<Sink>,
    last: Option<(f64, usize)>,
    pub status: String,
    pub open: bool,
    pub files: Vec<String>,
    search: String,
    category: usize,
    ambient: Option<Sink>,
    ambient_key: String,
    draft: V,
    tab: usize,
    clip: String,
    filter: String,
    frame: usize,
    builtin: V,
    pub quiet: bool,
    #[cfg(test)]
    pub heard: Vec<String>,
}
impl Audio {
    pub fn new(_root: &Path) -> Self {
        let mut a = Self {
            #[cfg(not(target_arch = "wasm32"))]
            root: _root.join("Audio"),
            builtin: defaults(),
            #[cfg(not(target_arch = "wasm32"))]
            quiet: std::env::args().any(|s| s == "--smoke"),
            ..Default::default()
        };
        a.refresh();
        a
    }
    #[cfg(target_arch = "wasm32")]
    fn refresh(&mut self) {
        self.files = web::inventory();
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn refresh(&mut self) {
        self.files = fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|s| allowed(s))
            .collect();
        self.files.sort()
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn import(&mut self, path: &Path) -> Result<String, String> {
        let k = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("文件名无效")?;
        if !allowed(k) {
            return Err("不支持该格式".into());
        }
        let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
        Decoder::new(BufReader::new(file.try_clone().map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
        use std::io::Seek;
        file.rewind().map_err(|e| e.to_string())?;
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        if self.root.join(k) != path {
            let mut out = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(self.root.join(k))
                .map_err(|e| format!("无法创建 {k}，同名文件请改名 · {e}"))?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
        }
        self.refresh();
        Ok(format!("音频库已加入 {k}"))
    }
    pub fn stop(&mut self) {
        self.music = None;
        self.track.clear();
        self.failed = false;
        self.voices.clear();
        self.ambient = None;
        self.ambient_key.clear();
        self.last = None;
    }
    fn play(&mut self, k: &str, bgm: bool, a: &V) {
        if k == "none"
            || k.is_empty()
            || self.failed
            || gain(a, if bgm { "bgm" } else { "sfx" }, 100.) <= 0.
        {
            return;
        }
        #[cfg(test)]
        self.heard.push(k.into());
        if self.quiet {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.device.is_none() {
            match OutputStream::try_default() {
                Ok(o) => self.device = Some(o),
                Err(e) => {
                    self.status = format!("音频设备不可用 · {e}");
                    self.failed = true;
                    return;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let result = Sink::start(k, bgm, a, &self.files, &self.playback_error);
        #[cfg(not(target_arch = "wasm32"))]
        let result = (|| -> Result<Sink, String> {
            if !allowed(k) {
                return Err("音频须为 Audio 目录中的文件名".into());
            }
            let f = BufReader::new(fs::File::open(self.root.join(k)).map_err(|e| e.to_string())?);
            let s = Sink::try_new(&self.device.as_ref().unwrap().1).map_err(|e| e.to_string())?;
            if bgm {
                s.set_volume(gain(a, "bgm", 32.));
                s.append(Decoder::new_looped(f).map_err(|e| e.to_string())?)
            } else {
                s.set_volume(gain(a, "sfx", 80.));
                s.append(Decoder::new(f).map_err(|e| e.to_string())?)
            }
            Ok(s)
        })();
        match result {
            Ok(s) if bgm => self.music = Some(s),
            Ok(s) => {
                self.voices.retain(|s| !s.empty());
                if self.voices.len() >= 12 {
                    self.voices.remove(0);
                }
                self.voices.push(s)
            }
            Err(e) => self.status = format!("{k} · {e}"),
        }
    }
    pub fn sync(&mut self, r: &mut Play, anim: Option<(&str, f64, f64)>, lib: &V) {
        let a = &r.d["audio"];
        let stage = if r.z == 1 && a["oracleBattle"].is_array() {
            match r.get("d521") {
                0 if r.pos == 747 && r.prompt.is_some() => Some(0usize),
                1..=61 | 144 => Some(0),
                62..=138 => Some(1),
                _ => None,
            }
        } else { None };
        let k = if r.ended { "none" } else {
            stage.and_then(|i| a["oracleBattle"][i].as_str()).unwrap_or_else(|| music(a, r.z))
        };
        if k != self.track {
            self.music = None;
            self.track = k.into();
            self.play(k, true, a)
        }
        let ambient = if r.prompt.is_some() && layer(&r.d, r.z)[r.pos]["t"] == "erosionCrystal" {
            a["cues"]["erosion"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or(indexed_sound("erosion"))
        } else {
            ""
        };
        if ambient != self.ambient_key {
            self.ambient = None;
            self.ambient_key = ambient.into();
            if !ambient.is_empty() && ambient != "none" {
                let mut old = std::mem::take(&mut self.voices);
                self.play(ambient, false, a);
                self.ambient = self.voices.pop();
                std::mem::swap(&mut old, &mut self.voices);
            }
        }
        if let Some((clip, trigger, elapsed)) = anim {
            if self.last.map(|x| x.0) != Some(trigger) {
                self.last = Some((trigger, 0))
            }
            let before = self.last.unwrap().1;
            let dig;
            let bindings = if a["clips"][clip].is_array() {
                &a["clips"][clip]
            } else {
                if clip.starts_with("EventState_Rock") && clip.ends_with("_DigBasis") {
                    dig = json!([{"frame":12,"sound":indexed_sound("stoneBreak")}]);
                    &dig
                } else {
                    &self.builtin[clip]
                }
            };
            if let Some(sheet) = arr(&lib["sheets"]).iter().find(|s| s[0] == clip) {
                let f = 1 + (elapsed * sheet[2].as_f64().unwrap_or(24.)) as usize;
                for mark in arr(bindings) {
                    let n = ix(&mark["frame"]);
                    if n > before && n <= f && n <= ix(&sheet[7]) {
                        let k = st(&mark["sound"]);
                        r.sounds.push(
                            if k == indexed_sound("stoneBreak")
                                || k == indexed_sound("spark")
                                || k == indexed_sound("battleHit")
                            {
                                let id = if k == indexed_sound("stoneBreak") {
                                    "stoneBreak"
                                } else if k == indexed_sound("spark") {
                                    "spark"
                                } else {
                                    "battleHit"
                                };
                                a["cues"][id]
                                    .as_str()
                                    .filter(|v| !v.is_empty())
                                    .unwrap_or(k)
                            } else {
                                k
                            }
                            .into(),
                        )
                    }
                }
                self.last = Some((trigger, f.max(before)));
            }
        } else {
            self.last = None
        }
        for file in std::mem::take(&mut r.sounds) {
            self.play(&file, false, a)
        }
    }
    pub fn begin(&mut self, d: &V) {
        self.refresh();
        self.open = true;
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::args().any(|a| a == "--markers") {
            self.tab = 2
        }
        self.failed = false;
        self.status.clear();
        self.draft = if d["audio"].is_object() {
            d["audio"].clone()
        } else {
            json!({})
        };
        for k in ["maps", "clips", "cues"] {
            if !self.draft[k].is_object() {
                self.draft[k] = json!({})
            }
        }
        if self.clip.is_empty() {
            self.clip = "EventStateGetCoin".into()
        }
    }
}
fn select(
    ui: &mut Ui,
    files: &[String],
    label: &str,
    value: &mut V,
    default: &str,
) -> Option<String> {
    let mut preview = None;
    ui.horizontal(|ui| {
        ui.add_sized([110., 22.], Label::new(label));
        let k = if st(value).is_empty() {
            default
        } else {
            st(value)
        }
        .to_owned();
        ComboBox::from_id_salt(label)
            .width(255.)
            .selected_text(if k == "none" { "静音" } else { &k })
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(st(value).is_empty(), format!("继承 · {default}"))
                    .clicked()
                {
                    *value = json!("")
                }
                if ui.selectable_label(value == "none", "静音").clicked() {
                    *value = json!("none")
                }
                for f in files {
                    if ui.selectable_label(value == f.as_str(), f).clicked() {
                        *value = json!(f)
                    }
                }
            });
        if ui
            .add_enabled(k != "none" && k != "跟随全局", Button::new("试听"))
            .clicked()
        {
            preview = Some(k)
        }
    });
    preview
}
impl Maker {
    pub fn audio_panel(&mut self, ctx: &Context) {
        let a = &mut self.audio;
        if !a.open {
            return;
        }
        let mut apply = false;
        let mut cancel = false;
        let mut preview = None;
        let mut looped = false;
        let m = Modal::new(Id::new("sound studio")).show(ctx,|ui|{
 ui.set_width(620.);
 ui.horizontal(|ui|{title(ui,"声音设置");
 #[cfg(target_arch = "wasm32")]
 if let Some(message) = a.playback_error.take() { a.status = message; }
 #[cfg(not(target_arch = "wasm32"))]
 if ui.button("导入音频").clicked(){if let Some(p)=rfd::FileDialog::new().add_filter("音频",&["wav","ogg","mp3","flac"]).pick_file(){a.status=a.import(&p).unwrap_or_else(|e|e)}}
 if ui.button("停止试听").clicked(){a.stop()}
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if btn(ui,"应用",true){apply=true}if ui.button("取消").clicked(){cancel=true}});
 });
 muted(ui,if !a.status.is_empty(){&a.status}else if cfg!(target_arch="wasm32"){"浏览器只读使用原音频库。若播放受限，请点击试听。"}else{"文件保存在 Audio 目录，工程按文件名引用。导入后请在下方绑定。"});
 ui.horizontal(|ui|{
 for(i,n)in ["音乐与音量","全局音效","动画帧","当前格"].iter().enumerate(){if ui.selectable_label(a.tab==i,*n).clicked(){a.tab=i}}
 });
 ui.separator();
 ui.horizontal(|ui|{
for (i,k) in ["全部","SFX","BGM","其他"].iter().enumerate(){ui.selectable_value(&mut a.category,i,*k);}
ui.add(TextEdit::singleline(&mut a.search).hint_text("筛选事件名或 WEM ID").desired_width(220.));
if ui.button("重置筛选").clicked(){a.search.clear();a.category=0}
});
let q=a.search.trim().to_lowercase();
let visible:Vec<String>=a.files.iter().filter(|f|{let group=if f.starts_with("Play_UI_Maze_"){1}else if f.starts_with("BGM_")||f.starts_with("Summer_Activity_Maze_Intro_"){2}else{3};(a.category==0||group==a.category)&&(q.is_empty()||f.to_lowercase().contains(&q))}).cloned().collect();
muted(ui,format!("下拉列表可选 {} 个声音",visible.len()));
let d=&mut a.draft;
 ScrollArea::vertical().id_salt(("studio",a.tab)).max_height((ctx.screen_rect().height()-260.).clamp(190.,470.)).show(ui,|ui|{
 match a.tab{
 0=>{
 let mut muted_all=d["muted"]==true;if ui.checkbox(&mut muted_all,"全部静音").changed(){d["muted"]=json!(muted_all)}
 for(k,name,n)in [("master","总音量",75),("bgm","音乐",32),("sfx","音效",80)]{
 let mut v=d[k].as_i64().unwrap_or(n);if ui.add(Slider::new(&mut v,0..=100).text(name)).changed(){d[k]=json!(v)}
 }
 ui.separator();looped=true;
 preview=select(ui,&visible,"默认音乐",&mut d["music"],indexed_sound("music"));
 let default=d["music"].as_str().filter(|v|!v.is_empty()).unwrap_or(indexed_sound("music")).to_owned();
 for z in 0..maps(&self.d){preview=select(ui,&visible,&format!("{} · {}",z+1,map_name(&self.d,z)),&mut d["maps"][z.to_string()],&default).or(preview.take())}
 }
 1=>{for(id,name)in CUES{preview=select(ui,&visible,name,&mut d["cues"][id],indexed_sound(id)).or(preview.take())}}
 2=>{
 ui.horizontal(|ui|{ui.label("图集");ui.add(TextEdit::singleline(&mut a.filter).hint_text("筛选动画名"));});
 let q=a.filter.to_lowercase();
 ComboBox::from_id_salt("clip").width(405.).selected_text(&a.clip).show_ui(ui,|ui|{for row in arr(&self.lib["sheets"]).iter().filter(|r|st(&r[0]).to_lowercase().contains(&q)){let id=st(&row[0]);ui.selectable_value(&mut a.clip,id.into(),id);}});
 let clip=&a.clip;
 let n=arr(&self.lib["sheets"]).iter().find(|r|r[0]==*clip).map(|r|ix(&r[7])).unwrap_or(1).max(1);
 muted(ui,format!("共 {n} 帧 · 从第 1 帧开始，每个标记只播放一次。用于踩入和选项结算动画。"));
 let fps=arr(&self.lib["sheets"]).iter().find(|r|r[0]==*clip).and_then(|r|r[2].as_f64()).unwrap_or(24.).max(1.);
a.frame=a.frame.clamp(1,n);
ui.horizontal(|ui|{
let(r,_)=ui.allocate_exact_size(vec2(146.,108.),Sense::hover());
self.art.show(ui.painter(),&self.d,clip,r,(a.frame as f64-0.5)/fps,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)));
ui.vertical(|ui|{
ui.label(format!("{fps:.0} 帧/秒   ·   {:.2} 秒",(a.frame-1)as f64/fps));
ui.add(Slider::new(&mut a.frame,1..=n).text("预览帧"));
muted(ui,"拖动到动作发生的一帧，再添加声音标记。");
});
});
let mut marks=if d["clips"][clip].is_array(){d["clips"][clip].clone()}else{a.builtin[clip].clone()};
 let mut del=None;
 for(j,v)in list(&mut marks).iter_mut().enumerate(){ui.push_id(j,|ui|{ui.horizontal(|ui|{
 let mut f=ix(&v["frame"]);if ui.add(DragValue::new(&mut f).range(1..=n).suffix(" 帧")).changed(){v["frame"]=json!(f);a.frame=f}
 preview=select(ui,&visible,"触发声音",&mut v["sound"],"none").or(preview.take());
 if ui.button("删除").clicked(){del=Some(j)}
 });});}
 if let Some(j)=del{list(&mut marks).remove(j);}
 if ui.button("＋ 添加声音标记").clicked(){list(&mut marks).push(json!({"frame":a.frame,"sound":indexed_sound("spark")}))}
 if ui.small_button("恢复该动画默认标记").clicked(){d["clips"][clip]=V::Null}
else if d["clips"][clip].is_array()||marks!=a.builtin[clip]&&(!marks.as_array().unwrap().is_empty()||a.builtin[clip].is_array()){d["clips"][clip]=marks}
 }
 _=>{

 let cell=&layer(&self.d,self.z)[self.sel];
 muted(ui,format!("{} · 第 {} 列，第 {} 行 · {}",map_name(&self.d,self.z),self.sel%ix(&self.d["w"])+1,self.sel/ix(&self.d["w"])+1,st(&cell["t"])));
 for (k,label)in [("stepSound","踩上脚步"),("sound","事件触发")]{
 let val=&mut d["_cell"][k];if val.is_null(){*val=cell[k].clone()}
 preview=select(ui,&visible,label,val,"跟随全局").or(preview.take());
 }
 muted(ui,"继承时按全局规则播放，静音只影响当前触发。选项音效在事件页单独设置。");

 }
 }
 });
 });
        if let Some(s) = preview {
            a.stop();
            a.play(&s, looped, &a.draft.clone())
        }
        if let Some(s) = &a.music {
            s.set_volume(gain(&a.draft, "bgm", 32.))
        }
        for voice in &a.voices {
            voice.set_volume(gain(&a.draft, "sfx", 80.))
        }
        if apply {
            let mut config = a.draft.take();
            if let Some(c) = config.as_object_mut().and_then(|o| o.remove("_cell")) {
                let cell = &mut layer_mut(&mut self.d, self.z)[self.sel];
                for k in ["sound", "stepSound"] {
                    cell[k] = c[k].clone()
                }
            }
            self.d["audio"] = config;
        }
        if apply || cancel || m.should_close() {
            a.stop();
            a.open = false
        }
    }
}
