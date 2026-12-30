use super::*;
#[derive(Default)]
pub struct Browser {
    pub tasks: bool,
    pub selected: Option<usize>,
    query: String,
    group: String,
    actor_query: String,
    actors: Vec<(String, String)>,
}
fn actor_label(id: &str) -> Option<String> {
    Some(
        match id {
            "Anbi" => "安比",
            "Anton" => "安东",
            "Billy" => "比利",
            "Nostradamus" => "预言家",
            "Aokaku" => "苍角",
            "Ben" => "本",
            "Burnice" => "柏妮思",
            "Caesar" => "凯撒",
            "Corin" => "可琳",
            "Ellen" => "艾莲",
            "HaruMasa" => "悠真",
            "Light" => "莱特",
            "Lucy" => "露西",
            "Lycaon" => "莱卡恩",
            "Piper" => "派派",
            "QingYi" => "青衣",
            "Rina" => "丽娜",
            "Yanagi" => "柳",
            "ZhuYuan" => "朱鸢",
            "Unagi" => "Unagi",
            "NPC_Unknown" => "神秘人",
            "NPC_Unknown_Female" => "陌生女子",
            "NPC_Unknown_Male" => "陌生男子",
            "BangbooMerchant" => "邦布商人",
            "Bangboo_Anastella" | "Bangboo_Drusilla" | "Lisa" | "Longinus" | "Tsubaki"
            | "OokumaMari" | "Spike" => id,
            _ if id
                .strip_prefix("NPC_")
                .is_some_and(|s| s.parse::<u32>().is_ok()) =>
            {
                id
            }
            _ => return None,
        }
        .into(),
    )
}
pub fn clip(lib: &V, id: &str, suffix: &str) -> String {
    let Some(base) = id.strip_suffix("_Idle") else {
        return id.into();
    };
    let key = format!("{base}{suffix}");
    if arr(&lib["sheets"]).iter().any(|s| s[0] == key) {
        key
    } else {
        id.into()
    }
}
fn bind(lib: &V, c: &mut V, id: &str, name: &str) {
    c["talkArt"] = json!(clip(lib, id, "_Idle_Speak"));
    c["ref"] = json!(id);
    c["name"] = json!(name);
}
pub fn card() -> Frame {
    Frame::new()
        .fill(Color32::from_rgb(30, 42, 55))
        .stroke(Stroke::new(1_f32, Color32::from_rgb(50, 68, 84)))
        .corner_radius(8)
        .inner_margin(10)
}
impl Browser {
    pub fn new(lib: &V) -> Self {
        let mut actors = std::collections::BTreeMap::new();
        for a in arr(&lib["sheets"]) {
            let key = st(&a[0]);
            if let Some(id) = key
                .strip_prefix("EventIcon")
                .and_then(|k| k.strip_suffix("_Idle"))
            {
                if let Some(name) = actor_label(id.trim_start_matches('_')) {
                    actors.insert(key.to_string(), name);
                }
            }
        }
        Self {
            actors: actors.into_iter().collect(),
            ..Default::default()
        }
    }
    pub fn actor(&mut self, ui: &mut Ui, lib: &V, c: &mut V) {
        let id = c["ref"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(st(&tile(lib, "talk")["art"]))
            .to_owned();
        let name = self
            .actors
            .iter()
            .find(|x| family(&x.0) == family(&id))
            .map(|x| x.1.as_str())
            .unwrap_or("自定义图集");
        let mut select = None;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ComboBox::from_id_salt("actor-picker")
                .width(ui.available_width())
                .height(310.)
                .selected_text(format!(
                    "更换人物   ·   {name}   /   {} 位",
                    self.actors.len()
                ))
                .show_ui(ui, |ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.actor_query)
                            .hint_text("搜索人物名 / NPC 编号")
                            .desired_width(f32::INFINITY),
                    );
                    let q = self.actor_query.trim().to_lowercase();
                    for (k, n) in &self.actors {
                        if !n.contains(&q) && !k.to_lowercase().contains(&q) {
                            continue;
                        }
                        let code = k
                            .trim_start_matches("EventIcon")
                            .trim_start_matches('_')
                            .trim_end_matches("_Idle");
                        let label = if code == n {
                            n.clone()
                        } else {
                            format!("{n}   ·   {code}")
                        };
                        if ui.selectable_label(k == &id, label).clicked() {
                            select = Some((k.clone(), n.clone()));
                            ui.close_menu()
                        }
                    }
                });
            if let Some((key, n)) = select {
                bind(lib, c, &key, &n);
                self.actor_query.clear()
            }
            let mut speaker = st(&c["name"]).to_owned();
            ui.horizontal(|ui| {
                ui.label("说话人");
                if ui
                    .add(
                        TextEdit::singleline(&mut speaker)
                            .hint_text("可自定义称呼")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    c["name"] = json!(speaker)
                }
            });
            let mut text = st(&c["text"]).to_owned();
            if ui
                .add(
                    TextEdit::multiline(&mut text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("输入对白，每行一句"),
                )
                .changed()
            {
                c["text"] = json!(text)
            }
        });
    }
}
impl Maker {
    pub fn task_brushes(&mut self, ui: &mut Ui) {
        let b = &mut self.browser;
        ui.add(
            TextEdit::singleline(&mut b.query)
                .hint_text("任务、人物、事件编号")
                .desired_width(f32::INFINITY),
        );
        let info = arr(&scenes::catalog()["events"]);
        let events = arr(&self.lib["events"]);
        let groups = info
            .iter()
            .map(|a| st(&a["group"]))
            .collect::<std::collections::BTreeSet<_>>();
        ComboBox::from_id_salt("task-group")
            .width(ui.available_width())
            .selected_text(if b.group.is_empty() {
                "全部分类"
            } else {
                &b.group
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut b.group, String::new(), "全部分类");
                for g in groups {
                    ui.selectable_value(&mut b.group, g.into(), g);
                }
            });
        let q = b.query.trim().to_lowercase();
        let rows: Vec<_> = events
            .iter()
            .zip(info)
            .enumerate()
            .filter(|(_, (e, a))| {
                (b.group.is_empty() || a["group"] == b.group)
                    && (q.is_empty()
                        || [&e[0], &e[1]["id"], &e[1]["name"], &a["group"], &a["source"]]
                            .iter()
                            .any(|x| st(x).to_lowercase().contains(&q)))
            })
            .collect();
        muted(ui, format!("{} 条 · 右键查看说明", rows.len()));
        ScrollArea::vertical()
            .id_salt(("task-brushes", q, &b.group))
            .max_height(420.)
            .show_rows(ui, 56., rows.len(), |ui, range| {
                for i in range {
                    let (idx, (e, a)) = rows[i];
                    let ev = &e[1];
                    let r = ui
                        .add_sized(
                            [ui.available_width(), 56.],
                            Button::new(format!(
                                "{}\n{} · {}",
                                st(&ev["name"]),
                                st(&a["group"]),
                                st(&a["source"])
                            ))
                            .truncate()
                            .selected(self.tool == Tool::Tile && b.selected == Some(idx)),
                        )
                        .on_hover_text(format!(
                            "{}\n{}\n{}",
                            st(&e[0]),
                            st(&ev["id"]),
                            st(&ev["text"])
                        ));
                    if r.secondary_clicked() {
                        self.guide.show_id(st(&ev["id"]))
                    }
                    if r.clicked() {
                        self.tool = Tool::Tile;
                        self.paint = "normal".into();
                        b.selected = Some(idx);
                        self.note = format!("点地图放置 {} · {}", st(&ev["name"]), st(&ev["id"]))
                    }
                }
            });
    }
}
pub fn template(lib: &V, ev: &V) -> V {
    let mut c = tile(lib, "normal")["cell"].clone();
    for k in ["name", "text", "ref", "channel"] {
        c[k] = ev[k].clone()
    }
    c["event16"] = ev.clone();
    c
}

fn family(id: &str) -> &str {
    for prefix in [
        "EventIcon_Battle",
        "EventIcon_CollapseFloor",
        "EventIcon_Fence",
    ] {
        if id.strip_prefix(prefix).is_some_and(|s| s.starts_with('_')) {
            return prefix;
        }
    }
    if id.starts_with("EventIcon_Rock") && id.ends_with("_Idle") {
        return "EventIcon_Rock";
    }
    if id.starts_with("EventIconConveryerBelt_") && id.ends_with("_Single") {
        return "EventIconConveryerBelt";
    }

    for suffix in [
        "_Idle_Speak",
        "_Idle",
        "_Down",
        "_Up",
        "_Left",
        "_Right",
        "_Move",
        "_Start",
        "_Open",
        "_ON",
        "_OFF",
        "_On",
        "_Off",
        "_B",
        "_L",
        "_R",
        "_T",
    ] {
        if let Some(stem) = id.strip_suffix(suffix) {
            return stem;
        }
    }
    id
}
fn related<'a>(lib: &'a V, id: &str) -> Vec<&'a str> {
    if id.is_empty() {
        return vec![];
    }
    let stem = family(id);
    let mut keys = arr(&lib["sheets"])
        .iter()
        .map(|s| st(&s[0]))
        .filter(|k| family(k) == stem)
        .collect::<Vec<_>>();
    keys.sort_unstable_by_key(|k| {
        (
            if k.ends_with("_Idle") {
                0
            } else if k.ends_with("_Speak") {
                1
            } else if k.ends_with("_Start") {
                2
            } else {
                3
            },
            *k,
        )
    });
    keys.dedup();
    keys
}
fn variant_label<'a>(id: &'a str, stem: &str) -> &'a str {
    match id.strip_prefix(stem).unwrap_or(id) {
        "_Horizontal" => "横向",
        "_VerticalLeft" => "左纵向",
        "_VerticalRight" => "右纵向",
        "_KnotLD" => "左下角",
        "_KnotLT" => "左上角",
        "_KnotRD" => "右下角",
        "_KnotRT" => "右上角",
        "_1" => "样式一",
        "_2" => "样式二",
        "_3" => "样式三",
        "1Energy0_Hard1_Idle" => "硬岩 1",
        "1Energy0_Hard2_Idle" => "硬岩 2",
        "1Energy1_Idle" => "岩石 1-1",
        "1Energy2_Idle" => "岩石 1-2",
        "1Energy3_Idle" => "岩石 1-3",
        "2Energy0_Idle" => "岩石 2-0",
        "2Energy1_Idle" => "岩石 2-1",
        "2Energy2_Idle" => "岩石 2-2",
        "2Energy3_Idle" => "岩石 2-3",
        "3Energy0_Idle" => "岩石 3-0",
        "3Energy1_Idle" => "岩石 3-1",
        "3Energy2_Idle" => "岩石 3-2",
        "3Energy3_Idle" => "岩石 3-3",
        "_MinorEnemy" => "普通敌人",
        "_Elite" => "精英",
        "_DoubleElite" => "双精英",
        "_MiniBoss" => "小首领",
        "_DoubleMiniBoss" => "双小首领",
        "_MiniBossWithElite" => "小首领与精英",
        "_MajorBoss" => "首领",
        "_MajorBossWithElite" => "首领与精英",
        "_MajorBossWithMinions" => "首领与小怪",
        "_Right_Single" => "向右",
        "_Left_Single" => "向左",
        "_Up_Single" => "向上",
        "_Down_Single" => "向下",
        "_Idle_Speak" => "说话",
        "_Idle" => "待机",
        "_Start" => "入场",
        "_Open" => "开启",
        "_Up" | "_T" => "向上",
        "_Down" | "_B" => "向下",
        "_Left" | "_L" => "向左",
        "_Right" | "_R" => "向右",
        "_Move" => "移动",
        "_ON" | "_On" => "开",
        "_OFF" | "_Off" => "关",
        "" => "默认",
        s => s,
    }
}
pub fn variants(
    ui: &mut Ui,
    lib: &V,
    art: &mut art::Art,
    c: &mut V,
    talk: bool,
    preview: &mut preview::Preview,
) {
    let tile = tile(lib, st(&c["t"]));
    let key = c["ref"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(st(&tile["art"]))
        .to_owned();
    let keys = related(lib, &key);
    if keys.is_empty() {
        return;
    }
    let stem = family(&key);
    let mode = ui.make_persistent_id(("talk-variant-mode", stem));
    let mut dialog = talk && ui.data(|d| d.get_temp::<bool>(mode).unwrap_or(false));
    let speaking = c["talkArt"]
        .as_str()
        .filter(|k| !k.is_empty())
        .unwrap_or(&key)
        .to_owned();
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.colored_label(MINT, format!("样式差分   {}", keys.len()));
            if talk {
                ui.selectable_value(&mut dialog, false, "地图形象");
                ui.selectable_value(&mut dialog, true, "对话形象");
                ui.data_mut(|d| d.insert_temp(mode, dialog));
            } else {
                muted(ui, "点击切换格子图集")
            }
        });
        let width = (ui.available_width() - ui.spacing().item_spacing.x * 2.) / 3.;
        for row in keys.chunks(3) {
            ui.horizontal_top(|ui| {
                for &id in row {
                    ui.push_id(id, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            let (r, res) =
                                ui.allocate_exact_size(vec2(width, width * 0.70), Sense::click());
                            ui.painter().rect_filled(r, 5., BG);
                            if ui.is_rect_visible(r)
                                && !art.show(
                                    ui.painter(),
                                    &V::Null,
                                    id,
                                    r.shrink(3.),
                                    ui.input(|i| i.time),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                )
                            {
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    if art.failed(id) {
                                        "读取失败"
                                    } else {
                                        "加载中…"
                                    },
                                    FontId::proportional(13.),
                                    DIM,
                                );
                            }
                            let active = if dialog { id == speaking } else { id == key };
                            if active || res.hovered() {
                                ui.painter().rect_stroke(
                                    r,
                                    5.,
                                    Stroke::new(1.5_f32, MINT),
                                    StrokeKind::Inside,
                                );
                            }
                            let label = variant_label(id, stem);
                            let hit = res
                                .on_hover_text(format!("{id}\n点击应用当前差分"))
                                .clicked();
                            let map = ui
                                .add_sized(
                                    [width, 23.],
                                    Button::new(label).selected(active).truncate(),
                                )
                                .on_hover_text(id)
                                .clicked();
                            if hit || map {
                                if dialog {
                                    c["talkArt"] = json!(id)
                                } else {
                                    preview.apply(c, id);
                                    if talk {
                                        c["talkArt"] = json!(speaking);
                                    }
                                    if matches!(st(&c["t"]), "arrow" | "cannon" | "catapult") {
                                        if let Some(dir) = ["Right", "Down", "Left", "Up"]
                                            .iter()
                                            .position(|d| id.contains(d))
                                        {
                                            c["dir"] = json!(dir)
                                        }
                                    }
                                }
                            }
                        });
                    });
                }
            });
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speaker_and_template() {
        let lib = load_library();
        let b = Browser::new(&lib);
        if b.actors.is_empty() {
            return;
        }
        let mut p = Play::new(&lib["maps"][0]).unwrap();
        let mut c = tile(&lib, "talk")["cell"].clone();
        c["text"] = json!("一\n二");
        for (id, n) in &b.actors {
            bind(&lib, &mut c, id, n);
            assert_eq!(c["text"], "一\n二");
            assert!(related(&lib, id).contains(&st(&c["talkArt"])));
            layer_mut(&mut p.d, p.z)[p.pos] = c.clone();
            p.interact(true);
            let prompt = p.prompt.take().unwrap();
            assert_eq!(prompt["name"], *n);
            assert_eq!(prompt["ref"], *id);
            assert_eq!(prompt["speak"], c["talkArt"]);
        }
        assert_eq!(
            arr(&scenes::catalog()["events"]).len(),
            arr(&lib["events"]).len()
        );
        for e in arr(&lib["events"]) {
            assert_eq!(template(&lib, &e[1])["event16"], e[1]);
        }
    }
}
