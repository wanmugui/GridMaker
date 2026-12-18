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
                            .add(DragValue::new(&mut n).range(-999999..=999999))
                            .changed()
                        {
                            r["n"] = json!(n)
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
        title(ui, "通路与传送门");
        let w = ix(&self.d["w"]);
        let c = &layer(&self.d, self.z)[self.sel];
        if c["t"] != "floor" {
            muted(ui, "先用通路画笔绘制出发格与落点。");
            return;
        }
        let a = &c["route17"];
        if a.is_object() {
            ui.label(format!(
                "{} → {}  ({}, {})",
                if a["mode"] == "walk" {
                    "步行"
                } else {
                    "传送"
                },
                map_name(&self.d, ix(&a["z"])),
                ix(&a["x"]) + 1,
                ix(&a["y"]) + 1
            ));
            if ui.button("移除连接").clicked() {
                self.unlink()
            }
        }
        self.target = self.target.min(maps(&self.d) - 1);
        ComboBox::from_label("目标地图")
            .selected_text(map_name(&self.d, self.target))
            .show_ui(ui, |ui| {
                for z in 0..maps(&self.d) {
                    ui.selectable_value(&mut self.target, z, map_name(&self.d, z));
                }
            });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.pair, "双向");
            ui.checkbox(&mut self.portal, "传送门动画")
        });
        muted(ui, "点击下面的通路设置落点。双向会同步创建返程。");
        let tw = ((ui.available_width() - 3.) / w as f32).min(52.);
        let mut to = None;
        ui.spacing_mut().item_spacing = vec2(2., 2.);
        for (y, row) in arr(layer(&self.d, self.target)).chunks(w).enumerate() {
            ui.horizontal(|ui| {
                for (x, v) in row.iter().enumerate() {
                    let j = y * w + x;
                    let ok = v["t"] == "floor" && !(j == self.sel && self.z == self.target);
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
            if self.pair
                && prev.is_object()
                && !(ix(&prev["z"]) == self.z && ix(&prev["y"]) * w + ix(&prev["x"]) == self.sel)
            {
                self.note = "目标已有其他连接".into();
                return;
            }
            self.unlink();
            let mut r = json!({"mode":if self.portal{"portal"}else{"walk"},"pair":self.pair,"z":z,"x":j%w,"y":j/w,"dir":0});
            layer_mut(&mut self.d, self.z)[self.sel]["route17"] = r.clone();
            if self.pair {
                r["dir"] = json!(2);
                r["z"] = json!(self.z);
                r["x"] = json!(self.sel % w);
                r["y"] = json!(self.sel / w);
                layer_mut(&mut self.d, z)[j]["route17"] = r
            }
            self.note = "连接已设置".into()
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
                        if kind == "item" {
                            number(ui, "回复", &mut v["heal"], 0)
                        }
                        if kind == "gear" {
                            v["init"] = json!(num(&v["init"]).min(2))
                        }
                        if ui.small_button("删除").clicked() {
                            remove = Some(i)
                        }
                    });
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
                    || arr(layer(&self.d, z)).iter().any(|c| c["itemId"] == *id)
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
                                option_rules(ui, o, &db, &q, true);
                                if many && ui.small_button("删除选项").clicked() {
                                    remove = Some(j)
                                }
                                edit(ui, "动画", &mut o["clip"]);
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
        edit(ui, "对话", &mut p["text"]);
        if btn(ui, "＋ 新选项", false) {
            list(&mut p["options"]).push(self.lib["choice"].clone())
        }
        let len = arr(&p["options"]).len();
        let mut del = None;
        for (j, o) in list(&mut p["options"]).iter_mut().enumerate() {
            ui.push_id(j, |ui| {
                ui.group(|ui| {
                    edit(ui, &format!("选项 {}", j + 1), &mut o["label"]);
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
                    edit(ui, "结果", &mut o["result"]);
                    goto(ui, "成立", &mut o["yes"], &names);
                    if !arr(&o["branch"]).is_empty() {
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
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["属性", "事件", "数据", "连接", "任务"].iter().enumerate() {
                if btn(ui, t, i == self.tab) {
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
                    title(ui, "工程");
                    edit(ui, "名称", &mut self.d["title"]);
                    number(ui, "视野半径（0 全图）", &mut self.d["radius"], 0);
                    if ui.small_button("重命名地图").clicked() {
                        let n = maps(&self.d);
                        let names: Vec<_> = (0..n).map(|i| json!(map_name(&self.d, i))).collect();
                        if self.d["mk17"].is_null() {
                            self.d["mk17"] = json!({"seq":0,"db":[]})
                        }
                        self.d["mk17"]["names"] = V::Array(names)
                    }
                    if self.d["mk17"]["names"][self.z].is_string() {
                        edit(ui, "地图", &mut self.d["mk17"]["names"][self.z]);
                    }
                    ui.separator();
                    if layer(&self.d, self.z)[self.sel]["t"] == "customPickup" {
                        let current = &layer(&self.d, self.z)[self.sel];
                        let mut id = current["itemId"].clone();
                        let db = arr(&self.d["mk17"]["db"]);
                        let name = db
                            .iter()
                            .find(|row| row["id"] == id)
                            .map(|row| st(&row["name"]))
                            .unwrap_or("选择道具");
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
                        muted(ui, "使用透明方图效果最佳。下方图集控制待机和举起画面。");
                        let t = ui.input(|i| i.time) % 2.1;
                        let (rect, _) = ui.allocate_exact_size(vec2(168., 124.), Sense::hover());
                        let k = st(&layer(&self.d, self.z)[self.sel]["ref"]);
                        self.art.show(
                            ui.painter(),
                            &self.d,
                            "EventStateGetItem",
                            rect,
                            (t * 0.5).min(0.98),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        );
                        self.art.held(ui.painter(), &self.d, k, rect, t * 0.5);
                    }
                    let c = &mut layer_mut(&mut self.d, self.z)[self.sel];
                    let a = tile(&self.lib, st(&c["t"]));
                    title(ui, &format!("格子   /   {}", st(&a["label"])));
                    muted(ui, st(&a["hint"]));
                    let id = c["event16"]["id"].as_str().unwrap_or(st(&c["t"]));
                    if ui.link(format!("{}  /  查看复用说明", id)).clicked() {
                        self.guide.show_id(id)
                    }
                    edit(ui, "名称", &mut c["name"]);
                    edit(ui, "文字", &mut c["text"]);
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
                        number(ui, "频道", &mut c["channel"], 1);
                        number(ui, "数量", &mut c["amount"], 0);
                    });
                    if c["t"] == "exit" {
                        number(ui, "所需晶片", &mut c["need"], 0)
                    }
                    if matches!(st(&c["t"]), "arrow" | "catapult" | "cannon") {
                        number(ui, "方向 右下左上 0–3", &mut c["dir"], 0);
                        c["dir"] = json!(ix(&c["dir"]).min(3))
                    }
                    edit(ui, "图集", &mut c["ref"]);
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
                    title(ui, "本地动画");
                    ui.add(TextEdit::singleline(&mut self.query).hint_text("筛选图集名"));
                    let q = self.query.to_lowercase();
                    for a in arr(&self.lib["sheets"])
                        .iter()
                        .filter(|a| st(&a[0]).to_lowercase().contains(&q))
                        .take(70)
                    {
                        let k = st(&a[0]);
                        if ui
                            .selectable_label(c["ref"] == k, format!("{}   ·   {} 帧", k, a[7]))
                            .clicked()
                        {
                            c["ref"] = a[0].clone();
                            if c["pages17"][0].is_object() {
                                c["pages17"][0]["ref"] = a[0].clone()
                            }
                        }
                    }
                }
            });
    }
}
