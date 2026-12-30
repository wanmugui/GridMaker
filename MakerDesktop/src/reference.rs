use super::*;
#[derive(Default)]
pub struct Guide {
    preview: String,
    pub open: bool,
    events: bool,
    q: String,
    group: String,
    id: String,
}
impl Guide {
    pub fn show_id(&mut self, id: &str) {
        *self = Self {
            open: true,
            events: scenes::entry(id)["task"].is_string(),
            id: id.into(),
            ..Default::default()
        }
    }
}
impl Maker {
    fn thumb(&mut self, ui: &Ui, a: &V, r: Rect) {
        let t = ui.input(|i| i.time);
        if !self.art.show(
            ui.painter(),
            &self.d,
            st(&a["art"]),
            r,
            t,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        ) {
            ui.painter()
                .rect_filled(r.shrink(3.), 5., Color32::from_rgb(58, 78, 96));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                st(&a["id"])
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_ascii_uppercase(),
                FontId::proportional(15.),
                MINT,
            );
        }
    }
    pub fn palette(&mut self, ui: &mut Ui) {
        let q = self.filter.trim().to_lowercase();
        let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
        let mut group = "";
        let lib = self.lib["terrain"].clone();
        let mut extra=Vec::new();
        for z in 0..maps(&self.d) {
            for (i,c) in arr(layer(&self.d,z)).iter().enumerate(){
                if arr(&c["pages17"]).is_empty(){continue}
                let w=ix(&self.d["w"]).max(1);
                let label=format!("{}\n{}·{},{}",st(&c["name"]),z+1,i%w+1,i/w+1);
                let art=st(&c["ref"]);
                if !q.is_empty() && !label.to_lowercase().contains(&q) && !art.to_lowercase().contains(&q) && !"工程事件".contains(&q) && !arr(&c["pages17"]).iter().any(|p|st(&p["name"]).to_lowercase().contains(&q)){continue}
                extra.push(json!({"id":format!("live:{z}:{i}"),"label":label,"art":art,"group":"工程事件","effect":"复制事件及全部页面，沿用原变量","trigger":c["name"]}));
            }
        }
        let mut used=std::collections::HashSet::new();
        for (art,group) in arr(&self.lib["sheets"]).iter().map(|s|(st(&s[0]).to_owned(),"本地图集")).chain(arr(&self.d["images"]).iter().enumerate().map(|(i,_)|(format!("img{i}"),"工程图片"))) {
            if art.is_empty() || !used.insert(art.clone()){continue}
            let alias=match art.as_str(){"EventIconSlotmachine"=>"补给箱 物资箱", "EventIconItemBox"=>"箱子", "EventIconTreasure"=>"宝箱",_=>""};
            if !q.is_empty() && !art.to_lowercase().contains(&q) && !group.contains(&q) && !alias.contains(&q){continue}
            let short=art.trim_start_matches("EventIcon").trim_start_matches('_');
            let label=if alias.is_empty(){short.chars().collect::<Vec<_>>().chunks(8).take(2).map(|s|s.iter().collect::<String>()).collect::<Vec<_>>().join("\n")}else{alias.replace(' ',"\n")};
            extra.push(json!({"id":format!("image:{art}"),"label":label,"art":art,"group":group,"trigger":art,"effect":"仅替换格子图，不覆盖事件选项"}));
        }
        let items:Vec<_>=arr(&self.d["mk17"]["db"]).iter().filter(|v|v["kind"]=="item").map(|v|json!({
 "id":format!("item:{}",st(&v["id"])),"group":"工程道具","base":"customPickup","trigger":"踏入拾取","effect":format!("{} · 数量在属性中调整",st(&v["name"])),"label":v["name"],"art":item_icon_name(item_icon(v))
 })).collect();
        let rows: Vec<_> = items
            .iter()
            .chain(arr(&lib))
            .chain(arr(&scenes::catalog()["tiles"]))
            .chain(arr(&scenes::catalog()["boards"]))
            .chain(extra.iter())
            .filter(|a| {
                st(&a["id"]).starts_with("live:") || st(&a["id"]).starts_with("image:") || q.is_empty()
                    || ["label", "id", "group", "effect", "example", "art", "source"]
                        .iter()
                        .any(|k| st(&a[*k]).to_lowercase().contains(&q))
            })
            .collect();
        if rows.is_empty() {
            muted(ui, "未匹配基础格，可在事件手册中查任务");
        }
        for chunk in rows.chunk_by(|a, b| a["group"] == b["group"]) {
            if group != st(&chunk[0]["group"]) {
                group = st(&chunk[0]["group"]);
                ui.add_space(5.);
                ui.colored_label(MINT, format!("{group}   ·   {}", chunk.len()));
            }
            for pair in chunk.chunks(2) {
                ui.horizontal(|ui| {
                    for a in pair {
                        let k = st(&a["id"]);
                        let on = self.tool == Tool::Tile && self.paint == k;
                        let (r, res) = ui.allocate_exact_size(vec2(w, 46.), Sense::click());
                        if ui.is_rect_visible(r) {
                            ui.painter().rect_filled(
                                r,
                                6.,
                                if on {
                                    Color32::from_rgb(27, 98, 87)
                                } else if res.hovered() {
                                    Color32::from_rgb(49, 70, 89)
                                } else {
                                    Color32::from_rgb(34, 46, 61)
                                },
                            );
                            if k.starts_with("item:") {
                                hud::sprite(
                                    &mut self.art,
                                    ui.painter(),
                                    st(&a["art"]),
                                    r.left_center() + vec2(21., 0.),
                                    44.,
                                    Color32::WHITE,
                                );
                            } else {
                                self.thumb(
                                    ui,
                                    a,
                                    Rect::from_center_size(
                                        r.left_center() + vec2(21., 0.),
                                        vec2(34., 32.),
                                    ),
                                );
                            }
                            ui.painter()
                                .with_clip_rect(r.intersect(ui.clip_rect()))
                                .text(
                                    r.left_center() + vec2(42., 0.),
                                    Align2::LEFT_CENTER,
                                    if k.starts_with("board102") {
                                        format!("{}\n{}", st(&a["label"]), &k[k.len() - 3..])
                                    } else {
                                        st(&a["label"]).to_owned()
                                    },
                                    FontId::proportional(if k.starts_with("board") {
                                        12.
                                    } else {
                                        14.
                                    }),
                                    if on { MINT } else { Color32::WHITE },
                                );
                        }
                        let res = res.on_hover_text(format!(
                            "{}  ·  {}\n{}\n右键查看复用说明",
                            k,
                            st(&a["trigger"]),
                            st(&a["effect"])
                        ));
                        if res.secondary_clicked() {
                            self.guide.show_id(a["base"].as_str().unwrap_or(k))
                        }
                        if res.clicked() {
                            self.browser.selected = None;
                            self.paint = k.into();
                            self.tool = Tool::Tile
                        }
                    }
                });
            }
        }
    }
    pub fn reference(&mut self, ctx: &Context) {
        if !self.guide.open {
            return;
        }
        let width = (ctx.screen_rect().width() - 70.).min(970.);
        let height = (ctx.screen_rect().height() - 190.).min(570.);
        let g = &mut self.guide;
        let modal = Modal::new(Id::new("guide")).show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                title(ui, "事件手册");
                for (ev, name) in [(false, "基础格"), (true, "任务模板")] {
                    let count = arr(&scenes::catalog()[if ev { "events" } else { "tiles" }]).len();
                    if btn(ui, &format!("{name}   {count}"), g.events == ev) && ev != g.events {
                        g.preview.clear();
                        g.events = ev;
                        g.group.clear();
                        g.q.clear()
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("关闭    Esc").clicked() {
                        g.open = false
                    }
                });
            });
            let rows = arr(&scenes::catalog()[if g.events { "events" } else { "tiles" }]);
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("category")
                    .width(145.)
                    .selected_text(if g.group.is_empty() {
                        "全部分类"
                    } else {
                        &g.group
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut g.group, String::new(), "全部分类");
                        let mut counts = std::collections::BTreeMap::new();
                        for a in rows {
                            *counts.entry(st(&a["group"])).or_insert(0) += 1
                        }
                        for (k, n) in counts {
                            ui.selectable_value(&mut g.group, k.into(), format!("{k}   {n}"));
                        }
                    });
                ui.add(
                    TextEdit::singleline(&mut g.q)
                        .desired_width(width - 260.)
                        .hint_text("搜索名称、规则、任务、注释、图集或 ID"),
                );
                if ui.button("清空").clicked() {
                    g.q.clear();
                    g.group.clear()
                }
            });
            ui.separator();
            let q = g.q.trim().to_lowercase();
            let list: Vec<_> = rows
                .iter()
                .filter(|a| g.group.is_empty() || a["group"] == g.group)
                .filter(|a| {
                    q.is_empty() || {
                        static INDEX: std::sync::OnceLock<HashMap<String, String>> =
                            std::sync::OnceLock::new();
                        let s = &INDEX.get_or_init(|| {
                            ["tiles", "events"]
                                .into_iter()
                                .flat_map(|key| arr(&scenes::catalog()[key]))
                                .map(|v| (st(&v["id"]).to_owned(), v.to_string().to_lowercase()))
                                .collect()
                        })[st(&a["id"])];
                        q.split_whitespace().all(|word| s.contains(word))
                    }
                })
                .collect();
            if list.is_empty() {
                muted(ui, "没有匹配项，请调整分类或关键词");
                return;
            }
            if !list.iter().any(|a| a["id"] == g.id) {
                g.preview.clear();
                g.id = st(&list[0]["id"]).into()
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(width * 0.36, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        muted(ui, format!("匹配 {} 条", list.len()));
                        ScrollArea::vertical()
                            .id_salt(("lookup", g.events, &g.group, &g.q))
                            .show_rows(ui, 42., list.len(), |ui, range| {
                                for i in range {
                                    let a = list[i];
                                    let name = if g.events {
                                        st(&a["name"])
                                    } else {
                                        st(&a["label"])
                                    };
                                    let (r, res) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 42.),
                                        Sense::click(),
                                    );
                                    if res.clicked() {
                                        g.preview.clear();
                                        g.id = st(&a["id"]).into()
                                    }
                                    let active = a["id"] == g.id;
                                    let p =
                                        ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                                    p.rect_filled(
                                        r,
                                        5.,
                                        if active {
                                            Color32::from_rgb(27, 83, 78)
                                        } else if res.hovered() {
                                            Color32::from_rgb(46, 64, 80)
                                        } else {
                                            PANEL
                                        },
                                    );
                                    for (dy, s, c, size) in [
                                        (
                                            11.,
                                            format!("{}   ·   {name}", st(&a["group"])),
                                            if active { MINT } else { Color32::WHITE },
                                            15.,
                                        ),
                                        (
                                            31.,
                                            format!(
                                                "{}    {}",
                                                st(&a["id"]),
                                                if g.events {
                                                    st(&a["source"])
                                                } else {
                                                    st(&a["trigger"])
                                                }
                                            ),
                                            DIM,
                                            13.,
                                        ),
                                    ] {
                                        p.text(
                                            r.min + vec2(10., dy),
                                            Align2::LEFT_CENTER,
                                            s,
                                            FontId::proportional(size),
                                            c,
                                        );
                                    }
                                }
                            });
                    },
                );
                ui.separator();
                let a = scenes::entry(&g.id);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 5.);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(68., 62.), Sense::hover());
                        let t = ui.input(|i| i.time);
                        self.art.show(
                            ui.painter(),
                            &self.d,
                            if g.preview.is_empty() {
                                st(&a["art"])
                            } else {
                                &g.preview
                            },
                            r,
                            t,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        );
                        ui.vertical(|ui| {
                            title(ui, st(&a[if g.events { "name" } else { "label" }]));
                            ui.colored_label(
                                GOLD,
                                format!("{}    {}", st(&a["group"]), st(&a["source"])),
                            );
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(MINT, &g.id);
                        if ui.button("复制 ID").clicked() {
                            ctx.copy_text(g.id.clone())
                        }
                        if !g.events {
                            if btn(ui, "使用画笔", true) {
                                self.browser.selected = None;
                                self.browser.tasks = false;
                                self.paint = g.id.clone();
                                self.tool = Tool::Tile;
                                g.open = false
                            }
                        } else {
                            let c = &mut layer_mut(&mut self.d, self.z)[self.sel];
                            let ok = c["t"] == "floor" && !c["route17"].is_object();
                            if ui
                                .add_enabled(ok, Button::new("放到选中通路"))
                                .on_disabled_hover_text("请先选中没有地图连接的普通通路")
                                .clicked()
                            {
                                if let Ok(mut v) = scenes::cell(&self.lib, &json!(g.id)) {
                                    for k in ["bg", "span17", "heightMode", "liftChannel"] {
                                        v[k] = c[k].clone()
                                    }
                                    *c = v;
                                    self.tool = Tool::Pick;
                                    self.page = 0;
                                    g.open = false
                                }
                            }
                        }
                    });
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt(("detail", &g.id.clone()))
                        .max_height(height - 115.)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for anim in arr(&a["animations"]) {
                                    let id = st(&anim["id"]);
                                    let name = if a["art"] == id {
                                        "常态"
                                    } else if a["enter"] == id {
                                        "入场"
                                    } else if a["speak"] == id {
                                        "交谈"
                                    } else {
                                        arr(&a["options"])
                                            .iter()
                                            .find(|o| o["clip"] == id)
                                            .map(|o| st(&o["label"]))
                                            .unwrap_or("动作")
                                    };
                                    if ui
                                        .selectable_label(
                                            g.preview == id
                                                || (g.preview.is_empty() && a["art"] == id),
                                            format!("{name} {}帧", ix(&anim["frames"])),
                                        )
                                        .on_hover_text(st(&anim["path"]))
                                        .clicked()
                                    {
                                        g.preview = id.into()
                                    }
                                }
                            });
                            for (k, label) in [
                                ("task", "任务"),
                                ("basis", "匹配依据"),
                                ("hint", "线索"),
                                ("trigger", "触发"),
                                (
                                    "requires",
                                    if g.events {
                                        "首项前提"
                                    } else {
                                        "前置条件"
                                    },
                                ),
                                ("params", "设置"),
                                ("reads", "读取"),
                                ("effect", "结算"),
                                ("repeat", "重复"),
                                ("example", "复用示例"),
                            ] {
                                if let Some(v) = a[k].as_str().filter(|v| !v.is_empty()) {
                                    ui.horizontal_top(|ui| {
                                        ui.add_sized(
                                            [80., 19.],
                                            Label::new(RichText::new(label).color(DIM)),
                                        );
                                        ui.label(v);
                                    });
                                }
                            }
                            if let Some(skins) = a["sourceData"]["skins"].as_object() {
                                let data = &a["sourceData"];
                                ui.colored_label(
                                    MINT,
                                    format!(
                                        "实体 {} · 状态机 {} · {} 套皮肤",
                                        data["entity"]["ID"],
                                        data["entity"]["StateMachine"],
                                        skins.len()
                                    ),
                                );
                                muted(ui, "NPC 默认待机可核对。专属交互图集和剧情分支待核对。");
                            }
                            if g.events {
                                ui.colored_label(
                                    GOLD,
                                    if a["repeat"] == true {
                                        "可重复触发"
                                    } else {
                                        "一次性结算"
                                    },
                                );
                                for o in arr(&a["options"]) {
                                    ui.group(|ui| {
                                        ui.colored_label(
                                            MINT,
                                            format!("{}   /   {}", st(&o["label"]), st(&o["kind"])),
                                        );
                                        ui.label(st(&o["effect"]));
                                        for k in ["key", "clip"] {
                                            if !st(&o[k]).is_empty() {
                                                muted(ui, st(&o[k]))
                                            }
                                        }
                                    });
                                }
                                muted(ui, "选项按本地线索推定。占位模板需要自行编写剧情和分支。");
                                for e in arr(&a["entities"]) {
                                    ui.label(format!(
                                        "实体 {}   {}  ·  脚本 {}  ·  状态机 {}",
                                        st(&e["实体编号"]),
                                        st(&e["注释"]),
                                        st(&e["行为脚本"]),
                                        st(&e["状态机"])
                                    ));
                                }
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("搭配");
                                    for v in arr(&a["related"]) {
                                        let id = st(v);
                                        if ui.button(st(&scenes::entry(id)["label"])).clicked() {
                                            g.show_id(id)
                                        }
                                    }
                                });
                            }
                            ui.separator();
                            for (k, label) in [
                                ("art", "图像"),
                                ("clip", "动效"),
                                ("enter", "入场"),
                                ("speak", "交谈"),
                                ("atlas", "图集编号"),
                            ] {
                                if !st(&a[k]).is_empty() {
                                    muted(ui, format!("{label}    {}", st(&a[k])))
                                }
                            }
                        });
                });
            });
        });
        if modal.should_close() {
            self.guide.open = false
        }
    }
}
