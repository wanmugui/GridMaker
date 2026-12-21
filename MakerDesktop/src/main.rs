#![windows_subsystem = "windows"]
use eframe::egui::*;
use serde_json::{json, Value as V};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
mod art;
mod audio;
mod avatar;
mod play;
mod reference;
#[cfg(test)]
mod tests;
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
mod standalone;
fn save_file(d: &V, path: &Path) -> Result<(), String> {
    validate(d)?;
    write_json(d, path)
}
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
fn setup(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    if let Some(bytes) = [
        r"C:\Windows\Fonts\msyh.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/System/Library/Fonts/PingFang.ttc",
    ]
    .iter()
    .find_map(|p| fs::read(p).ok())
    {
        fonts
            .font_data
            .insert("cn".into(), FontData::from_owned(bytes).into());
        for f in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.get_mut(&f).unwrap().push("cn".into())
        }
    }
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
    game: bool,
    slot: Result<PathBuf, String>,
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
    shot: bool,
    frames: u32,
    size: Option<(usize, usize, bool)>,
    drag: bool,
}
impl Maker {
    fn new(cc: &eframe::CreationContext, game: Option<PathBuf>) -> Result<Self, String> {
        setup(&cc.egui_ctx);
        let lib: V =
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/library.json"))).unwrap();
        let mut root = std::env::current_exe().unwrap();
        while !root.join("HollowTV").is_dir() {
            if !root.pop() {
                root = std::env::current_dir().unwrap();
                break;
            }
        }
        let d = lib["maps"][0].clone();
        let art = art::Art::new(&lib, root.clone());
        let mut s = Self {
            game: game.is_some(),
            slot: Ok(root.join("GridMaker.quick.json")),
            audio: audio::Audio::new(&root),
            avatar_open: std::env::args().any(|a| a == "--avatar"),
            avatar_q: String::new(),
            avatar_tab: 0,
            avatar_msg: String::new(),
            tv: tv::Stage::new(&cc.egui_ctx),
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
                if std::env::args().any(|x| x == "--catalog") {
                    g.show_id("gate")
                }
                g
            },
            bg: String::new(),
            tool: Tool::Pick,
            tab: usize::from(std::env::args().any(|a| a == "--events")),
            query: String::new(),
            filter: String::new(),
            undo: vec![],
            redo: vec![],
            note: "单击选中格子，双击编辑事件。选择左侧画笔可连续绘制。".into(),
            run: None,
            page: 0,
            span: false,
            zoom: 1.,
            target: 1,
            pair: true,
            portal: false,
            shot: false,
            frames: 0,
            size: None,
            drag: false,
        };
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
        if let Some(arg) = std::env::args_os().nth(1) {
            let p = PathBuf::from(arg);
            if p.is_file() && p.extension().is_some_and(|x| x == "json") {
                s.open(p)
            }
        }
        if std::env::args().any(|a| a == "--audio") {
            s.audio.begin(&s.d)
        }
        if std::env::args().any(|a| a == "--pickup") {
            s.d = scenes::build(
                &s.lib,
                &serde_json::from_str(if std::env::args().any(|a| a == "--custom") {
                    include_str!(concat!(env!("OUT_DIR"), "/自定举物.json"))
                } else {
                    include_str!(concat!(env!("OUT_DIR"), "/拾取与主角复位.json"))
                })
                .unwrap(),
            )
            .unwrap();
            s.play();
        } else if std::env::args().any(|a| a == "--layers") {
            let spec: V = serde_json::from_str(if std::env::args().any(|a| a == "--actor") {
                include_str!(concat!(env!("OUT_DIR"), "/主角换装演示.json"))
            } else {
                include_str!(concat!(env!("OUT_DIR"), "/升降电视墙.json"))
            })
            .unwrap();
            s.d = scenes::build(&s.lib, &spec).unwrap();
            s.play();
            if std::env::args().any(|a| a == "--screen") {
                let r = s.run.as_mut().unwrap();
                r.step(29, 0., &s.lib);
                r.step(30, 0., &s.lib);
            }
        } else if std::env::args().any(|a| a == "--screen") {
            let spec: V =
                serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/旧站重启.json")))
                    .unwrap();
            s.d = scenes::build(&s.lib, &spec).unwrap();
            if std::env::args().any(|a| a == "--battle") {
                s.d["cells"][11] = scenes::cell(&s.lib, &json!("battle")).unwrap();
            }
            s.play();
            s.run.as_mut().unwrap().step(11, 0., &s.lib);
        }
        if std::env::args().any(|a| a == "--quest") {
            s.tab = 4
        }
        if std::env::args().any(|a| a == "--smoke-quest") {
            s.play();
            if let Some(p) = s.run.as_mut() {
                p.d["audio"]["muted"] = json!(true);
                p.step(p.pos + 1, 0., &s.lib);
            }
        }
        Ok(s)
    }
    fn replace(&mut self, d: V, file: Option<PathBuf>) {
        self.d = d;
        self.saved = self.d.clone();
        self.z = ix(&self.d["level"]);
        self.sel = 0;
        self.target = 0;
        self.page = 0;
        self.tool = Tool::Pick;
        self.file = file;
        self.undo.clear();
        self.redo.clear();
        self.note = "工程已载入".into();
        self.art = art::Art::new(&self.lib, self.root.clone());
        self.bg.clear()
    }
    fn open(&mut self, p: PathBuf) {
        if let Some(s) = fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<V>(s.trim_start_matches('\u{feff}')).ok())
            .filter(|s| s["maps"].is_array())
        {
            match scenes::build(&self.lib, &s) {
                Ok(d) => {
                    self.replace(d, None);
                    self.note = "已导入场景，请另存工程".into()
                }
                Err(e) => self.note = e,
            }
            return;
        }
        match load_file(&p) {
            Ok(d) => self.replace(d, Some(p)),
            Err(e) => self.note = e,
        }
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
    fn save(&mut self, other: bool) {
        let p = if other { None } else { self.file.clone() }.or_else(|| {
            rfd::FileDialog::new()
                .set_directory(&self.root)
                .add_filter("格间工程", &["json"])
                .set_file_name("格间地图.json")
                .save_file()
        });
        if let Some(mut p) = p {
            if p.extension().is_none() {
                p.set_extension("json");
            }
            match save_file(&self.d, &p) {
                Ok(()) => {
                    self.note = format!("已保存  {}", p.display());
                    self.file = Some(p);
                    self.saved = self.d.clone()
                }
                Err(e) => self.note = format!("保存失败  {e}"),
            }
        }
    }
    fn history(&mut self, forward: bool) {
        let (a, b) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(d) = a.pop() {
            b.push(std::mem::replace(&mut self.d, d));
            self.z = self.z.min(maps(&self.d) - 1);
            self.sel = 0;
            self.page = 0;
            self.art = art::Art::new(&self.lib, self.root.clone())
        }
    }
    fn play(&mut self) {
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
    fn toolbar(&mut self, ui: &mut Ui) {
        if self.game {
            ui.horizontal(|ui| {
                if ui.button("重新开始 F5").clicked() {
                    self.play()
                }
                ui.checkbox(&mut self.tv.light, "冷光质感");
                if let Some(r) = &self.run {
                    if r.ended {
                        ui.colored_label(GOLD, format!("{} · {}　F5 重新开始", r.ending, r.note));
                    }
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("格间  /  MAKER")
                    .strong()
                    .size(19.)
                    .color(MINT),
            );
            ui.separator();
            if self.run.is_none() {
                if ui.button("声音").clicked() {
                    self.audio.begin(&self.d)
                }
                if ui.button("主角形象").clicked() {
                    self.avatar_open = true;
                    self.avatar_msg.clear()
                }
                if btn(ui, "事件手册", true) {
                    self.guide.open = true
                }
                if ui.button("校验").clicked() {
                    self.note = match scenes::check(&self.lib, &self.d) {
                        Ok(w) if w.is_empty() => "工程结构通过校验".into(),
                        Ok(w) => format!("{} 条提示 · {}", w.len(), w[0]),
                        Err(e) => e,
                    }
                }
                ui.menu_button("新建与示例", |ui| {
                    if ui.button("新空白工程…").clicked() {
                        self.size = Some((9, 5, true));
                        ui.close_menu()
                    }
                    ui.separator();
                    for i in [1, 0, 2, 3, 4] {
                        if ui.button(st(&self.lib["maps"][i]["title"])).clicked() && self.confirm()
                        {
                            self.replace(self.lib["maps"][i].clone(), None);
                            ui.close_menu()
                        }
                    }
                });
                if btn(ui, "打开", false) {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_directory(&self.root)
                        .add_filter("格间工程", &["json"])
                        .pick_file()
                    {
                        if self.confirm() {
                            self.open(p)
                        }
                    }
                }
                if btn(ui, "保存", false) {
                    self.save(false)
                }
                if btn(ui, "另存为", false) {
                    self.save(true)
                }
                if btn(ui, "打包游戏", false) {
                    self.note =
                        standalone::pack(&self.d).unwrap_or_else(|e| format!("打包失败：{e}"));
                }
                if btn(ui, "撤销", false) {
                    self.history(false)
                }
                if btn(ui, "重做", false) {
                    self.history(true)
                }
            } else if btn(ui, "重新开始", false) {
                self.run = None;
                self.play()
            }
            if self.run.is_some() {
                ui.checkbox(&mut self.tv.light, "冷光质感");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn(
                    ui,
                    if self.run.is_none() {
                        "▶  试玩   F5"
                    } else {
                        "返回编辑   F5"
                    },
                    true,
                ) {
                    self.play()
                }
                if self.d != self.saved {
                    ui.colored_label(GOLD, "未保存");
                }
                ui.add(Label::new(st(&self.d["title"])).truncate());
            });
        });
    }
    fn left(&mut self, ui: &mut Ui) {
        title(ui, "地图");
        for z in 0..maps(&self.d) {
            if ui
                .selectable_label(
                    self.z == z,
                    format!("{:02}    {}", z + 1, map_name(&self.d, z)),
                )
                .clicked()
            {
                self.z = z;
                self.sel = 0;
                self.page = 0
            }
        }
        if maps(&self.d) < 12 && btn(ui, "＋ 新地图", false) {
            let n = ix(&self.d["w"]) * ix(&self.d["h"]);
            list(&mut self.d["others"]).push(V::Array(vec![
                tile(&self.lib, "floor")["cell"]
                    .clone();
                n
            ]));
            self.z = maps(&self.d) - 1;
            self.sel = 0
        }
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
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("搜索格子")
                .desired_width(f32::INFINITY),
        );
        self.palette(ui);
    }
    fn paint_at(&mut self, i: usize) {
        let z = self.z;
        self.sel = i;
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
        let old = &layer(&self.d, z)[i];
        let mut c = tile(&self.lib, &self.paint)["cell"].clone();
        c["bg"] = old["bg"].clone();
        c["span17"] = old["span17"].clone();
        for k in ["heightMode", "liftChannel"] {
            if !old[k].is_null() {
                c[k] = old[k].clone()
            }
        }
        if self.paint == "start" {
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
    fn canvas(&mut self, ui: &mut Ui) {
        let time = ui.input(|i| i.time);
        let (d, z, sel) = self
            .run
            .as_ref()
            .map(|r| (&r.d, r.z, r.pos))
            .unwrap_or((&self.d, self.z, self.sel));
        let (w, h) = (ix(&d["w"]), ix(&d["h"]));
        ui.horizontal(|ui| {
            title(ui, &map_name(d, z));
            muted(
                ui,
                format!("{} × {}   /   X {}   Y {}", w, h, sel % w + 1, sel / w + 1),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("适应").clicked() {
                    self.zoom = 1.
                }
                ui.add(Slider::new(&mut self.zoom, 0.45..=2.5).show_value(false));
            });
        });
        let size = ui.available_size();
        let unit = ((size.x - 26.) / w as f32)
            .min((size.y - 24.) / h as f32 / 0.9)
            .clamp(25., 174.)
            * self.zoom;
        let step = vec2(unit, unit * 0.9);
        self.tv.cells.clear();
        let mut hit = None;
        ScrollArea::both()
            .id_salt("stage")
            .drag_to_scroll(false)
            .show(ui, |ui| {
                let (full, response) = ui.allocate_exact_size(
                    vec2(size.x.max(step.x * w as f32), size.y.max(step.y * h as f32)),
                    Sense::click_and_drag(),
                );
                let p = ui.painter_at(full);
                let base = full.center() - vec2(step.x * w as f32, step.y * h as f32) * 0.5;
                for x in (0..full.width() as i32).step_by(24) {
                    for y in (0..full.height() as i32).step_by(24) {
                        p.circle_filled(
                            full.min + vec2(x as f32, y as f32),
                            1.,
                            Color32::from_rgb(37, 49, 63),
                        );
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
                    let rect = Rect::from_min_size(
                        base + vec2(x as f32 * step.x, y as f32 * step.y),
                        step,
                    )
                    .shrink(1.8);
                    let hover =
                        pointer.is_some_and(|q| rect.contains(q)) && response.contains_pointer();
                    if hover
                        && (response.clicked()
                            || response.dragged()
                            || response.double_clicked()
                            || response.secondary_clicked())
                    {
                        hit = Some((i, response.double_clicked(), response.secondary_clicked()))
                    }
                    let t = st(&c["t"]);
                    let a = tile(&self.lib, t);
                    let wall = t == "wall";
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
                    let mut art = st(&c["ref"]).to_owned();
                    if art.is_empty() {
                        art = st(&a["art"]).into()
                    }
                    if let Some(id) = c["img"].as_u64() {
                        art = format!("img{id}")
                    }
                    let bg = st(&c["bg"]);
                    let mut crop = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
                    if !bg.is_empty() && matches!(t, "floor" | "blank" | "wall") {
                        art = match bg {
                            "wall" => "".into(),
                            "floor" => "EventIcon_Path_Single".into(),
                            _ => bg.into(),
                        };
                        if c["span17"] == true {
                            crop = Rect::from_min_size(
                                pos2(x as f32 / w as f32, y as f32 / h as f32),
                                vec2(1. / w as f32, 1. / h as f32),
                            )
                        }
                    }
                    let mut label = if !st(&c["name"]).is_empty() {
                        st(&c["name"]).to_string()
                    } else if matches!(t, "floor" | "wall" | "blank") {
                        String::new()
                    } else {
                        st(&a["label"]).to_string()
                    };
                    if c["route17"].is_object() {
                        let route = &c["route17"];
                        art = if route["mode"] == "portal" {
                            "EventIconTeleport"
                        } else {
                            [
                                "EventIconConveryerBelt_Right_Single",
                                "EventIconConveryerBelt_Down_Single",
                                "EventIconConveryerBelt_Left_Single",
                                "EventIconConveryerBelt_Up_Single",
                            ][ix(&route["dir"]) % 4]
                        }
                        .into();
                        label = format!("→ {}", map_name(d, ix(&route["z"])));
                        crop = Rect::EVERYTHING
                    }
                    let timer = time;
                    if t == "chip" && art == "EventIconStory01_ActivatedCrystal" {
                        art = "ChipStill".into()
                    }
                    if t == "coin" && art == "EventIconGetCoin" {
                        art = "Item_Collect_Coin".into()
                    }
                    if t == "start" && d["player"]["ref"].is_string() {
                        art = avatar::key(d).into();
                        crop = avatar::crop(d, time)
                    }
                    if let Some(r) = &self.run {
                        if c["box"] == true {
                            art = "EventIconItemBox".into();
                            label = "箱子".into()
                        }
                        if t == "lever"
                            && art == "EventIconSwitchState_OFF"
                            && r.power(num(&c["channel"]))
                        {
                            art = "EventIconSwitchState_ON".into()
                        }
                        if t == "gate" && r.power(num(&c["channel"])) {
                            art = "EventIcon_Path_Single".into();
                            label = "已通电".into()
                        }
                        if let Some(page) = r.page(i) {
                            art = st(&page["ref"]).into();
                            label = st(&page["name"]).into()
                        }
                        if selected && r.prompt.is_some() {
                            if let Some(k) = r
                                .prompt
                                .as_ref()
                                .and_then(|v| v["ref"].as_str())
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
                    if fogged {
                        art.clear();
                        label.clear();
                    }
                    let drawn = if let Some(r) = &self.run {
                        let base = self.art.frame(&p, d, &art, timer, crop);
                        // Warm adjacent one-shots while their destination tiles are visible.
                        if !fogged
                            && x.abs_diff(sel % w) + y.abs_diff(sel / w) == 1
                            && matches!(
                                t,
                                "coin"
                                    | "key"
                                    | "chip"
                                    | "hollowStar"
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
                        let frame = action.or(base);
                        if action.is_some() {
                            label.clear()
                        }
                        self.tv.draw(&p, rect, frame, 0., Vec2::ZERO, lift);
                        if action.is_some() && !r.held_item.is_empty() {
                            let t =
                                (time - self.art.action_start(r.effect.1).unwrap_or(time)) * 0.5;
                            let screen = Rect::from_center_size(
                                rect.center() - vec2(0., rect.width() * 0.068),
                                vec2(rect.width() * 0.94, rect.width() * 0.79),
                            );
                            self.art.held(&p, d, &r.held_item, screen, t);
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
                    if !label.is_empty() && unit > 42. {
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
            });
        if let Some((i, double, right)) = hit {
            if let Some(r) = &mut self.run {
                if !self.tv.active() {
                    r.step(i, time, &self.lib)
                }
            } else {
                if right || double {
                    self.tool = Tool::Pick
                }
                self.paint_at(i);
                if double {
                    self.tab = 1
                }
            }
        }
    }
}
fn resized(src: &V, lib: &V, w: usize, h: usize, new: bool) -> V {
    let mut out = src.clone();
    let old = ix(&src["w"]);
    let old_h = ix(&src["h"]);
    for z in 0..maps(src) {
        let mut a = vec![tile(lib, "floor")["cell"].clone(); w * h];
        if new {
            a[0] = tile(lib, "start")["cell"].clone();
            a[w * h - 1] = tile(lib, "exit")["cell"].clone();
        } else {
            for y in 0..h.min(old_h) {
                for x in 0..w.min(old) {
                    let mut c = layer(src, z)[y * old + x].clone();
                    if ix(&c["route17"]["x"]) >= w || ix(&c["route17"]["y"]) >= h {
                        c.as_object_mut().unwrap().remove("route17");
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
        out["title"] = json!("未命名地图");
        out["mk17"] = json!({"names":["地图 1"],"db":[],"seq":0})
    }
    out
}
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
            viewport: ViewportBuilder::default()
                .with_inner_size([1480., 920.])
                .with_min_inner_size([1020., 680.]),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(Maker::new(cc, game)?))),
    )
}
impl eframe::App for Maker {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let time = ctx.input(|i| i.time);
        self.art.poll(ctx, time);
        if ctx.input(|i| i.viewport().close_requested()) && !self.shot && !self.confirm() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose)
        }
        if !self.audio.open
            && !self.avatar_open
            && !self.guide.open
            && ctx.input(|i| i.key_pressed(Key::F5))
        {
            self.play()
        }
        if self.run.is_none() {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) {
                self.save(false)
            }
            if !self.audio.open
                && !self.avatar_open
                && !self.guide.open
                && !ctx.wants_keyboard_input()
            {
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                    self.history(false)
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.tool = Tool::Pick
                }
            }
        }
        TopBottomPanel::top("menu")
            .frame(Frame::new().fill(PANEL).inner_margin(11))
            .show(ctx, |ui| self.toolbar(ui));
        let before = (self.run.is_none()
            && ctx.input(|i| !i.events.is_empty() || i.pointer.primary_down()))
        .then(|| self.d.clone());
        TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(BG).inner_margin(9))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        MINT,
                        if self.game {
                            "游戏"
                        } else if self.run.is_some() {
                            "试玩模式"
                        } else {
                            match self.tool {
                                Tool::Pick => "选择",
                                Tool::Bg => "背景画笔",
                                Tool::Tile => st(&tile(&self.lib, &self.paint)["label"]),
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
        if let Some(r) = &mut self.run {
            if !self.tv.active() && r.prompt.is_none() && !r.ended {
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
            SidePanel::right("stats")
                .default_width(285.)
                .show(ctx, |ui| {
                    title(
                        ui,
                        if self.game {
                            "游戏状态"
                        } else {
                            "试玩状态"
                        },
                    );
                    ui.horizontal_wrapped(|ui| {
                        let path = &self.slot;
                        if ui.button("快存 F6").clicked() || ctx.input(|i| i.key_pressed(Key::F6))
                        {
                            r.note = path
                                .clone()
                                .and_then(|p| {
                                    fs::create_dir_all(p.parent().unwrap())
                                        .map_err(|e| e.to_string())?;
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
                                    && (gear || v["kind"] == "item" && num(&v["heal"]) > 0)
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
            .show(ctx, |ui| self.canvas(ui));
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
                ui.add(Slider::new(&mut w, 3..=18).text("列数"));
                ui.add(Slider::new(&mut h, 3..=16).text("行数"));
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
        if !self.game && std::env::args().any(|x| x == "--smoke") {
            let pickup = std::env::args().any(|a| a == "--pickup");
            if !pickup {
                self.frames += 1
            }
            let delay = if pickup {
                [2.0, 0.53, 1.66, 1.03, 2.93, 1.20, 2.08][self.frames as usize]
            } else if self.frames < 100000 {
                2.5
            } else {
                3.25
            };
            let start = if pickup {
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
                        .join(if std::env::args().any(|a| a == "--smoke-quest") {
                            if self.frames < 100000 {
                                "Audit/QuestA.png"
                            } else {
                                "Audit/QuestB.png"
                            }
                        } else if self.tab == 4 {
                            "Audit/QuestPanel.png"
                        } else if pickup && std::env::args().any(|a| a == "--custom") {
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
                        } else if std::env::args().any(|a| a == "--layers") {
                            match (self.tv.active(), self.frames < 100000) {
                                (true, true) => "Audit/WallZoom.png",
                                (true, false) => "Audit/WallZoom2.png",
                                (false, true) => "Audit/WallOff.png",
                                (false, false) => "Audit/WallOn.png",
                            }
                        } else if self.tv.active() {
                            if std::env::args().any(|a| a == "--battle") {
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
                            if std::env::args().any(|x| x == "--markers") {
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
                            "Audit/GridMaker.png"
                        }),
                    &bytes,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                );
                if pickup {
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
                } else if (self.tv.active() || std::env::args().any(|a| a == "--layers"))
                    && self.frames < 100000
                {
                    if !self.tv.active() {
                        self.run.as_mut().unwrap().step(29, time, &self.lib);
                    }
                    self.frames = 100000;
                    self.tv.auto_pick = std::env::args().any(|a| a == "--battle");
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
