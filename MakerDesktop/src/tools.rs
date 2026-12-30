use super::*;
include!("quest_ui.rs");
fn edit(ui: &mut Ui, name: &str, v: &mut V) {
    let mut s = st(v).to_string();
    ui.horizontal(|ui| {
        if !name.is_empty() {
            ui.label(name);
        }
        if ui
            .add(TextEdit::singleline(&mut s).desired_width(f32::INFINITY))
            .changed()
        {
            *v = json!(s)
        }
    });
}
fn number(ui: &mut Ui, t: &str, v: &mut V, min: i64) {
    let mut n = num(v);
    ui.horizontal(|ui| {
        ui.label(t);
        if ui.add(DragValue::new(&mut n).range(min..=999999)).changed() {
            *v = json!(n)
        }
    });
}
fn pick(ui: &mut Ui, id: &str, v: &mut V, opts: &[(&str, &str)]) {
    let txt = opts
        .iter()
        .find(|a| a.0 == st(v))
        .map(|x| x.1)
        .unwrap_or("选择");
    ComboBox::from_id_salt(id)
        .width(88.)
        .selected_text(txt)
        .show_ui(ui, |ui| {
            for (k, t) in opts {
                if ui.selectable_label(v == *k, *t).clicked() {
                    *v = json!(k)
                }
            }
        });
}
fn conditions(ui: &mut Ui, name: &str, l: &mut V, db: &V, write: bool) {
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            ui.colored_label(DIM, name);
            if ui.small_button("＋ 添加").clicked() {
                list(l).push(json!({"key":"money","op":if write{"add"}else{"ge"},"n":1}))
            }
        });
        let mut keys = vec![
            ("money", "金币"),
            ("hp", "体力"),
            ("max", "体力上限"),
            ("energy", "能量"),
            ("maxEnergy", "能量上限"),
            ("attack", "攻击"),
            ("defense", "防御"),
            ("points", "属性点"),
            ("keys", "钥匙"),
            ("chips", "晶片"),
            ("stars", "金色圆章"),
            ("self", "本格开关"),
        ];
        if !write {
            keys.extend([
                ("friends", "好友数"),
                ("supporters", "出战人数"),
                ("level", "等级"),
                ("xp", "经验"),
                ("wins", "战斗胜利"),
                ("visits", "互动次数"),
                ("steps", "步数"),
            ]);
        }
        for a in arr(db) {
            if write && a["kind"] == "readonly" {
                continue;
            }
            keys.push((st(&a["id"]), st(&a["name"])))
        }
        let mut del = None;
        for (i, r) in list(l).iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let old = r["key"].clone();
                    pick(ui, "key", &mut r["key"], &keys);
                    let kind = if r["key"] == "self" {
                        "sw"
                    } else {
                        arr(db)
                            .iter()
                            .find(|v| v["id"] == r["key"])
                            .map(|v| st(&v["kind"]))
                            .unwrap_or("var")
                    };
                    if old != r["key"] {
                        r["op"] = json!(if write { "set" } else { "ge" });
                        r["n"] = json!(1);
                        r["source"] = json!("");
                        for field in ["factorKey", "factor", "divisor"] {
                            r[field] = V::Null;
                        }
                    }
                    let ops: &[(&str, &str)] = if write {
                        match kind {
                            "sw" => &[("set", "设为"), ("flip", "反转")],
                            "gear" => &[
                                ("set", "设为"),
                                ("obtain", "获得"),
                                ("wear", "穿戴"),
                                ("takeoff", "卸下"),
                            ],
                            _ => &[("add", "增加"), ("sub", "减少"), ("set", "设为")],
                        }
                    } else {
                        &[
                            ("ge", "≥"),
                            ("gt", ">"),
                            ("eq", "="),
                            ("ne", "≠"),
                            ("lt", "<"),
                            ("le", "≤"),
                        ]
                    };
                    pick(ui, "op", &mut r["op"], ops);
                    if !matches!(st(&r["op"]), "flip" | "obtain" | "wear" | "takeoff") {
                        let mut n = num(&r["n"]);
                        if ui
                            .add(DragValue::new(&mut n).range(-99999999..=99999999))
                            .changed()
                        {
                            r["n"] = json!(n)
                        }
                    }
                    if !write || matches!(st(&r["op"]), "set" | "add" | "sub") {
                        let mut sources = vec![("", "仅常数")];
                        sources.extend_from_slice(&keys);
                        if write && r["ceiling"].is_i64() {
                            ui.label("上限加成");
                            pick(ui, "ceilingBonusKey", &mut r["ceilingBonusKey"], &sources);
                        }
                        ui.label("+");
                        pick(ui, "source", &mut r["source"], &sources);
                        if !st(&r["source"]).is_empty() {
                            ui.label("倍率");
                            pick(ui, "factorKey", &mut r["factorKey"], &sources);
                            for (key, label, min) in [("factor", "×", -999999), ("divisor", "÷", 1)] {
                                if key == "factor" && !st(&r["factorKey"]).is_empty() { continue; }
                                ui.label(label);
                                let mut n = r[key].as_i64().unwrap_or(1);
                                if ui.add(DragValue::new(&mut n).range(min..=999999)).changed() {
                                    r[key] = json!(n);
                                }
                            }
                        }
                    }
                    if ui.small_button("移除").clicked() {
                        del = Some(i)
                    }
                });
            });
        }
        if let Some(i) = del {
            list(l).remove(i);
        }
    });
}
fn goto(ui: &mut Ui, t: &str, v: &mut V, names: &[(i64, String)]) {
    let cur = num(v);
    ui.horizontal(|ui| {
        ui.label(t);
        ComboBox::from_id_salt(t)
            .selected_text(
                names
                    .iter()
                    .find(|x| x.0 == cur)
                    .map(|x| x.1.as_str())
                    .unwrap_or("结束"),
            )
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur == 0, "结束互动").clicked() {
                    *v = json!(0)
                }
                for (id, name) in names {
                    if ui.selectable_label(cur == *id, name).clicked() {
                        *v = json!(id)
                    }
                }
            });
    });
}
impl Maker {
    pub fn backgrounds(&mut self, ui: &mut Ui) {
        if btn(ui, "导入背景图片", false) {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("图片", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                use base64::Engine;
                if let Ok(data) = fs::read(&path) {
                    if let Ok(fmt) = image::guess_format(&data) {
                        let i = arr(&self.d["images"]).len();
                        list(&mut self.d["images"]).push(json!(format!(
                            "data:{};base64,{}",
                            fmt.to_mime_type(),
                            base64::engine::general_purpose::STANDARD.encode(data)
                        )));
                        list(&mut self.d["imageRefs"]).resize(i, V::Null);
                        list(&mut self.d["imageRefs"])
                            .push(json!(path.file_name().unwrap().to_string_lossy()));
                        self.bg = format!("img{i}");
                    }
                }
            }
        }
        ui.checkbox(&mut self.span, "跨格显示整幅图");
        if btn(ui, "应用整张地图", false) {
            for c in list(layer_mut(&mut self.d, self.z)) {
                c["bg"] = json!(self.bg);
                c["span17"] = json!(self.span)
            }
        }
        if ui.selectable_label(self.bg.is_empty(), "橡皮擦").clicked() {
            self.bg.clear()
        }
        for (i, k) in arr(&self.d["imageRefs"]).iter().enumerate() {
            let key = format!("img{i}");
            if ui.selectable_label(self.bg == key, st(k)).clicked() {
                self.bg = key
            }
        }
        for a in arr(&self.lib["bg"]) {
            if ui
                .selectable_label(self.bg == st(&a[2]), st(&a[1]))
                .clicked()
            {
                self.bg = st(&a[2]).into()
            }
        }
    }
    pub fn unlink(&mut self) {
        let w = ix(&self.d["w"]);
        let old = layer(&self.d, self.z)[self.sel]["route17"].clone();
        if old.is_null() {
            return;
        }
        let z = ix(&old["z"]);
        let j = ix(&old["x"]) + ix(&old["y"]) * w;
        let rev = &layer(&self.d, z)[j]["route17"];
        if old["pair"] == true
            && rev.is_object()
            && ix(&rev["z"]) == self.z
            && ix(&rev["x"]) + w * ix(&rev["y"]) == self.sel
        {
            layer_mut(&mut self.d, z)[j]
                .as_object_mut()
                .unwrap()
                .remove("route17");
        }
        layer_mut(&mut self.d, self.z)[self.sel]
            .as_object_mut()
            .unwrap()
            .remove("route17");
    }
    fn route_ui(&mut self, ui: &mut Ui) {
        title(ui, "地图连接");
        let w = ix(&self.d["w"]);
        let c = &layer(&self.d, self.z)[self.sel];
        if c["t"] != "floor" {
            muted(ui, "先用通路画笔绘制出发格与落点。");
            return;
        }
        let a = &c["route17"];
        if a.is_object() {
            if a["mode"] == "fall" && !can_fall(&self.d, self.z, a) {
                ui.colored_label(GOLD, "请指定有效的下层落点");
            } else {
                ui.label(format!(
                    "{} → {}  ({}, {})",
                    match st(&a["mode"]) {
                        "walk" => "步行",
                        "fall" => "单向坠落",
                        _ => "传送",
                    },
                    map_name(&self.d, ix(&a["z"])),
                    ix(&a["x"]) + 1,
                    ix(&a["y"]) + 1
                ));
            }
            if ui.button("移除连接").clicked() {
                self.unlink();
                self.fall = false;
                return;
            }
        }
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.fall && !self.portal, "步行")
                .clicked()
            {
                self.fall = false;
                self.portal = false;
            }
            if ui
                .selectable_label(!self.fall && self.portal, "传送门")
                .clicked()
            {
                self.fall = false;
                self.portal = true;
            }
            if ui.selectable_label(self.fall, "坠落").clicked() {
                self.fall = true;
                self.portal = false;
            }
        });
        let targets: Vec<_> = (0..maps(&self.d))
            .filter(|&z| !self.fall || depth(&self.d, z) > depth(&self.d, self.z))
            .collect();
        if targets.is_empty() {
            muted(ui, "没有更深的地图。请新建地图或在左侧调整深度。");
            return;
        }
        if !targets.contains(&self.target) {
            self.target = targets[0];
        }
        let label = |z| format!("{} · 深度 {}", map_name(&self.d, z), depth(&self.d, z));
        ComboBox::from_label("目标地图")
            .selected_text(label(self.target))
            .show_ui(ui, |ui| {
                for z in targets {
                    ui.selectable_value(&mut self.target, z, label(z));
                }
            });
        if self.fall {
            muted(ui, "单向坠落。点击下层空闲通路设置落点。")
        } else {
            ui.checkbox(&mut self.pair, "双向连接");
            muted(ui, "点击目标地图的通路设置落点。")
        }
        let pair = !self.fall && self.pair;
        let tw = ((ui.available_width() - 3.) / w as f32).min(52.);
        let mut to = None;
        ui.spacing_mut().item_spacing = vec2(2., 2.);
        for (y, row) in arr(layer(&self.d, self.target)).chunks(w).enumerate() {
            ui.horizontal(|ui| {
                for (x, v) in row.iter().enumerate() {
                    let j = y * w + x;
                    let ok = v["t"] == "floor"
                        && v["box"] != true
                        && (!self.fall || !v["route17"].is_object())
                        && !(j == self.sel && self.z == self.target);
                    let b = Button::new(if v["route17"].is_object() {
                        "↔"
                    } else if ok {
                        "·"
                    } else {
                        ""
                    })
                    .min_size(vec2(tw - 2., tw * 0.88))
                    .fill(if ok {
                        Color32::from_rgb(45, 93, 88)
                    } else {
                        BG
                    });
                    if ui
                        .add_enabled(ok, b)
                        .on_hover_text(format!("{} , {}", x + 1, y + 1))
                        .clicked()
                    {
                        to = Some(j)
                    }
                }
            });
        }
        if let Some(j) = to {
            let z = self.target;
            let prev = &layer(&self.d, z)[j]["route17"];
            if pair
                && prev.is_object()
                && !(ix(&prev["z"]) == self.z && ix(&prev["y"]) * w + ix(&prev["x"]) == self.sel)
            {
                self.note = "目标已有其他连接".into();
                return;
            }
            self.unlink();
            let mut r = json!({"mode":if self.fall{"fall"}else if self.portal{"portal"}else{"walk"},"pair":pair,"z":z,"x":j%w,"y":j/w,"dir":0});
            layer_mut(&mut self.d, self.z)[self.sel]["route17"] = r.clone();
            if pair {
                r["dir"] = json!(2);
                r["z"] = json!(self.z);
                r["x"] = json!(self.sel % w);
                r["y"] = json!(self.sel / w);
                layer_mut(&mut self.d, z)[j]["route17"] = r
            }
            self.note = "连接已设置".into();
            self.tab = 0
        }
    }
    fn db_ui(&mut self, ui: &mut Ui) {
        title(ui, "数据库   /   全图共享");
        muted(
            ui,
            "装备状态  0 未获得 · 1 背包 · 2 穿戴。开关按频道关联闸板，0 为独立。",
        );
        let kinds = [
            ("var", "变量"),
            ("sw", "开关"),
            ("item", "道具"),
            ("gear", "装备"),
        ];
        ui.horizontal_wrapped(|ui|{for (k,n)in kinds{if btn(ui,&format!("＋{n}"),false){
 let m=&mut self.d["mk17"];if m.is_null(){*m=json!({"names":[],"db":[],"seq":0})}
 let mut seq=ix(&m["seq"])+1;while arr(&m["db"]).iter().any(|v|v["id"]==format!("d{seq}")){seq+=1}
 m["seq"]=json!(seq);list(&mut m["db"]).push(json!({"kind":k,"id":format!("d{seq}"),"name":format!("{n}{seq}"),"init":0,"slot":"手部","heal":0,"channel":0}))
 }}});
        if !self.d["mk17"]["db"].is_array() {
            return;
        }
        let mut remove = None;
        for (i, v) in list(&mut self.d["mk17"]["db"]).iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.group(|ui| {
                    let kind = st(&v["kind"]).to_owned();
                    let label = kinds
                        .iter()
                        .find(|x| x.0 == kind)
                        .map(|x| x.1)
                        .unwrap_or("");
                    edit(ui, label, &mut v["name"]);
                    if matches!(kind.as_str(), "item" | "gear") {
                        hud::icon_editor(ui, &mut self.art, v);
                    }
                    ui.horizontal_wrapped(|ui| {
                        number(
                            ui,
                            "初始",
                            &mut v["init"],
                            if kind == "var" { -999999 } else { 0 },
                        );
                        if kind == "sw" {
                            number(ui, "频道", &mut v["channel"], 0);
                            v["init"] = json!(num(&v["init"]).min(1))
                        }
                        if kind == "item" && !play::timed(v) {
                            number(ui, "回复体力", &mut v["heal"], 0);
                            number(ui, "回复能量", &mut v["energy"], 0)
                        }
                        if kind == "gear" {
                            v["init"] = json!(num(&v["init"]).min(2))
                        }
                        if ui.small_button("删除").clicked() {
                            remove = Some(i)
                        }
                    });
                    if kind == "item" {
                        let mut bomb = play::timed(v);
                        if ui.checkbox(&mut bomb, "放置式炸弹").changed() {
                            v["bomb"] = if bomb {
                                json!({"steps":3,"radius":1})
                            } else {
                                json!(false)
                            }
                        }
                        if bomb {
                            let mut steps = play::fuse(v);
                            let mut radius = play::radius(v);
                            ui.horizontal_wrapped(|ui| {
                                ui.label("倒计步数");
                                let a = ui.add(DragValue::new(&mut steps).range(1..=99)).changed();
                                ui.label("十字半径");
                                let b = ui.add(DragValue::new(&mut radius).range(1..=12)).changed();
                                if a || b {
                                    v["bomb"] = json!({"steps":steps,"radius":radius})
                                }
                            });
                            muted(
                                ui,
                                "当前位置放置，移动一步减一。遇墙停止，普通战斗格可被击败。",
                            );
                        }
                    }
                    if kind == "gear" {
                        edit(ui, "部位", &mut v["slot"])
                    }
                });
            });
        }
        if let Some(i) = remove {
            let id = &self.d["mk17"]["db"][i]["id"];
            if (0..maps(&self.d)).any(|z| {
                layer(&self.d, z)
                    .to_string()
                    .contains(&format!("\"key\":{id}"))
                    || arr(layer(&self.d, z))
                        .iter()
                        .any(|c| c["itemId"] == *id || c["breakable"]["item"] == *id)
            }) {
                self.note = "该数据项仍在使用".into()
            } else {
                list(&mut self.d["mk17"]["db"]).remove(i);
            }
        }
    }
    fn event_ui(&mut self, ui: &mut Ui) {
        let db = play::fields(&self.d);
        let mut q = self.d["quest"].clone();
        if !q["actors"].is_array() {
            q["actors"] = json!(play::roster(&self.d))
        }
        let z = self.z;
        let i = self.sel;
        let c = &layer(&self.d, z)[i];
        if let Some(k) = c["atlas"]["event"].as_u64() {
            ui.collapsing(format!("原表事件 {k}"), |ui| {
                for field in ["icon", "source", "params"] {
                    if !st(&c["atlas"][field]).is_empty() {
                        ui.label(st(&c["atlas"][field]));
                    }
                }
                muted(ui, "图标和参数取自本地表。位置与选项按本示例设计。");
            });
        }
        if !c["pages17"].is_array() {
            title(ui, "格子事件");
            muted(
                ui,
                "创建多页事件会替换本格原有事件。高序号且条件全部满足的页面优先。",
            );
            if matches!(st(&c["t"]), "start" | "exit") || c["route17"].is_object() {
                muted(ui, "请先选择其他格子。");
                return;
            }
            if btn(ui, "＋ 创建格子事件", true) {
                let mut v = tile(&self.lib, "normal")["cell"].clone();
                v["pages17"] = json!([self.lib["page"]]);
                if c["boardId"].is_string() {
                    v["boardId"] = c["boardId"].clone();
                    for key in ["name", "ref", "text"] {
                        if !st(&c[key]).is_empty() {
                            v[key] = c[key].clone();
                            v["pages17"][0][key] = c[key].clone();
                        }
                    }
                }
                v["bg"] = c["bg"].clone();
                v["span17"] = c["span17"].clone();
                for k in ["heightMode", "liftChannel"] {
                    if !c[k].is_null() {
                        v[k] = c[k].clone()
                    }
                }
                layer_mut(&mut self.d, z)[i] = v;
                self.page = 0;
                return;
            }
            if c["event16"].is_object() {
                let v = &mut layer_mut(&mut self.d, z)[i];
                let id = st(&v["event16"]["id"]).to_owned();
                let info = scenes::entry(&id);
                ui.colored_label(
                    GOLD,
                    format!("{} · {}", st(&info["group"]), st(&info["source"])),
                );
                if ui.link("查看模板原始说明和动画").clicked() {
                    self.guide.show_id(&id)
                }
                let src = &info["sourceData"];
                if src["useIdle"] == true
                    && v["ref"] != src["idle"]["id"]
                    && ui.small_button("应用状态机默认待机与对话").clicked()
                {
                    let clip = src["idle"]["id"].clone();
                    v["ref"] = clip.clone();
                    v["event16"]["ref"] = clip.clone();
                    v["event16"]["speak"] = clip.clone();
                    for o in list(&mut v["event16"]["options"]) {
                        if o["clip"] == "EventIcon_NPC_Unknown_Idle_Speak" {
                            o["clip"] = clip.clone()
                        }
                    }
                }
                if let Some(skins) = src["skins"].as_object() {
                    let mut chosen = None;
                    ui.collapsing(
                        format!(
                            "状态机 {} · {} 套皮肤",
                            src["entity"]["StateMachine"],
                            skins.len()
                        ),
                        |ui| {
                            muted(
                                ui,
                                "来源为 NPC 状态配置。可单独指定地图待机、对话和选项演出。",
                            );
                            for (name, clips) in skins {
                                ui.push_id(name, |ui| {
                                    ui.collapsing(name, |ui| {
                                        if let Some(animations) = clips.as_object() {
                                            for (action, clip) in animations {
                                                ui.push_id(action, |ui| {
                                                    ui.label(format!("{action} · {}", st(clip)));
                                                    ui.horizontal_wrapped(|ui| {
                                                        for (field, t) in [
                                                            ("ref", "地图"),
                                                            ("speak", "对话"),
                                                            ("enter", "入场"),
                                                        ] {
                                                            if ui.small_button(t).clicked() {
                                                                chosen = Some((field, clip.clone()))
                                                            }
                                                        }
                                                    });
                                                });
                                            }
                                        }
                                    });
                                });
                            }
                        },
                    );
                    if let Some((field, clip)) = chosen {
                        if field == "ref" {
                            v["ref"] = clip.clone()
                        }
                        v["event16"][field] = clip;
                    }
                }
                if !arr(&src["keys"]).is_empty() {
                    ComboBox::from_id_salt("line-key")
                        .selected_text(st(&v["event16"]["key"]))
                        .show_ui(ui, |ui| {
                            for k in arr(&src["keys"]) {
                                ui.selectable_value(&mut v["event16"]["key"], k.clone(), st(k));
                            }
                        });
                    muted(ui, "正文留空时从工程对白表读取所选键。");
                }
                edit(ui, "对白", &mut v["text"]);
                let text = v["text"].clone();
                let name = v["name"].clone();
                let channel = v["channel"].clone();
                let ev = &mut v["event16"];
                ev["text"] = text;
                ev["name"] = name;
                ev["channel"] = channel;
                let mut repeat = ev["repeat"] == true;
                if ui.checkbox(&mut repeat, "完成后保留事件").changed() {
                    ev["repeat"] = json!(repeat)
                }
                if ui.small_button("＋ 新选项").clicked() {
                    list(&mut ev["options"]).push(json!({"type":"","label":"新选项"}))
                }
                let mut remove = None;
                let many = arr(&ev["options"]).len() > 1;
                for (j, o) in list(&mut ev["options"]).iter_mut().enumerate() {
                    ui.push_id(j, |ui| {
                        ui.collapsing(
                            format!("{} · {}   {}", j + 1, st(&o["type"]), st(&o["label"])),
                            |ui| {
                                edit(ui, "选项", &mut o["label"]);
                                edit(ui, "结果", &mut o["result"]);
                                if !arr(&src["keys"]).is_empty() {
                                    ComboBox::from_id_salt("result-key")
                                        .selected_text(if st(&o["key"]).is_empty() {
                                            "选择结果文本键"
                                        } else {
                                            st(&o["key"])
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut o["key"], json!(""), "不关联");
                                            for k in arr(&src["keys"]) {
                                                ui.selectable_value(
                                                    &mut o["key"],
                                                    k.clone(),
                                                    st(k),
                                                );
                                            }
                                        });
                                }
                                option_rules(ui, o, &db, &q, true);
                                if many && ui.small_button("删除选项").clicked() {
                                    remove = Some(j)
                                }
                                edit(ui, "动画", &mut o["clip"]);
                                if let Some(skins) = src["skins"].as_object() {
                                    ComboBox::from_id_salt("option-skin")
                                        .selected_text("从角色动作选择")
                                        .show_ui(ui, |ui| {
                                            for (skin, clips) in skins {
                                                if let Some(clips) = clips.as_object() {
                                                    for (action, clip) in clips {
                                                        ui.selectable_value(
                                                            &mut o["clip"],
                                                            clip.clone(),
                                                            format!(
                                                                "{skin} · {action} · {}",
                                                                st(clip)
                                                            ),
                                                        );
                                                    }
                                                }
                                            }
                                        });
                                }
                                ComboBox::from_id_salt("option-sound")
                                    .selected_text(if st(&o["sound"]).is_empty() {
                                        "音效 · 跟随全局"
                                    } else {
                                        st(&o["sound"])
                                    })
                                    .show_ui(ui, |ui| {
                                        for (k, label) in [("", "跟随全局"), ("none", "静音")]
                                        {
                                            if ui
                                                .selectable_label(st(&o["sound"]) == k, label)
                                                .clicked()
                                            {
                                                o["sound"] = json!(k)
                                            }
                                        }
                                        for f in &self.audio.files {
                                            if ui
                                                .selectable_label(st(&o["sound"]) == f, f)
                                                .clicked()
                                            {
                                                o["sound"] = json!(f)
                                            }
                                        }
                                    });
                                ui.horizontal_wrapped(|ui| {
                                    number(ui, "体力", &mut o["hp"], -999);
                                    number(ui, "金币", &mut o["coins"], -999);
                                });
                            },
                        );
                    });
                }
                if let Some(j) = remove {
                    list(&mut ev["options"]).remove(j);
                }
                ui.separator();
            }
            let c = &layer(&self.d, z)[i];
            title(
                ui,
                &format!("任务事件库   /   {}", arr(&self.lib["events"]).len()),
            );
            muted(
                ui,
                "点击下方模板将替换当前格。推定和占位规则可在放置后编辑。",
            );
            ui.add(TextEdit::singleline(&mut self.query).hint_text("任务名、人物、事件编号"));
            if c["event16"].is_object() {
                ui.label(format!("已绑定 {}", st(&c["event16"]["id"])));
            }
            let query = self.query.to_lowercase();
            for (e, info) in arr(&self.lib["events"])
                .iter()
                .zip(arr(&scenes::catalog()["events"]))
                .filter(|(e, info)| {
                    query.is_empty()
                        || st(&info["group"]).contains(&query)
                        || st(&info["source"]).contains(&query)
                        || st(&e[0]).to_lowercase().contains(&query)
                        || st(&e[1]["id"]).to_lowercase().contains(&query)
                })
            {
                let q = &e[1];
                if ui
                    .button(format!(
                        "{}   ·   {}   {}\n{}",
                        st(&info["group"]),
                        st(&q["name"]),
                        st(&info["source"]),
                        st(&q["id"])
                    ))
                    .clicked()
                {
                    let mut v = tile(&self.lib, "normal")["cell"].clone();
                    for k in ["name", "text", "ref", "channel"] {
                        v[k] = q[k].clone()
                    }
                    v["event16"] = q.clone();
                    v["bg"] = c["bg"].clone();
                    v["span17"] = c["span17"].clone();
                    for k in ["heightMode", "liftChannel"] {
                        if !c[k].is_null() {
                            v[k] = c[k].clone()
                        }
                    }
                    layer_mut(&mut self.d, z)[i] = v;
                    return;
                }
            }
            return;
        }

        let c = &mut layer_mut(&mut self.d, z)[i];
        let pages = list(&mut c["pages17"]);
        let names: Vec<_> = pages
            .iter()
            .map(|p| (num(&p["id"]), st(&p["name"]).to_string()))
            .collect();
        ui.horizontal_wrapped(|ui| {
            for (j, (_, name)) in names.iter().enumerate() {
                ui.selectable_value(&mut self.page, j, name);
            }
            if ui.button("＋ 新页").clicked() {
                let mut p = self.lib["page"].clone();
                let id = names.iter().map(|x| x.0).max().unwrap_or(0) + 1;
                p["id"] = json!(id);
                p["name"] = json!(format!("事件页 {id}"));
                self.page = pages.len();
                pages.push(p)
            }
        });
        if pages.is_empty() {
            return;
        }
        self.page = self.page.min(pages.len() - 1);
        if pages.len() > 1 && ui.small_button("删除当前页").clicked() {
            let id = pages[self.page]["id"].clone();
            if pages.iter().any(|p| {
                arr(&p["options"])
                    .iter()
                    .any(|a| a["yes"] == id || a["no"] == id)
            }) {
                self.note = "有分支指向该页，请先解除跳转".into()
            } else {
                pages.remove(self.page);
                self.page = 0
            }
            return;
        }
        let p = &mut pages[self.page];
        edit(ui, "页名", &mut p["name"]);
        pick(
            ui,
            "trigger",
            &mut p["trigger"],
            &[
                ("touch", "踏入格子"),
                ("action", "主动互动"),
                ("jump", "仅跳转"),
            ],
        );
        edit(ui, "画面", &mut p["ref"]);
        if p["trigger"] != "jump" {
            conditions(ui, "生效条件", &mut p["when"], &db, false)
        }
        if let Some(t) = p["sourceTime"].as_f64() {
            muted(
                ui,
                &format!("录像位置  {:02}:{:04.1}", t as usize / 60, t % 60.),
            );
        }
        ui.label("对话");
        let mut body = st(&p["text"]).to_owned();
        if ui
            .add(
                TextEdit::multiline(&mut body)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            p["text"] = json!(body);
        }
        ui.collapsing("文字强调", |ui| {
            let mut remove = None;
            if let Some(map) = p["textColors"].as_object_mut() {
                for (word, tone) in map.iter_mut() {
                    ui.push_id(word, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(word);
                            pick(
                                ui,
                                "tone",
                                tone,
                                &[("gold", "金色"), ("red", "红色"), ("green", "绿色")],
                            );
                            if ui.small_button("移除").clicked() {
                                remove = Some(word.clone());
                            }
                        })
                    });
                }
                if let Some(key) = remove {
                    map.remove(&key);
                }
            }
            let temp = ui.id().with(("highlight", self.page, self.sel, self.z));
            let mut term = ui.data_mut(|d| d.get_temp::<String>(temp).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut term)
                        .hint_text("输入需要强调的原文")
                        .desired_width(150.),
                );
                if ui
                    .add_enabled(
                        !term.trim().is_empty() && body.contains(term.trim()),
                        Button::new("添加"),
                    )
                    .clicked()
                {
                    if !p["textColors"].is_object() {
                        p["textColors"] = json!({});
                    }
                    p["textColors"][term.trim()] = json!("gold");
                    term.clear();
                }
            });
            ui.data_mut(|d| d.insert_temp(temp, term));
        });
        edit(ui, "底部提示", &mut p["footer"]);
        muted(
            ui,
            "可用 {hp}、{points} 或 {d1} 显示数值。结果文字可用 {before.hp} 显示变化前的值。",
        );
        if btn(ui, "＋ 新选项", false) {
            list(&mut p["options"]).push(self.lib["choice"].clone())
        }
        let len = arr(&p["options"]).len();
        let mut del = None;
        for (j, o) in list(&mut p["options"]).iter_mut().enumerate() {
            ui.push_id(j, |ui| {
                cast::card().show(ui, |ui| {
                    edit(ui, &format!("选项 {}", j + 1), &mut o["label"]);
                    edit(ui, "说明", &mut o["hint"]);
                    edit(ui, "结果标题", &mut o["resultTitle"]);
                    edit(ui, "动画", &mut o["clip"]);
                    ComboBox::from_id_salt("option-sound")
                        .selected_text(if st(&o["sound"]).is_empty() {
                            "音效 · 跟随全局"
                        } else {
                            st(&o["sound"])
                        })
                        .show_ui(ui, |ui| {
                            for (k, label) in [("", "跟随全局"), ("none", "静音")] {
                                if ui.selectable_label(st(&o["sound"]) == k, label).clicked() {
                                    o["sound"] = json!(k)
                                }
                            }
                            for f in &self.audio.files {
                                if ui.selectable_label(st(&o["sound"]) == f, f).clicked() {
                                    o["sound"] = json!(f)
                                }
                            }
                        });
                    option_rules(ui, o, &db, &q, false);
                    conditions(ui, "可选条件", &mut o["when"], &db, false);
                    conditions(ui, "依次执行", &mut o["do"], &db, true);
                    conditions(ui, "执行后判断", &mut o["branch"], &db, false);
                    let mut chance = o["chancePercent"].is_i64();
                    if ui.checkbox(&mut chance, "条件成立后按概率分支").changed() {
                        o["chancePercent"] = if chance { json!(50) } else { V::Null };
                    }
                    if chance {
                        let mut percent = num(&o["chancePercent"]);
                        if ui.add(Slider::new(&mut percent, 0..=100).text("成功率 %")).changed() {
                            o["chancePercent"] = json!(percent);
                        }
                        muted(ui, "两条分支都会执行上方操作。专属奖励请放在成功页。");
                    }
                    edit(ui, "结果", &mut o["result"]);
                    goto(ui, "成立", &mut o["yes"], &names);
                    if chance || !arr(&o["branch"]).is_empty() {
                        edit(ui, "否则", &mut o["otherwise"]);
                        goto(ui, "不成立", &mut o["no"], &names)
                    }
                    if len > 1 && ui.small_button("删除选项").clicked() {
                        del = Some(j)
                    }
                });
            });
        }
        if let Some(j) = del {
            list(&mut p["options"]).remove(j);
        }
        c["ref"] = c["pages17"][0]["ref"].clone();
        c["name"] = c["pages17"][0]["name"].clone();
    }
    pub fn inspector(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(7., 9.);
        ui.spacing_mut().interact_size.y = 29.;
        ui.visuals_mut().extreme_bg_color = Color32::from_rgb(13, 21, 31);
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(41, 56, 72);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_rgb(41, 56, 72);
        ui.visuals_mut().widgets.inactive.bg_stroke =
            Stroke::new(1_f32, Color32::from_rgb(58, 77, 95));
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(28, 94, 91);

        let tab_width = ((ui.available_width() - 30.) / 5.).floor();
        ui.horizontal(|ui| {
            for (i, t) in ["属性", "事件", "数据", "连接", "任务"].iter().enumerate() {
                if ui
                    .add_sized([tab_width, 32.], Button::new(*t).selected(i == self.tab))
                    .clicked()
                {
                    self.tab = i
                }
            }
        });
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("inspector", self.tab, self.sel, self.z))
            .show(ui, |ui| match self.tab {
                1 => self.event_ui(ui),
                2 => self.db_ui(ui),
                3 => self.route_ui(ui),
                4 => self.quest_ui(ui),
                _ => {
                    self.event_details(ui);
                    self.obstacle_editor(ui);
                    ui.collapsing("关卡与地图属性", |ui| {
                        edit(ui, "名称", &mut self.d["title"]);
                        let mut radius = self.d["radius"].clone();
                        number(ui, "视野半径（0 全图）", &mut radius, 0);
                        if radius != self.d["radius"] {
                            self.d["radius"] = radius
                        }
                        let mut own = self.d["mapRadii"][self.z].is_u64();
                        if ui.checkbox(&mut own, "单独设置当前地图视野").changed() {
                            let mut radii = arr(&self.d["mapRadii"]).to_vec();
                            radii.resize(maps(&self.d), V::Null);
                            radii[self.z] = if own { json!(ix(&self.d["radius"]).min(30)) } else { V::Null };
                            self.d["mapRadii"] = V::Array(radii);
                        }
                        if own {
                            let mut radius = ix(&self.d["mapRadii"][self.z]).min(30);
                            if ui.add(eframe::egui::Slider::new(&mut radius, 0..=30).text("当前地图半径")).changed() {
                                self.d["mapRadii"][self.z] = json!(radius);
                            }
                        }
                        if ui.small_button("重命名地图").clicked() {
                            let n = maps(&self.d);
                            let names: Vec<_> =
                                (0..n).map(|i| json!(map_name(&self.d, i))).collect();
                            if self.d["mk17"].is_null() {
                                self.d["mk17"] = json!({"seq":0,"db":[]})
                            }
                            self.d["mk17"]["names"] = V::Array(names)
                        }
                        if self.d["mk17"]["names"][self.z].is_string() {
                            edit(ui, "地图", &mut self.d["mk17"]["names"][self.z]);
                        }
                    });
                    if let Some(id) = layer(&self.d, self.z)[self.sel]["boardId"].as_str() {
                        let entry = scenes::entry(&format!("board{id}"));
                        title(ui, &format!("{} · {}", st(&entry["label"]), id));
                        muted(ui, st(&entry["hint"]));
                        ui.label(st(&entry["original"]))
                            .on_hover_text(st(&entry["path"]));
                    }
                    if layer(&self.d, self.z)[self.sel]["t"] == "customPickup" {
                        let current = &layer(&self.d, self.z)[self.sel];
                        let mut id = current["itemId"].clone();
                        let db = arr(&self.d["mk17"]["db"]);
                        let name = db
                            .iter()
                            .find(|row| row["id"] == id)
                            .map(|row| st(&row["name"]))
                            .unwrap_or("选择道具");
                        title(ui, "拾取道具");
                        ComboBox::from_id_salt("pickup-item")
                            .selected_text(name)
                            .show_ui(ui, |ui| {
                                for row in db.iter().filter(|row| row["kind"] == "item") {
                                    ui.selectable_value(
                                        &mut id,
                                        row["id"].clone(),
                                        st(&row["name"]),
                                    );
                                }
                            });
                        if st(&id).is_empty() {
                            muted(ui, "先在数据页新增道具，再在此绑定。")
                        }
                        layer_mut(&mut self.d, self.z)[self.sel]["itemId"] = id;
                        let cell = &mut layer_mut(&mut self.d, self.z)[self.sel];
                        ui.horizontal(|ui| {
                            let mut amount = num(&cell["amount"]).clamp(1, 999);
                            ui.label("拾取数量");
                            if ui.add(DragValue::new(&mut amount).range(1..=999)).changed() {
                                cell["amount"] = json!(amount)
                            }
                        });
                        if !matches!(st(&cell["ref"]), "" | "EventIconQuestion")
                            && ui.button("恢复使用道具图标").clicked()
                        {
                            cell["ref"] = json!("EventIconQuestion");
                        }
                        if ui.button("导入举物图片").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("图片", &["png", "webp", "jpg", "jpeg"])
                                .pick_file()
                            {
                                match fs::read(&path)
                                    .map_err(|e| e.to_string())
                                    .and_then(|bytes| {
                                        avatar::embed(
                                            &mut self.d,
                                            &bytes,
                                            &path.file_name().unwrap().to_string_lossy(),
                                        )
                                    }) {
                                    Ok(k) => {
                                        layer_mut(&mut self.d, self.z)[self.sel]["ref"] = json!(k)
                                    }
                                    Err(e) => self.note = e,
                                }
                            }
                        }
                        muted(
                            ui,
                            "默认跟随数据页道具图标。导入图片或指定图集可覆盖本格外观。",
                        );
                        let t = ui.input(|i| i.time) % 2.1;
                        let (rect, _) = ui.allocate_exact_size(vec2(168., 124.), Sense::hover());
                        let cell = &layer(&self.d, self.z)[self.sel];
                        let k = pickup_row(&self.d, st(&cell["itemId"]))
                            .map(|row| pickup_key(cell, row))
                            .unwrap_or_default();
                        self.art.show(
                            ui.painter(),
                            &self.d,
                            "EventStateGetItem",
                            rect,
                            (t * 0.5).min(0.98),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        );
                        self.art.held(ui.painter(), &self.d, &k, rect, t * 0.5);
                    }
                    let c = &mut layer_mut(&mut self.d, self.z)[self.sel];
                    let a = tile(&self.lib, st(&c["t"]));
                    let talk =
                        c["t"] == "talk" && !c["pages17"].is_array() && !c["event16"].is_object();
                    if talk {
                        self.browser.actor(ui, &self.lib, c)
                    }
                    if !c["route17"].is_object() && !c["pages17"].is_array() {
                        cast::variants(ui, &self.lib, &mut self.art, c, talk, &mut self.preview);
                    }
                    if !talk {
                        muted(ui, st(&a["hint"]));
                    }
                    let id = c["event16"]["id"].as_str().unwrap_or(st(&c["t"]));
                    if ui.link(format!("{}  /  查看复用说明", id)).clicked() {
                        self.guide.show_id(id)
                    }
                    if !talk {
                        {
                            let mut value = c["name"].clone();
                            edit(ui, "名称", &mut value);
                            if value != c["name"] {
                                c["name"] = value
                            }
                        }
                        {
                            let mut value = c["text"].clone();
                            edit(ui, "文字", &mut value);
                            if value != c["text"] {
                                c["text"] = value
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label("电视高度");
                        let mut mode = json!(c["heightMode"].as_str().unwrap_or("auto"));
                        pick(
                            ui,
                            "lift-mode",
                            &mut mode,
                            &[
                                ("auto", "自动"),
                                ("low", "下沉"),
                                ("high", "升起"),
                                ("signal", "通电升起"),
                                ("inverse", "通电下沉"),
                            ],
                        );
                        if mode.as_str().unwrap() != c["heightMode"].as_str().unwrap_or("auto") {
                            c["heightMode"] = mode
                        }
                    });
                    if matches!(st(&c["heightMode"]), "signal" | "inverse") {
                        let mut ch = json!(num(&c["liftChannel"]).max(1));
                        number(ui, "升降频道", &mut ch, 1);
                        if num(&ch) != num(&c["liftChannel"]).max(1) {
                            c["liftChannel"] = ch
                        }
                    }
                    muted(ui, "迷雾优先下沉，玩家所在格升起。高度不影响通行。");
                    ui.horizontal_wrapped(|ui| {
                        if matches!(
                            st(&c["t"]),
                            "portal"
                                | "lift"
                                | "lever"
                                | "plate"
                                | "gate"
                                | "resetSwitch"
                                | "beacon"
                                | "box"
                        ) || c["event16"].is_object()
                        {
                            let mut value = c["channel"].clone();
                            number(ui, "频道", &mut value, 1);
                            if value != c["channel"] {
                                c["channel"] = value
                            }
                        }
                        if !matches!(
                            st(&c["t"]),
                            "talk"
                                | "floor"
                                | "wall"
                                | "blank"
                                | "start"
                                | "exit"
                                | "lever"
                                | "plate"
                                | "gate"
                                | "portal"
                                | "lift"
                                | "arrow"
                                | "customPickup"
                        ) {
                            let mut value = c["amount"].clone();
                            number(ui, "数量", &mut value, 0);
                            if value != c["amount"] {
                                c["amount"] = value
                            }
                        }
                    });
                    if c["t"] == "battle" {
                        let mut hit = c["bombable"] != false;
                        if ui.checkbox(&mut hit, "允许炸弹击败普通敌人").changed() {
                            c["bombable"] = json!(hit)
                        }
                    }
                    if c["t"] == "exit" {
                        number(ui, "所需晶片", &mut c["need"], 0)
                    }
                    if matches!(st(&c["t"]), "arrow" | "catapult" | "cannon") {
                        number(ui, "方向 右下左上 0–3", &mut c["dir"], 0);
                        c["dir"] = json!(ix(&c["dir"]).min(3))
                    }
                    {
                        let mut value = c["ref"].clone();
                        edit(ui, "图集", &mut value);
                        if value != c["ref"] {
                            if talk {
                                c["talkArt"] = V::Null;
                            }
                            c["ref"] = value
                        }
                    }
                    if matches!(
                        st(&c["t"]),
                        "coin"
                            | "key"
                            | "chip"
                            | "hollowStar"
                            | "heal"
                            | "trap"
                            | "lever"
                            | "door"
                            | "vault"
                            | "beacon"
                            | "plate"
                    ) {
                        ui.group(|ui| {
                            ui.colored_label(MINT, "踩入演出 · 播放一次后恢复主角");
                            let mut clip = json!(st(&c["arrivalClip"]));
                            let t = st(&c["t"]);
                            let mut opts = vec![("", "默认")];
                            if t == "coin" {
                                opts.extend([
                                    ("EventStateGetCoin", "金币雨"),
                                    ("EventEStateGetCoin", "金币特写"),
                                    ("EventIconGetCoin", "金币堆"),
                                ])
                            }
                            if t == "plate" {
                                opts.push(("EventStateSwitchTrigger_Press", "压板按压"))
                            }
                            opts.push(("none", "不播放"));
                            if !arrival_allowed(&self.lib, t, st(&clip)) {
                                ui.colored_label(GOLD, "旧版动画与格子不匹配，已回退到默认");
                                clip = json!("");
                            }
                            pick(ui, "arrivalClip", &mut clip, &opts);
                            if st(&clip) != st(&c["arrivalClip"])
                                && (!st(&clip).is_empty()
                                    || arrival_allowed(&self.lib, t, st(&c["arrivalClip"])))
                            {
                                c["arrivalClip"] = clip
                            }
                            let id = if st(&c["arrivalClip"]).is_empty()
                                || !arrival_allowed(&self.lib, st(&c["t"]), st(&c["arrivalClip"]))
                            {
                                st(&a["clip"])
                            } else {
                                st(&c["arrivalClip"])
                            };
                            if !id.is_empty() && id != "none" {
                                muted(ui, id);
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(136., 100.), Sense::hover());
                                let time = ui.input(|i| i.time);
                                self.art.show(
                                    ui.painter(),
                                    &V::Null,
                                    id,
                                    r,
                                    time,
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                );
                            }
                        });
                    }
                    if !arr(&c["pages17"]).is_empty() {
                        if btn(ui, "编辑事件页", true) {
                            self.tab = 1
                        }
                    }
                    let smoke = launch_args().any(|a| a == "--smoke-preview");
                    if smoke {
                        ui.scroll_to_cursor(Some(Align::TOP));
                    }
                    CollapsingHeader::new("全部图集 · 手动替换地图形象")
                        .id_salt(("art-library", self.z, self.sel))
                        .default_open(smoke)
                        .show(ui, |ui| {
                            self.preview
                                .show(ui, &self.lib, &mut self.art, c, self.z, self.sel);
                        });
                }
            });
    }
}
