#![windows_subsystem = "windows"]
use eframe::egui::*;
use serde_json::{json, Value as V};
#[cfg(target_arch="wasm32")]
mod browser;
#[cfg(target_arch="wasm32")]
use browser::{fs,rfd,write_json};
#[cfg(not(target_arch="wasm32"))]
use std::fs;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
mod art;
mod audio;
mod avatar;
mod canvas;
mod cast;
mod details;
mod hud;
mod play;
mod preview;
#[cfg(not(target_arch = "wasm32"))]
mod standalone;
mod project;
mod reference;
mod terrain;
#[cfg(test)]
mod tests;
mod toolbar;
mod tools;
mod tv;
use play::Play;
const MINT: Color32 = Color32::from_rgb(101, 225, 189);
const DIM: Color32 = Color32::from_rgb(156, 174, 192);
const GOLD: Color32 = Color32::from_rgb(255, 199, 99);
const BG: Color32 = Color32::from_rgb(15, 21, 29);
const PANEL: Color32 = Color32::from_rgb(25, 33, 44);
include!("core.rs");
mod scenes;
/// 快存前保证目录存在（wasm 侧由浏览器存储处理，无目录概念）。
fn ensure_parent(p: &Path) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = p;
    }
    Ok(())
}

fn save_file(d: &V, path: &Path) -> Result<(), String> {
    validate(d)?;
    write_json(d, path)
}
#[cfg(not(target_arch="wasm32"))]
fn write_json(d: &V, path: &Path) -> Result<(), String> {
    let tmp = path.with_extension(format!("{}.part", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let res = (|| {
        serde_json::to_writer(&mut file, d).map_err(std::io::Error::other)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res.map_err(|e| e.to_string())
}
#[cfg(test)]
fn load_file(path: &Path) -> Result<V, String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v = serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    validate(&v)?;
    Ok(v)
}
fn btn(ui: &mut Ui, t: &str, on: bool) -> bool {
    ui.add(
        Button::new(RichText::new(t).color(if on {
            BG
        } else {
            Color32::from_rgb(216, 226, 237)
        }))
        .fill(if on {
            MINT
        } else {
            Color32::from_rgb(40, 52, 67)
        })
        .min_size(vec2(0., 29.)),
    )
    .clicked()
}
fn title(ui: &mut Ui, s: &str) {
    ui.add_space(6.);
    ui.label(RichText::new(s).size(16.).strong().color(MINT));
    ui.add_space(3.);
}
fn muted(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s).size(13.).color(DIM));
}
#[cfg(target_arch="wasm32")]
fn launch_args() -> std::iter::Empty<String> { std::iter::empty() }
#[cfg(not(target_arch="wasm32"))]
use std::env::args as launch_args;
fn setup(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = fs::read(r"/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc") {
        fonts
            .font_data
            .insert("cn".into(), FontData::from_owned(bytes).into());
        for f in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.get_mut(&f).unwrap().push("cn".into())
        }
    }
    let mut face = fonts.families[&FontFamily::Proportional].clone();
    if let Ok(bytes) = fs::read(r"/usr/share/fonts/truetype/liberation/LiberationSans-BoldItalic.ttf") {
        fonts
            .font_data
            .insert("readout".into(), FontData::from_owned(bytes).into());
        face.insert(0, "readout".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("readout".into()), face);
    let mut dialogue = fonts.families[&FontFamily::Proportional].clone();
    // Identical SC glyphs and metrics in the desktop and WASM builds.
    // 基础模式没有这份字形子集（build.rs 给的是空占位），空字节会让 epaint 解析 panic。
    let dialogue_cn: &'static [u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dialogue-sc.otf"));
    if !dialogue_cn.is_empty() {
        fonts
            .font_data
            .insert("dialogue-cn".into(), FontData::from_static(dialogue_cn).into());
        dialogue.insert(0, "dialogue-cn".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("dialogue".into()), dialogue);
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.selection.bg_fill = Color32::from_rgb(40, 97, 94);
    v.widgets.hovered.bg_fill = Color32::from_rgb(51, 85, 93);
    v.override_text_color = Some(Color32::from_rgb(224, 232, 241));
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(7., 7.);
        s.spacing.button_padding = vec2(9., 6.);
        s.spacing.interact_size.y = 27.;
        s.spacing.text_edit_width = 160.;
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(15.));
        }
    });
}
#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Pick,
    Tile,
    Bg,
}
struct Maker {
    hud: hud::Hud,
    canvas_state: canvas::Canvas,
    browser: cast::Browser,
    level_picker: bool,
    level_query: String,
    focus_search: bool,
    preview: preview::Preview,
    atlas_levels: V,
    audio: audio::Audio,
    avatar_open: bool,
    avatar_q: String,
    avatar_tab: usize,
    avatar_msg: String,
    tv: tv::Stage,
    guide: reference::Guide,
    lib: V,
    d: V,
    root: PathBuf,
    art: art::Art,
    file: Option<PathBuf>,
    saved: V,
    sel: usize,
    z: usize,
    paint: String,
    bg: String,
    tool: Tool,
    tab: usize,
    query: String,
    filter: String,
    undo: Vec<V>,
    redo: Vec<V>,
    note: String,
    run: Option<Play>,
    page: usize,
    span: bool,
    zoom: f32,
    target: usize,
    pair: bool,
    portal: bool,
    fall: bool,
    shot: bool,
    frames: u32,
    size: Option<(usize, usize, bool)>,
    drag: bool,
    solo_run: bool,
    game: bool,
    slot: Result<PathBuf, String>,
    record_open: bool,
    slotsel: String,
}
impl Maker {
    /// 打包版纯游戏窗口：隐藏编辑器外壳，直接进试玩。
    fn solo(&self) -> bool {
        cfg!(target_arch = "wasm32") && self.solo_run
    }
    fn new(ctx: &Context, game: Option<PathBuf>) -> Result<Self, String> {
        setup(ctx);
        let mut lib: V = load_library();
        terrain::extend(&mut lib);
        #[cfg(target_arch="wasm32")]
        let root = PathBuf::new();
        #[cfg(not(target_arch="wasm32"))]
        let mut root = std::env::current_exe().unwrap();
        #[cfg(not(target_arch="wasm32"))]
        while !root.join("HollowTV").is_dir() {
            if !root.pop() {
                root = std::env::current_dir().unwrap();
                break;
            }
        }
        let d = lib["maps"][0].clone();
        let art = art::Art::new(&lib, root.clone());
        let mut s = Self {
            hud: Default::default(),
            canvas_state: Default::default(),
            browser: cast::Browser::new(&lib),
            level_picker: launch_args().any(|a| a == "--levels"),
            level_query: String::new(),
            focus_search: true,
            preview: preview::Preview::new(&lib),
            atlas_levels: if cfg!(local_pack) {
                fs::read(root.join("事件参考/棋盘实战/index.json"))
                    .ok()
                    .and_then(|v| serde_json::from_slice(&v).ok())
                    .unwrap_or_default()
            } else {
                V::Null
            },
            audio: audio::Audio::new(&root),
            avatar_open: launch_args().any(|a| a == "--avatar"),
            avatar_q: String::new(),
            avatar_tab: 0,
            avatar_msg: String::new(),
            tv: tv::Stage::new(ctx),
            lib,
            saved: d.clone(),
            d,
            art,
            root,
            file: None,
            sel: 21,
            z: 0,
            paint: "floor".into(),
            guide: {
                let mut g = reference::Guide::default();
                if launch_args().any(|x| x == "--catalog") {
                    g.show_id("gate")
                }
                g
            },
            bg: String::new(),
            tool: Tool::Pick,
            tab: usize::from(launch_args().any(|a| a == "--events")),
            query: String::new(),
            filter: String::new(),
            undo: vec![],
            redo: vec![],
            note: "选择模式下左键框选，拖动选区移动。选择画笔后可填充选区。".into(),
            run: None,
            page: 0,
            span: false,
            zoom: 1.,
            target: 1,
            pair: true,
            portal: false,
            fall: false,
            shot: false,
            frames: 0,
            size: None,
            drag: false,
            solo_run: false,
            game: game.is_some(),
            slot: Ok(PathBuf::new()),
            record_open: false,
            slotsel: "1".into(),
        };
        s.slot = Ok(s.root.join("GridMaker.quick.json"));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = game {
            let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
            let spec: V = serde_json::from_str(data.trim_start_matches('\u{feff}'))
                .map_err(|e| e.to_string())?;
            let d = if spec["maps"].is_array() {
                scenes::build(&s.lib, &spec)?
            } else {
                spec
            };
            validate(&d)?;
            s.replace(d, None);
            s.avatar_open = false;
            s.guide.open = false;
            s.slot = standalone::slot(&s.d);
            s.run = Some(Play::new(&s.d)?);
            return Ok(s);
        }
        #[cfg(not(target_arch="wasm32"))]
        if let Some(arg) = std::env::args_os().nth(1) {
            let p = PathBuf::from(arg);
            if p.is_file()
                && p.extension().is_some_and(|x| {
                    x.eq_ignore_ascii_case("json") || x.eq_ignore_ascii_case("gridmaker")
                })
            {
                s.open(p)
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            s.solo_run = browser::standalone();
        }
        if launch_args().any(|a| a == "--audio") {
            s.audio.begin(&s.d)
        }
        if launch_args().any(|a| a == "--pickup") {
            s.d = scenes::build(
                &s.lib,
                &serde_json::from_str(if launch_args().any(|a| a == "--custom") {
                    include_str!(concat!(env!("OUT_DIR"), "/自定举物.json"))
                } else {
                    include_str!(concat!(env!("OUT_DIR"), "/拾取与主角复位.json"))
                })
                .unwrap(),
            )
            .unwrap();
            s.play();
        } else if launch_args().any(|a| a == "--layers") {
            let spec: V = serde_json::from_str(if launch_args().any(|a| a == "--actor") {
                include_str!(concat!(env!("OUT_DIR"), "/主角换装演示.json"))
            } else {
                include_str!(concat!(env!("OUT_DIR"), "/升降电视墙.json"))
            })
            .unwrap();
            s.d = scenes::build(&s.lib, &spec).unwrap();
            s.play();
            if launch_args().any(|a| a == "--screen") {
                let r = s.run.as_mut().unwrap();
                r.step(29, 0., &s.lib);
                r.step(30, 0., &s.lib);
            }
        } else if launch_args().any(|a| a == "--screen") {
            let spec: V =
                serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/旧站重启.json")))
                    .unwrap();
            s.d = scenes::build(&s.lib, &spec).unwrap();
            if launch_args().any(|a| a == "--battle") {
                s.d["cells"][11] = scenes::cell(&s.lib, &json!("battle")).unwrap();
            }
            s.play();
            s.run.as_mut().unwrap().step(11, 0., &s.lib);
        }
        if launch_args().any(|a| a == "--smoke") && launch_args().any(|a| a == "--board-demo")
        {
            s.d = scenes::build(
                &s.lib,
                &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/board-demo.scene.json"))).unwrap(),
            )
            .unwrap();
            s.saved = s.d.clone();
            s.filter = "预言之下".into();
            if launch_args().any(|a| a == "--dialog") {
                s.play();
                let p = s.run.as_mut().unwrap();
                p.d["audio"]["muted"] = json!(true);
                p.step(20, 0., &s.lib);
            }
        }
        if launch_args().any(|a| a == "--smoke") && launch_args().any(|a| a == "--journey") {
            s.journey_start(
                if let Some(n) =
                    launch_args().find_map(|s| s.strip_prefix("--step=")?.parse::<usize>().ok())
                {
                    n
                } else if launch_args().any(|a| a == "--boss") {
                    31
                } else if launch_args().any(|a| a == "--growth") {
                    63
                } else {
                    25
                },
            )
            .unwrap();
            s.run.as_mut().unwrap().d["audio"]["muted"] = json!(true);
        }
        if launch_args().any(|a| a == "--smoke-part1")
            && launch_args().any(|a| a == "--smoke")
        {
            s.d = toolbar::decode_level(&s.lib, include_str!(concat!(env!("OUT_DIR"), "/prophecy-01.scene.json"))).unwrap();
            s.saved = s.d.clone();
            s.play();
            let p = s.run.as_mut().unwrap();
            p.d["audio"]["muted"] = json!(true);
            if launch_args().any(|a| a == "--points") {
                for i in 43..=48 {
                    p.step(i, 0., &s.lib);
                }
                for n in [1usize, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1] {
                    let o = p.prompt.as_ref().unwrap()["options"][n - 1].clone();
                    p.choose(&o, 0.);
                }
            }
        }
        if launch_args().any(|a| a == "--quest") {
            s.tab = 4
        }
        if launch_args().any(|a| a == "--smoke-preview")
            && launch_args().any(|a| a == "--smoke")
        {
            s.sel = 0;
            layer_mut(&mut s.d, 0)[0]["ref"] = json!("Affected_EMP");
            s.saved = s.d.clone();
        }
        if launch_args().any(|a| a == "--smoke-bomb") && launch_args().any(|a| a == "--smoke")
        {
            s.d = scenes::build(
                &s.lib,
                &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/bomb.scene.json"))).unwrap(),
            )
            .unwrap();
            s.saved = s.d.clone();
            s.play();
            let r = s.run.as_mut().unwrap();
            r.d["audio"]["muted"] = json!(true);
            for i in 20..=22 {
                r.step(i, 0., &s.lib)
            }
            r.use_item(&s.d["mk17"]["db"][0]);
            r.step(21, 0., &s.lib);
        }
        if launch_args().any(|a| a == "--smoke-icons")
            && launch_args().any(|a| a == "--smoke")
        {
            s.tab = 2;
        }
        if launch_args().any(|a| a == "--smoke-hud") && launch_args().any(|a| a == "--smoke")
        {
            s.play();
            let p = s.run.as_mut().unwrap();
            p.d["audio"]["muted"] = json!(true);
            p.stats.insert("money".into(), 500);
            p.stats.insert("keys".into(), 1);
            p.stats.insert("energy".into(), 65);
            s.hud.open = launch_args().any(|a| a == "--picker");
        }
        if launch_args().any(|a| a == "--smoke-quarry")
            && launch_args().any(|a| a == "--smoke")
        {
            s.sel = 10;
            if launch_args().any(|a| a == "--dig") {
                s.play();
                let p = s.run.as_mut().unwrap();
                p.d["audio"]["muted"] = json!(true);
                p.step(9, 0., &s.lib);
                let o = p.prompt.as_ref().unwrap()["options"][0].clone();
                p.choose(&o, 0.);
                p.step(9, 0., &s.lib);
                p.step(10, 0., &s.lib);
            }
        }
        if launch_args().any(|a| a == "--smoke-quest") {
            s.play();
            if let Some(p) = s.run.as_mut() {
                p.d["audio"]["muted"] = json!(true);
                p.step(p.pos + 1, 0., &s.lib);
            }
        }
        Ok(s)
    }
    fn replace(&mut self, d: V, file: Option<PathBuf>) {
        self.canvas_state = Default::default();
        self.art.transition(&self.d, &d, &self.lib);
        self.browser = cast::Browser::new(&self.lib);
        self.preview = preview::Preview::new(&self.lib);
        self.d = d;
        self.saved = self.d.clone();
        self.z = ix(&self.d["level"]);
        self.sel = 0;
        self.target = 0;
        self.page = 0;
        self.tool = Tool::Pick;
        self.fall = false;
        self.portal = false;
        self.file = file;
        self.undo.clear();
        self.redo.clear();
        self.note = "工程已载入".into();

        self.tab = 0;
        self.zoom = 1.;
        self.query.clear();
        self.filter.clear();
        self.bg.clear()
    }
    fn confirm(&self) -> bool {
        self.saved == self.d
            || rfd::MessageDialog::new()
                .set_title("有未保存的修改")
                .set_description("丢弃未保存的修改并继续？")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }
    fn history(&mut self, forward: bool) {
        self.clear_selection();
        let (a, b) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(d) = a.pop() {
            self.art.transition(&self.d, &d, &self.lib);
            b.push(std::mem::replace(&mut self.d, d));
            self.z = self.z.min(maps(&self.d) - 1);
            self.sel = 0;
            self.page = 0;
        }
    }
    fn play(&mut self) {
        self.hud = Default::default();
        self.audio.stop();
        self.tv.reset();
        self.tv.clear_heights();
        if !self.game && self.run.is_some() {
            self.run = None;
            self.note = "返回编辑，试玩进度已重置".into()
        } else {
            match Play::new(&self.d) {
                Ok(r) => self.run = Some(r),
                Err(e) => self.note = e,
            }
        }
    }
    fn left(&mut self, ui: &mut Ui) {
        title(ui, "地图");
        for z in 0..maps(&self.d) {
            if ui
                .selectable_label(
                    self.z == z,
                    format!(
                        "{:02}  {}  ·  深度 {}",
                        z + 1,
                        map_name(&self.d, z),
                        depth(&self.d, z)
                    ),
                )
                .clicked()
            {
                self.z = z;
                self.tab = 0;
                self.fall = false;
                self.sel = 0;
                self.page = 0
            }
        }
        if maps(&self.d) < 12 && btn(ui, "＋ 新地图", false) {
            let n = ix(&self.d["w"]) * ix(&self.d["h"]);
            list(&mut self.d["others"]).push(V::Array(vec![
                tile(&self.lib, "blank")["cell"]
                    .clone();
                n
            ]));
            self.z = maps(&self.d) - 1;
            self.tab = 0;
            self.fall = false;
            self.tool = Tool::Pick;
            self.sel = 0
        }
        self.depth_ui(ui);
        if ui.small_button("调整尺寸…").clicked() {
            self.size = Some((ix(&self.d["w"]), ix(&self.d["h"]), false))
        }
        ui.separator();
        title(ui, "绘制工具");
        ui.horizontal(|ui| {
            if btn(ui, "选择", self.tool == Tool::Pick) {
                self.tool = Tool::Pick
            }
            if btn(ui, "背景", self.tool == Tool::Bg) {
                self.tool = Tool::Bg
            }
        });
        if self.tool == Tool::Bg {
            self.backgrounds(ui);
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .selectable_label(
                    !self.browser.tasks,
                    format!("基础 {}", arr(&self.lib["tiles"]).len()),
                )
                .clicked()
            {
                self.browser.tasks = false;
                self.browser.selected = None;
                self.tool = Tool::Pick
            }
            if ui
                .selectable_label(
                    self.browser.tasks,
                    format!("任务 {}", arr(&self.lib["events"]).len()),
                )
                .clicked()
            {
                self.browser.tasks = true;
                self.tool = Tool::Pick
            }
        });
        if self.browser.tasks {
            self.task_brushes(ui);
            return;
        }
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("搜索格子")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui|{
            for k in ["工程事件","本地图集","工程图片"] {
                if ui.selectable_label(self.filter==k,k).clicked(){self.filter=if self.filter==k{String::new()}else{k.into()};}
            }
        });
        let board = self.filter == "预言之下";
        if ui
            .selectable_label(
                board,
                if board {
                    "返回基础格"
                } else {
                    "预言之下 · 棋盘格"
                },
            )
            .clicked()
        {
            self.filter = if board {
                String::new()
            } else {
                "预言之下".into()
            };
        }
        self.palette(ui);
    }
    fn paint_at(&mut self, i: usize) {
        let z = self.z;
        self.sel = i;
        let route = &layer(&self.d, z)[i]["route17"];
        self.fall = route["mode"] == "fall";
        self.portal = route["mode"] == "portal";
        if route.is_object() {
            self.target = ix(&route["z"]);
            self.pair = route["pair"] == true
        }
        self.page = 0;
        if self.tool == Tool::Bg {
            let c = &mut layer_mut(&mut self.d, z)[i];
            c["bg"] = json!(self.bg);
            c["span17"] = json!(false);
            return;
        }
        if self.tool != Tool::Tile {
            return;
        }
        if self.browser.selected.is_none() {
            if let Some(art)=self.paint.strip_prefix("image:") {
                let c=&mut layer_mut(&mut self.d,z)[i];
                if c["t"]=="blank" {*c=tile(&self.lib,"floor")["cell"].clone();}
                c["ref"]=json!(art);self.note=format!("已设置格子图 · {art}");return;
            }
            if let Some(id)=self.paint.strip_prefix("live:") {
                if let Some((Ok(m),Ok(n)))=id.split_once(':').map(|(a,b)|(a.parse::<usize>(),b.parse::<usize>())) {
                    if m<maps(&self.d){let src=&layer(&self.d,m)[n];if !arr(&src["pages17"]).is_empty(){let cell=src.clone();self.unlink();layer_mut(&mut self.d,z)[i]=cell;self.note="已复用工程事件 · 共享原变量".into();return}}
                }
                self.note="事件源已变更，请重新选择".into();return;
            }
        }
        let old = &layer(&self.d, z)[i];
        let mut c = if let Some(idx) = self.browser.selected {
            self.tab = 0;
            cast::template(&self.lib, &self.lib["events"][idx][1])
        } else {
            self.tab = 0;
            if let Some(id) = self.paint.strip_prefix("item:") {
                if pickup_row(&self.d, id).is_none() {
                    self.tool = Tool::Pick;
                    self.note = "该道具已删除".into();
                    return;
                }
                let mut cell = tile(&self.lib, "customPickup")["cell"].clone();
                cell["itemId"] = json!(id);
                cell
            } else {
                tile(&self.lib, &self.paint)["cell"].clone()
            }
        };
        if c["t"] == "blank" {
            self.unlink();
            layer_mut(&mut self.d, z)[i] = c;
            return;
        }
        if c["route17"]["mode"] == "fall" {
            self.fall = true;
            self.portal = false;
            self.tab = 3;
            self.target = (0..maps(&self.d))
                .filter(|&k| depth(&self.d, k) > depth(&self.d, z))
                .min_by_key(|&k| depth(&self.d, k))
                .unwrap_or(z);
            self.tool = Tool::Pick;
        }
        c["bg"] = old["bg"].clone();
        c["span17"] = old["span17"].clone();
        for k in ["heightMode", "liftChannel"] {
            if !old[k].is_null() {
                c[k] = old[k].clone()
            }
        }
        if c["t"] == "start" {
            for k in 0..maps(&self.d) {
                for a in list(layer_mut(&mut self.d, k)) {
                    if a["t"] == "start" {
                        a["t"] = json!("floor");
                        a["ref"] = json!("")
                    }
                }
            }
        }
        self.unlink();
        layer_mut(&mut self.d, z)[i] = c;
    }
    fn draw_map(
        &mut self,
        ui: &mut Ui,
        full: Rect,
        mut base: Pos2,
        step: Vec2,
        unit: f32,
        response: &Response,
    ) {
        let time = ui.input(|i| i.time);
        let (d, z, sel) = self
            .run
            .as_ref()
            .map(|r| (&r.d, r.z, r.pos))
            .unwrap_or((&self.d, self.z, self.sel));
        let w = ix(&d["w"]);
        self.tv.cells.clear();
        let p = ui.painter_at(full);
        if let Some(r) = &self.run {
            if r.effect.0 == "EventState_CollapseFloor_01" {
                let u = ((time - r.effect.1) / 0.42).clamp(0., 1.) as f32;
                base.y += step.y * 0.72 * (1. - u).powi(3);
            }
        }
        for x in (0..full.width() as i32).step_by(24) {
            for y in (0..full.height() as i32).step_by(24) {
                p.circle_filled(
                    full.min + vec2(x as f32, y as f32),
                    1.,
                    Color32::from_rgb(37, 49, 63),
                );
            }
        }
        if let Some(r) = &self.run {
            let k = if let Some(prompt) = &r.prompt {
                prompt["speak"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(st(&prompt["ref"]))
            } else if !r.effect.0.is_empty() {
                &r.effect.0
            } else {
                avatar::key(d)
            };
            self.art.prioritize(k);
            let avatar = avatar::key(d);
            if k != avatar {
                let _ = self.art.frame(&p, d, avatar, time, avatar::crop(d, time));
            }
            let _ = self
                .art
                .frame(&p, d, k, time, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)));
        }
        // Request the perimeter first, before the many large road variants.
        let mut road = None;
        if self.run.is_some() && d["quest"]["follow"] == true {
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
            for c in arr(layer(d, z))
                .iter()
                .filter(|c| c["t"] == "wall" && c["ref"].is_string())
                .take(1)
            {
                let _ = self.art.frame(&p, d, st(&c["ref"]), time, uv);
            }
            if arr(layer(d, z)).iter().any(|c| c["connected"] == true) {
                road = self.art.frame(
                    &p,
                    d,
                    "EventIcon_Path_FullLink",
                    path_idle_time(time, 0),
                    uv,
                );
            }
        }
        // Fill the margins with inactive screens, without creating playable cells.
        if self.run.is_some() && step.x >= 9. {
            let lo=(full.min-base)/step;
            let hi=(full.max-base)/step;
            for y in lo.y.floor() as i32..hi.y.ceil() as i32 {
                for x in lo.x.floor() as i32..hi.x.ceil() as i32 {
                    if x>=0 && x<w as i32 && y>=0 && y<(arr(layer(d,z)).len()/w) as i32 { continue; }
                    let rect=Rect::from_min_size(base+vec2(x as f32,y as f32)*step,step).shrink(1.8);
                    if unit>=38. {
                        self.tv.draw(&p, rect, None, 0., Vec2::ZERO, -0.32);
                    } else {
                        p.rect_filled(rect,2,Color32::from_rgb(27,38,52));
                        p.rect_filled(rect.shrink(1.),2,BG);
                    }
                }
            }
        }
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut order = arr(layer(d, z))
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let lift = if let Some(r) = &self.run {
                    self.tv.height(z, i, r.elevation(i), time)
                } else {
                    0.
                };
                (i, c, lift)
            })
            .collect::<Vec<_>>();
        order.sort_by(|a, b| {
            (self.run.is_some() && a.0 == sel)
                .cmp(&(self.run.is_some() && b.0 == sel))
                .then_with(|| a.2.total_cmp(&b.2))
        });
        for (i, c, lift) in order {
            let x = i % w;
            let y = i / w;
            let rect = Rect::from_min_size(base + vec2(x as f32 * step.x, y as f32 * step.y), step)
                .shrink(1.8);
            if i != sel && !full.expand(step.x * 2.).intersects(rect) {
                continue;
            }
            let hover = pointer.is_some_and(|q| rect.contains(q)) && response.contains_pointer();
            let t = st(&c["t"]);
            let a = tile(&self.lib, t);
            let wall = matches!(t, "wall" | "blank");
            let selected = i == sel;
            let fogged = self.run.as_ref().is_some_and(|r| r.fogged(i));
            let edge = if fogged {
                BG
            } else if selected {
                GOLD
            } else if hover {
                MINT
            } else if wall {
                Color32::from_rgb(41, 53, 67)
            } else {
                Color32::from_rgb(79, 100, 123)
            };
            p.rect_filled(
                rect,
                8,
                if self.run.is_some() {
                    BG
                } else if wall {
                    Color32::from_rgb(22, 31, 41)
                } else {
                    Color32::from_rgb(41, 55, 71)
                },
            );
            p.rect_stroke(
                rect,
                8,
                Stroke::new(if selected { 3_f32 } else { 1.5_f32 }, edge),
                StrokeKind::Inside,
            );
            let inner = rect.shrink2(vec2(0.07 * unit, 0.085 * unit));
            p.rect_filled(inner, 6, BG);
            let (mut art, mut crop, mut label) = details::visual(d, z, c, a, i, time);
            if let Some(r) = &self.run {
                if c["box"] == true {
                    art = "EventIconItemBox".into();
                    label = "箱子".into()
                }
                if t == "lever" && art == "EventIconSwitchState_OFF" && r.power(num(&c["channel"]))
                {
                    art = "EventIconSwitchState_ON".into()
                }
                if t == "gate"
                    && r.power(num(&c["channel"]))
                    && (!c["trail"].is_string() || c["ref"] != c["trail"])
                {
                    art = "EventIcon_Path_Single".into();
                    label = "已通电".into()
                }
                if let Some(page) = r.page(i) {
                    art = st(&page["ref"]).into();
                    label = st(&page["name"]).into()
                } else if c["atlas"].is_object() && r.get(&format!("self:{z}:{i}")) > 0 {
                    art = st(&tile(&self.lib, "floor")["art"]).into();
                    label = "已完成".into()
                }
                if selected && r.prompt.is_some() && r.obstacle_at().is_none() {
                    if let Some(k) = r
                        .prompt
                        .as_ref()
                        .and_then(|v| {
                            v["speak"]
                                .as_str()
                                .filter(|x| !x.is_empty())
                                .or_else(|| v["ref"].as_str())
                        })
                        .filter(|k| !k.is_empty())
                    {
                        art = k.into()
                    }
                } else if selected {
                    art = avatar::key(d).into();
                    label = d["player"]["name"].as_str().unwrap_or("玩家").into();
                    crop = avatar::crop(d, time);
                }
            }
            if !crop.is_finite() {
                crop = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
            }
            if d["title"]=="预言之下 · 正篇" && !(selected && self.run.is_some()) {
                if z==0 && i==439 && c["name"]=="补给箱" && art=="EventIconHollowItem_Enhance" {art="OpeningTerminal".into();}
                if art.starts_with("EventIcon_RPG_Grass") && (t != "floor" || self.run.is_none() || c["trail"] != art.as_str() || !arr(&c["pages17"]).is_empty()) {
                    art = "EventIcon_Path_Single".into();
                }
            }
            if fogged {
                art.clear();
                label.clear();
            }
            if selected && self.art.film.as_ref().is_some_and(|(k, _)| k != &art) {
                self.art.film = None;
            }
            // Resolve legacy board art only after fog, actor and event overrides.
            if art == "EventIcon_RPG_Grass01" && c["trail"] == "EventIcon_RPG_Grass01" {
                let seed = (i as u32).wrapping_mul(0x9e3779b9) ^ (z as u32).wrapping_mul(0x85ebca6b);
                let variant = ((seed ^ (seed >> 16)).wrapping_mul(0x7feb352d) >> 30) as usize;
                art = ["EventIcon_RPG_Grass01", "EventIcon_RPG_Grass02", "EventIcon_RPG_Grass03", "EventIcon_RPG_Grass04"][variant].into();
            }
            if t == "coin" && art == "Item_Collect_Coin" && c["ref"] == "Item_Collect_Coin" {
                art = "BoardCoinFrames".into();
            }
            let timer = if art == "BoardCoinFrames" {
                time + (x + y) as f64 * 0.125
            } else if selected && art.starts_with("Prophecy_") {
                time - self.art.film.get_or_insert_with(|| (art.clone(), time)).1
            } else if c["connected"] == true && art.starts_with("EventIcon_Path_") {
                path_idle_time(time, i)
            } else if art == "EventIcon_RPG_Prophet"
                && self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.prompt.as_ref().is_some_and(|p| p["name"] == "分配点数"))
            {
                (time * 1.4).fract() * 0.20
            } else if art == "EventIcon_Path_Single"
                && c["span17"] != true
                && (st(&c["ref"]).is_empty() || c["bg"] == "floor" || t != "floor")
            {
                path_idle_time(time, i)
            } else {
                time
            };
            let drawn = if let Some(r) = &self.run {
                let mut base = self.art.frame(&p, d, &art, timer, crop);
                if base.is_none()
                    && !fogged
                    && !selected
                    && c["connected"] == true
                    && art.starts_with("EventIcon_Path_")
                {
                    base = road;
                }
                if base.is_none() && selected && !fogged && r.prompt.is_some() {
                    self.art.film = None;
                    let fallback = st(&c["ref"]);
                    base = self.art.frame(&p, d, fallback, timer, crop).or_else(|| {
                        self.art
                            .frame(&p, d, avatar::key(d), timer, avatar::crop(d, time))
                    });
                }
                // Warm adjacent one-shots while their destination tiles are visible.
                if !fogged
                    && x.abs_diff(sel % w) + y.abs_diff(sel / w) == 1
                    && matches!(
                        t,
                        "coin"
                            | "key"
                            | "chip"
                            | "hollowStar"
                            | "customPickup"
                            | "lever"
                            | "trap"
                            | "heal"
                            | "plate"
                            | "door"
                            | "vault"
                            | "beacon"
                    )
                {
                    let clip = c["arrivalClip"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(st(&a["clip"]));
                    if !clip.is_empty() {
                        let _ = self.art.frame(
                            &p,
                            d,
                            clip,
                            0.,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        );
                    }
                }
                let action = if selected && r.prompt.is_none() && !self.tv.active() {
                    self.art.once(
                        &p,
                        d,
                        &r.effect,
                        if r.held_item.is_empty() { 1. } else { 0.5 },
                        time,
                    )
                } else {
                    None
                };
                let bomb = r.bombs.iter().find(|b| b.z == z && b.at == i && !fogged);
                let mut frame = action.or(base);
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
                if let Some(b) = bomb {
                    let k = match b.left {
                        1 => "Bomberman_Idel3",
                        2 => "Bomberman_Idel2",
                        _ => "Bomberman_Idel1",
                    };
                    if !selected {
                        frame = self.art.frame(&p, d, k, time, uv).or(frame);
                        label.clear();
                    }
                    for key in [
                        k,
                        "Bomberman_Centerfire",
                        "Bomberman_Edgefire_Vertical",
                        "Bomberman_Edgefire_Horizontal",
                    ] {
                        let _ = self.art.frame(&p, d, key, 0., uv);
                    }
                }
                if let Some(&(start, k)) = r.flames.get(&i).filter(|_| !fogged) {
                    if (0.0..0.375).contains(&(time - start)) {
                        frame = self.art.frame(&p, d, k, time - start, uv).or(frame);
                        label.clear();
                    }
                }

                if action.is_some() {
                    label.clear()
                }
                if unit<38. && !selected && !self.tv.active() {
                    if let Some((tex,uv))=frame { p.image(tex,inner,uv,Color32::WHITE); }
                } else {
                    self.tv.draw(&p, rect, frame, 0., Vec2::ZERO, lift);
                }
                if action.is_some() && !r.held_item.is_empty() {
                    let t = (time - self.art.action_start(r.effect.1).unwrap_or(time)) * 0.5;
                    let screen = Rect::from_center_size(
                        rect.center() - vec2(0., rect.width() * 0.068),
                        vec2(rect.width() * 0.94, rect.width() * 0.79),
                    );
                    self.art.held(&p, d, &r.held_item, screen, t);
                }
                if let Some(b) = bomb {
                    let size = (unit * 0.17).clamp(9., 20.);
                    let at = rect.right_top() + vec2(-size * 1.55, size);
                    let tag = Rect::from_center_size(at, vec2(size * 2.6, size * 1.3));
                    let color = if b.left == 1 {
                        Color32::from_rgb(255, 90, 48)
                    } else {
                        GOLD
                    };
                    p.rect(
                        tag,
                        size * 0.55,
                        Color32::from_black_alpha(235),
                        (1., color),
                        StrokeKind::Inside,
                    );
                    p.circle_filled(at - vec2(size * 0.72, 0.), size * 0.24, color);
                    p.text(
                        at + vec2(size * 0.31, 0.),
                        Align2::CENTER_CENTER,
                        b.left.to_string(),
                        FontId::proportional(size),
                        Color32::WHITE,
                    );
                }
                self.tv.cells.push(tv::Cell {
                    rect,
                    frame,
                    i,
                    lift,
                });
                frame.is_some()
            } else {
                self.art.show(&p, d, &art, inner, timer, crop)
            };
            if self.run.is_none() && !drawn && wall {
                for n in 0..9 {
                    let y = inner.top() + inner.height() * (0.09 + n as f32 * 0.022);
                    let col = Color32::from_rgb(26, 42 - n * 2, 54 - n * 3);
                    p.line_segment(
                        [pos2(inner.left() + 3., y), pos2(inner.right() - 3., y)],
                        Stroke::new(1.2_f32, col),
                    );
                }
                p.circle_filled(pos2(rect.right() - 9., rect.bottom() - 4.), 1.3, DIM);
            }
            if !drawn && !fogged && t == "floor" {
                p.circle_filled(inner.center(), 3., DIM);
            }
            if !(self.run.is_some() && d["quest"]["hideLabels"] == true)
                && !label.is_empty()
                && unit > 42.
            {
                let font = FontId::proportional((unit * 0.145).clamp(11., 15.));
                let text = label
                    .chars()
                    .take((inner.width() / font.size) as usize)
                    .collect::<String>();
                let bar = Rect::from_min_max(
                    pos2(inner.left(), inner.bottom() - font.size - 5.),
                    inner.max,
                );
                p.rect_filled(bar, 3, Color32::from_black_alpha(195));
                p.text(
                    bar.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    if selected { GOLD } else { Color32::WHITE },
                );
            }
        }
        if let Some((map, pos, start, _)) = self.run.as_ref().and_then(|r| r.silver_burst) {
            let u = ((time-start)/1.16) as f32;
            if z == map && (0.0..1.0).contains(&u) {
                let origin = base + vec2((pos%w) as f32 * step.x, (pos/w) as f32 * step.y) + step*0.5;
                for j in 0..28 {
                    let a = j as f32 * 2.399963;
                    let v = (u*1.21 - (j%6) as f32 * 0.04).clamp(0.,1.);
                    let radius = (1.15 + (j%5) as f32 * 0.39)*unit*v;
                    let c = origin + vec2(a.cos()*radius,a.sin()*radius*0.7+unit*v*(v-0.82)*4.);
                    let alpha = (255.*(4.*(1.-v)).min(1.)) as u8;
                    let size = unit*0.27*(0.5+0.5*(a+v*12.).cos().abs());
                    hud::sprite(&mut self.art,&p,"Prophecy_Silver",c,size,Color32::from_white_alpha(alpha));
                    if j%3==0 {
                        let s=vec2(size*0.6,0.);
                        p.line_segment([c-s,c+s],Stroke::new(1_f32,Color32::from_white_alpha(alpha)));
                    }
                }
                ui.ctx().request_repaint();
            }
        }
    }
}
fn resized(src: &V, lib: &V, w: usize, h: usize, new: bool) -> V {
    let mut out = src.clone();
    let old = ix(&src["w"]);
    let old_h = ix(&src["h"]);
    for z in 0..maps(src) {
        let mut a = vec![tile(lib, "blank")["cell"].clone(); w * h];
        if new {
            a[0] = tile(lib, "start")["cell"].clone();
            a[w * h - 1] = tile(lib, "exit")["cell"].clone();
        } else {
            for y in 0..h.min(old_h) {
                for x in 0..w.min(old) {
                    let mut c = layer(src, z)[y * old + x].clone();
                    if ix(&c["route17"]["x"]) >= w || ix(&c["route17"]["y"]) >= h {
                        if c["route17"]["mode"] == "fall" {
                            c["route17"] = json!({"mode":"fall","pair":false})
                        } else {
                            c.as_object_mut().unwrap().remove("route17");
                        }
                    }
                    a[y * w + x] = c;
                }
            }
        }
        *layer_mut(&mut out, z) = V::Array(a);
    }
    out["w"] = json!(w);
    out["h"] = json!(h);
    if new {
        out["title"] = json!("未命名关卡");
        out["mk17"] = json!({"names":["地图 1"],"db":[],"seq":0})
    }
    out
}
// The default path sheet includes a high-contrast activation burst.
// Ping-pong the quiet idle frames (107..=134) with stable per-cell offsets.
fn path_idle_time(time: f64, cell: usize) -> f64 {
    let phase = (time * 24. + (cell % 54 * 17) as f64).rem_euclid(54.);
    (107. + (phase - 27.).abs()) / 24.
}
#[test]
fn idle_never_replays_the_activation_burst() {
    for i in 0..63 {
        for f in 0..332 {
            let frame = (path_idle_time(f as f64 / 24., i) * 24.).round() as usize;
            assert!((107..=134).contains(&frame));
        }
    }
    assert_ne!(path_idle_time(0., 0), path_idle_time(0., 1));
}
#[cfg(target_arch="wasm32")]
fn main() {}
#[cfg(not(target_arch="wasm32"))]
fn main() -> eframe::Result {
    let game = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("Game.json"))
        .filter(|p| p.is_file());
    eframe::run_native(
        if game.is_some() {
            "格间 · 游戏"
        } else {
            "格间 Maker   ·   桌面编辑器"
        },
        eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            viewport: ViewportBuilder::default()
                .with_inner_size([1480., 920.])
                .with_min_inner_size([1020., 680.]),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(Maker::new(&cc.egui_ctx, game)?))),
    )
}
impl eframe::App for Maker {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        Rgba::from(BG).to_array()
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let time = ctx.input(|i| i.time);
        #[cfg(target_arch="wasm32")]
        { browser::tick(self); }
        self.art.poll(ctx, time, &self.tv);
        if ctx.input(|i| i.viewport().close_requested()) && !self.shot && !self.confirm() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose)
        }
        let free = !self.audio.open
            && !self.avatar_open
            && !self.guide.open
            && !self.level_picker
            && self.size.is_none();
        if free && ctx.input(|i| i.key_pressed(Key::F5)) && !self.solo() {
            self.play()
        }
        if free && self.run.is_none() {
            let cmd = |key| ctx.input(|i| i.modifiers.command && i.key_pressed(key));
            if cmd(Key::S) {
                self.save(ctx.input(|i| i.modifiers.shift))
            }
            if cmd(Key::N) {
                self.size = Some((9, 5, true))
            }
            if cmd(Key::E) {
                self.export_level()
            }
            if cmd(Key::O) {
                if ctx.input(|i| i.modifiers.shift) {
                    self.level_picker = true
                } else {
                    self.open_project()
                }
            }
            if !ctx.wants_keyboard_input() {
                if cmd(Key::Z) {
                    self.history(ctx.input(|i| i.modifiers.shift))
                }
                if cmd(Key::Y) {
                    self.history(true)
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.clear_selection();
                    self.tool = Tool::Pick
                }
            }
        }
        if !self.solo() {
            TopBottomPanel::top("menu")
                .frame(Frame::new().fill(PANEL).inner_margin(11))
                .show(ctx, |ui| self.toolbar(ui));
        }
        let before = (!self.level_picker
            && self.run.is_none()
            && ctx.input(|i| !i.events.is_empty() || i.pointer.primary_down()))
        .then(|| self.d.clone());
        if !self.solo() {
        TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(BG).inner_margin(9))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        MINT,
                        if self.run.is_some() {
                            "试玩模式"
                        } else {
                            match self.tool {
                                Tool::Pick => "选择",
                                Tool::Bg => "背景画笔",
                                Tool::Tile if self.paint.starts_with("live:") => "工程事件",
                                Tool::Tile if self.paint.starts_with("image:") => "格子图",
                                Tool::Tile if self.paint.starts_with("item:") => {
                                    pickup_row(&self.d, &self.paint[5..])
                                        .map(|v| st(&v["name"]))
                                        .unwrap_or("道具")
                                }
                                Tool::Tile => self
                                    .browser
                                    .selected
                                    .map(|idx| st(&self.lib["events"][idx][1]["name"]))
                                    .unwrap_or(st(&tile(&self.lib, &self.paint)["label"])),
                            }
                        },
                    );
                    ui.separator();
                    ui.label(
                        self.run
                            .as_ref()
                            .map(|r| r.note.as_str())
                            .unwrap_or(&self.note),
                    );
                });
            });
        } // !self.solo()
        let solo = self.solo();
        if let Some(r) = &mut self.run {
            if !self.hud.busy() && !self.tv.active() && r.prompt.is_none() && !r.ended {
                let w = ix(&r.d["w"]);
                for (k, k2, delta) in [
                    (Key::ArrowLeft, Key::A, -1),
                    (Key::ArrowRight, Key::D, 1),
                    (Key::ArrowUp, Key::W, -(w as isize)),
                    (Key::ArrowDown, Key::S, w as isize),
                    (Key::Space, Key::Space, 0),
                ] {
                    if ctx.input(|i| {
                        !i.modifiers.command
                            && !i.modifiers.ctrl
                            && (i.key_pressed(k) || i.key_pressed(k2))
                    }) {
                        r.step((r.pos as isize + delta) as usize, time, &self.lib);
                        break;
                    }
                }
            }
            if !solo {
            SidePanel::right("stats")
                .default_width(285.)
                .show(ctx, |ui| {
                    title(ui, if self.game { "游戏状态" } else { "试玩状态" });
                    ui.horizontal_wrapped(|ui| {
                        let path = &self.slot;
                        if ui.button("快存 F6").clicked() || ctx.input(|i| i.key_pressed(Key::F6))
                        {
                            r.note = path
                                .clone()
                                .and_then(|p| {
                                    ensure_parent(&p)?;
                                    write_json(&r.snapshot(&self.d), &p)
                                })
                                .map(|_| "已写入快照".to_string())
                                .unwrap_or_else(|e| e)
                        }
                        let load =
                            ui.button("读档 F7").clicked() || ctx.input(|i| i.key_pressed(Key::F7));
                        let back =
                            ui.button("回溯 F8").clicked() || ctx.input(|i| i.key_pressed(Key::F8));
                        if load || back {
                            let result = if load {
                                path.clone()
                                    .and_then(|p| fs::read(p).map_err(|e| e.to_string()))
                                    .and_then(|s| {
                                        serde_json::from_slice(&s).map_err(|e| e.to_string())
                                    })
                                    .and_then(|v| Play::restore(&self.d, &v))
                                    .map(|state| *r = state)
                            } else {
                                r.rewind()
                            };
                            match result {
                                Ok(()) => {
                                    self.tv.reset();
                                    self.tv.clear_heights();
                                    self.audio.stop()
                                }
                                Err(e) => r.note = e,
                            }
                        }
                    });
                    if !self.audio.status.is_empty() {
                        muted(ui, &self.audio.status)
                    }
                    if let Some(t) = r.d["quest"]["objective"].as_str() {
                        ui.colored_label(MINT, t);
                    }
                    muted(ui, "方向键 / WASD 移动，空格互动");
                    ScrollArea::vertical().show(ui, |ui| {
                        for (k, t) in [
                            ("hp", "体力"),
                            ("money", "金币"),
                            ("stress", "压力"),
                            ("friends", "好友"),
                            ("supporters", "出战"),
                            ("level", "等级"),
                            ("xp", "经验"),
                            ("points", "属性点"),
                            ("attack", "攻击"),
                            ("defense", "防御"),
                            ("wins", "胜利"),
                            ("chips", "晶片"),
                            ("stars", "金色圆章"),
                            ("keys", "钥匙"),
                            ("steps", "步数"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(t);
                                ui.colored_label(GOLD, r.get(k).to_string());
                            });
                        }
                        for (name, ok) in r.objectives() {
                            ui.colored_label(
                                if ok { MINT } else { DIM },
                                format!("{} {name}", if ok { "完成" } else { "待办" }),
                            );
                        }
                        let pending = arr(&r.d["quest"]["goals"])
                            .iter()
                            .flat_map(|g| arr(&g["when"]))
                            .filter_map(|c| {
                                let key = st(&c["key"]);
                                let id = key.strip_prefix("doneEvent:")?;
                                (c["op"] == "ge" && r.get(key) < num(&c["n"])).then_some(id)
                            })
                            .collect::<Vec<_>>();
                        if !pending.is_empty() {
                            ui.collapsing(format!("待完成事件 · {}", pending.len()), |ui| {
                                let w = ix(&r.d["w"]);
                                for z in 0..maps(&r.d) {
                                    for (i, c) in arr(layer(&r.d, z)).iter().enumerate() {
                                        let id = st(&c["event16"]["id"]);
                                        if !id.is_empty() && pending.contains(&id) {
                                            ui.label(format!(
                                                "{}  ({},{})  {}",
                                                map_name(&r.d, z),
                                                i % w + 1,
                                                i / w + 1,
                                                st(&c["name"])
                                            ))
                                            .on_hover_text(id);
                                        }
                                    }
                                }
                            });
                        }
                        if !r.ending.is_empty() {
                            ui.colored_label(GOLD, format!("结局 · {}", r.ending));
                        }
                        ui.collapsing("人物关系", |ui| {
                            for a in arr(&r.d["quest"]["actors"]) {
                                let id = st(&a["id"]);
                                let state = r.get(&format!("actor:{id}")).clamp(0, 4) as usize;
                                ui.label(format!(
                                    "{} · {} {}",
                                    st(&a["name"]),
                                    ["未见", "认识", "好友", "敌对", "已击败"][state],
                                    if r.get(&format!("support:{id}")) > 0 {
                                        "已支援"
                                    } else {
                                        ""
                                    }
                                ));
                            }
                        });
                        title(ui, "工程数据");
                        for v in arr(&r.d["mk17"]["db"]).to_vec() {
                            let n = r.get(st(&v["id"]));
                            let gear = v["kind"] == "gear";
                            let state = if gear {
                                match n {
                                    2 => "已装备",
                                    1 => "背包",
                                    _ => "未获得",
                                }
                                .to_owned()
                            } else if v["kind"] == "sw" {
                                if n > 0 { "开" } else { "关" }.to_string()
                            } else {
                                n.to_string()
                            };
                            ui.horizontal(|ui| {
                                ui.label(st(&v["name"]));
                                ui.colored_label(MINT, state);
                                if n > 0
                                    && (gear
                                        || play::timed(&v)
                                        || v["kind"] == "item"
                                            && (num(&v["heal"]) > 0 || num(&v["energy"]) > 0))
                                    && ui
                                        .small_button(if gear {
                                            if n == 2 {
                                                "卸下"
                                            } else {
                                                "穿戴"
                                            }
                                        } else {
                                            "使用"
                                        })
                                        .clicked()
                                {
                                    r.use_item(&v)
                                }
                            });
                        }
                        title(ui, "事件记录");
                        for s in r.log.iter().rev().take(30) {
                            muted(ui, s)
                        }
                    });
                });
            } // !self.solo()
        } else {
            SidePanel::left("tools")
                .default_width(222.)
                .width_range(190.0..=310.)
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| self.left(ui));
                });
            SidePanel::right("inspector")
                .default_width(352.)
                .width_range(310.0..=560.)
                .show(ctx, |ui| self.inspector(ui));
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(14))
            .show(ctx, |ui| {
                if self.run.is_some() {
                    self.play_view(ui)
                } else {
                    self.canvas(ui)
                }
            });
        if self.run.is_none() && self.filter == "预言之下" {
            self.art.prioritize_map(layer(&self.d, self.z));
        }
        let held = ctx.input(|i| i.pointer.primary_down());
        if let Some((mut w, mut h, new)) = self.size {
            let mut ok = false;
            let mut cancel = false;
            let modal = Modal::new(Id::new("resize")).show(ctx, |ui| {
                title(
                    ui,
                    if new {
                        "新建工程"
                    } else {
                        "调整全部地图尺寸"
                    },
                );
                ui.add(Slider::new(&mut w, 3..=64).text("列数"));
                ui.add(Slider::new(&mut h, 3..=64).text("行数"));
                if !new {
                    muted(ui, "从左上角保留内容，缩小会裁掉边缘格子与越界连接。");
                }
                ui.horizontal(|ui| {
                    ok = btn(ui, "确定", true);
                    cancel = btn(ui, "取消", false);
                });
            });
            self.size = if cancel || modal.should_close() || ok {
                None
            } else {
                Some((w, h, new))
            };
            if ok && (!new || self.confirm()) {
                let doc = if new { &self.lib["maps"][1] } else { &self.d };
                let changed = resized(doc, &self.lib, w, h, new);
                if new {
                    self.replace(changed, None)
                } else {
                    self.d = changed;
                    self.sel = 0;
                    self.note = "地图尺寸已更新，可撤销".into()
                }
            }
        }
        if self.level_picker {
            self.open_level_dialog(ctx)
        }
        self.reference(ctx);
        self.avatar_panel(ctx);
        self.audio_panel(ctx);
        if let Some(r) = &mut self.run {
            self.tv.show(ctx, r, &mut self.art, time);
            let effect = r.effect.clone();
            let anim = self.tv.sound_clip(time).or_else(|| {
                self.art
                    .action_start(effect.1)
                    .filter(|_| !effect.0.is_empty())
                    .map(|start| {
                        (
                            effect.0.as_str(),
                            effect.1,
                            (time - start) * if r.held_item.is_empty() { 1. } else { 0.5 },
                        )
                    })
            });
            self.audio.sync(r, anim, &self.lib);
        }
        if let Some(before) = before.filter(|d| *d != self.d) {
            if !self.drag && !(self.undo.is_empty() && self.saved == self.d && self.file.is_none())
            {
                self.undo.push(before);
                if self.undo.len() > 45 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
            self.drag = held;
        }
        if !held {
            self.drag = false
        }
        if launch_args().any(|a| a == "--smoke-stability") {
            self.shot = true;
            if time > 1.5 && self.frames < 96 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                let shot = ctx.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                });
                if let Some(im) = shot {
                    use std::io::Write;
                    let mut out = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(self.root.join("Audit/Stability.csv"))
                        .unwrap();
                    let mut lit = 0;
                    let mut total = 0;
                    for c in im.pixels.iter().step_by(19) {
                        let v = c.r() as usize + c.g() as usize + c.b() as usize;
                        total += v;
                        if v > 250 {
                            lit += 1
                        }
                    }
                    writeln!(
                        out,
                        "{},{},{},{},{}",
                        self.frames,
                        total,
                        lit,
                        self.d != self.saved,
                        self.run.is_some()
                    )
                    .unwrap();
                    self.frames += 1;
                    match self.frames {
                        24 => self.replace(self.lib["maps"][1].clone(), None),
                        48 | 72 => self.play(),
                        96 => ctx.send_viewport_cmd(ViewportCommand::Close),
                        _ => {}
                    }
                }
            }
            if time > 25. {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
        if !self.game && launch_args().any(|x| x == "--smoke") {
            let pickup = launch_args().any(|a| a == "--pickup");
            if !pickup {
                self.frames += 1
            }
            let bomb = launch_args().any(|a| a == "--smoke-bomb");
            let delay = if launch_args().any(|a| a == "--smoke-part1" || a == "--journey") {
                if self.frames >= 100000 {
                    8.65
                } else {
                    8.0
                }
            } else if bomb && self.frames >= 100000 {
                0.12
            } else if pickup {
                [2.0, 0.53, 1.66, 1.03, 2.93, 1.20, 2.08][self.frames as usize]
            } else if launch_args()
                .any(|a| a == "--smoke-details" || a == "--board-demo" && self.run.is_none())
            {
                7.5
            } else if self.frames < 100000 {
                2.5
            } else {
                3.25
            };
            let start = if bomb && self.frames >= 100000 {
                self.run.as_ref().unwrap().flames[&22].0
            } else if pickup {
                if self.frames == 0 {
                    0.
                } else {
                    self.art
                        .action_start(self.run.as_ref().unwrap().effect.1)
                        .unwrap_or(time)
                }
            } else {
                0.
            };
            if time - start > delay && !self.shot {
                self.shot = true;
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = shot {
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                let _ = image::save_buffer(
                    self.root
                        .join(if launch_args().any(|a| a == "--journey") {
                            if launch_args().any(|a| a == "--boss") {
                                if self.frames >= 100000 {
                                    "Audit/ScriptSpeech.png"
                                } else {
                                    "Audit/ScriptSpeechA.png"
                                }
                            } else {
                                if self.frames >= 100000 {
                                    if launch_args().any(|a| a == "--growth") {
                                        "Audit/ScriptGrowth.png"
                                    } else {
                                        "Audit/ScriptPoints.png"
                                    }
                                } else {
                                    "Audit/ScriptPointsA.png"
                                }
                            }
                        } else if launch_args().any(|a| a == "--smoke-part1") {
                            if self.tv.active() {
                                "Audit/ProphecyPoints.png"
                            } else {
                                "Audit/ProphecyStart.png"
                            }
                        } else if launch_args().any(|a| a == "--board-demo") {
                            if self.run.is_none() {
                                "Audit/BoardPalette.png"
                            } else if self.frames < 100000 {
                                "Audit/BoardDialog.png"
                            } else {
                                "Audit/BoardResult.png"
                            }
                        } else if bomb {
                            if self.frames < 100000 {
                                "Audit/BombTimer.png"
                            } else {
                                "Audit/BombBlast.png"
                            }
                        } else if launch_args().any(|a| a == "--smoke-icons") {
                            "Audit/HudIcons.png"
                        } else if launch_args().any(|a| a == "--smoke-hud") {
                            if self.hud.open {
                                "Audit/HudPicker.png"
                            } else {
                                "Audit/Hud.png"
                            }
                        } else if launch_args().any(|a| a == "--smoke-quarry") {
                            if self.run.is_none() {
                                "Audit/QuarryPanel.png"
                            } else if self.frames < 100000 {
                                "Audit/DigPrompt.png"
                            } else {
                                "Audit/DigResult.png"
                            }
                        } else if launch_args().any(|a| a == "--smoke-preview") {
                            if self.frames < 100000 {
                                "Audit/PreviewA.png"
                            } else {
                                "Audit/PreviewB.png"
                            }
                        } else if launch_args().any(|a| a == "--smoke-gallery") {
                            if self.frames < 100000 {
                                "Audit/GalleryA.png"
                            } else {
                                "Audit/GalleryB.png"
                            }
                        } else if launch_args().any(|a| a == "--smoke-quest") {
                            if self.frames < 100000 {
                                "Audit/QuestA.png"
                            } else {
                                "Audit/QuestB.png"
                            }
                        } else if self.tab == 4 {
                            "Audit/QuestPanel.png"
                        } else if pickup && launch_args().any(|a| a == "--custom") {
                            [
                                "Audit/Held0.png",
                                "Audit/Held1.png",
                                "Audit/Held2.png",
                                "Audit/Held3.png",
                                "Audit/Held4.png",
                                "Audit/Held5.png",
                                "Audit/Held6.png",
                            ][self.frames as usize]
                        } else if pickup {
                            [
                                "Audit/Pickup0.png",
                                "Audit/Pickup1.png",
                                "Audit/Pickup2.png",
                                "Audit/Pickup3.png",
                                "Audit/Pickup4.png",
                                "Audit/Pickup5.png",
                                "Audit/Pickup6.png",
                            ][self.frames as usize]
                        } else if launch_args().any(|a| a == "--layers") {
                            match (self.tv.active(), self.frames < 100000) {
                                (true, true) => "Audit/WallZoom.png",
                                (true, false) => "Audit/WallZoom2.png",
                                (false, true) => "Audit/WallOff.png",
                                (false, false) => "Audit/WallOn.png",
                            }
                        } else if self.tv.active() {
                            if launch_args().any(|a| a == "--battle") {
                                if self.frames < 100000 {
                                    "Audit/Battle1.png"
                                } else {
                                    "Audit/Battle2.png"
                                }
                            } else if self.frames < 100000 {
                                "Audit/Zoom1.png"
                            } else {
                                "Audit/Zoom2.png"
                            }
                        } else if self.audio.open {
                            if launch_args().any(|x| x == "--markers") {
                                "Audit/AudioMarkers.png"
                            } else {
                                "Audit/Audio.png"
                            }
                        } else if self.avatar_open {
                            "Audit/Avatar.png"
                        } else if self.guide.open {
                            "Audit/GridMaker-Catalog.png"
                        } else if self.tab == 1 {
                            "Audit/GridMaker-Events.png"
                        } else {
                            if launch_args().any(|a| a == "--smoke-selection") {
                                "Audit/Selection.png"
                            } else if self.level_picker {
                                "Audit/LevelPicker.png"
                            } else {
                                "Audit/EditorToolbar.png"
                            }
                        }),
                    &bytes,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                );
                if self.frames < 100000 && launch_args().any(|a| a == "--smoke-silver") {
                    let run = self.run.as_mut().unwrap();
                    let option = run.prompt.as_ref().unwrap()["options"][0].clone();
                    run.choose(&option,time);
                    self.tv.reset();
                    self.frames = 100000;
                    self.shot = false;
                } else if bomb && self.frames < 100000 {
                    self.run.as_mut().unwrap().step(20, time, &self.lib);
                    self.frames = 100000;
                    self.shot = false;
                } else if pickup {
                    if self.frames == 6 {
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    } else {
                        if self.frames % 2 == 0 {
                            let r = self.run.as_mut().unwrap();
                            r.step(r.pos + 1, time, &self.lib)
                        }
                        self.frames += 1;
                        self.shot = false;
                    }
                } else if self.frames < 100000 && launch_args().any(|a| a == "--smoke-preview") {
                    self.frames = 100000;
                    self.shot = false
                } else if (self.tv.active() || launch_args().any(|a| a == "--layers" || a == "--journey"))
                    && self.frames < 100000
                {
                    if !self.tv.active() && launch_args().any(|a|a=="--layers") {
                        self.run.as_mut().unwrap().step(29, time, &self.lib);
                    }
                    self.frames = 100000;
                    self.tv.auto_pick =
                        launch_args().any(|a| a == "--battle" || a == "--smoke-quarry");
                    self.shot = false
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            if time > (if pickup { 18. } else { 10. }) {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}
