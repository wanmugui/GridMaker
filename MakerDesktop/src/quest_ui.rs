fn option_rules(ui: &mut Ui, o: &mut V, db: &V, q: &V, template: bool) {
    ui.collapsing("角色、战斗与地图效果", |ui| {
        ui.horizontal(|ui| {
            ui.label("行为");
            let mut types = vec![
                ("", "普通"),
                ("交友", "交友"),
                ("支援", "支援"),
                ("战斗", "战斗"),
                ("判定", "随机判定"),
                ("抽奖", "抽奖"),
                ("离开", "离开"),
            ];
            let old = st(&o["type"]).to_owned();
            if !types.iter().any(|(k, _)| *k == old) {
                types.push((old.as_str(), old.as_str()));
            }
            pick(ui, "action", &mut o["type"], &types);
        });
        let mut choices = vec![("", "默认")];
        for a in arr(&q["actors"]) {
            choices.push((st(&a["id"]), st(&a["name"])))
        }
        ui.horizontal(|ui| {
            ui.label("角色");
            pick(ui, "actor", &mut o["actor"], &choices);
        });
        if o["type"] != "交友" {
            ComboBox::from_id_salt("relation")
                .selected_text(
                    ["未见", "认识", "好友", "敌对", "已击败"]
                        .get(o["relation"].as_u64().unwrap_or(9) as usize)
                        .unwrap_or(&"保持")
                        .to_string(),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut o["relation"], V::Null, "保持");
                    for (i, t) in ["未见", "认识", "好友", "敌对", "已击败"]
                        .iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut o["relation"], json!(i), *t);
                    }
                });
        }
        if !arr(&q["common"]).is_empty() {
            let mut items = vec![("", "无")];
            for a in arr(&q["common"]) {
                items.push((st(&a["id"]), st(&a["name"])))
            }
            ui.horizontal(|ui| {
                ui.label("公共事件");
                pick(ui, "shared", &mut o["common"], &items);
            });
        }
        ui.collapsing("概率扣血", |ui| {
            number(ui, "触发概率 %", &mut o["riskPercent"], 0);
            if num(&o["riskPercent"]) > 100 {
                o["riskPercent"] = json!(100);
            }
            number(ui, "扣除生命", &mut o["riskHp"], 0);
        });
        let mut silver = o["silverBurst"] == true;
        if ui.checkbox(&mut silver, "获得银币时播放散落动效").changed() {
            o["silverBurst"] = json!(silver);
        }
        let mut rescue = o["continueAtZero"] == true;
        if ui.checkbox(&mut rescue, "生命归零时继续剧情（需指定下一页）").changed() {
            o["continueAtZero"] = json!(rescue);
        }
        let mut transfer=o["transfer"].is_object();
        if ui.checkbox(&mut transfer,"执行后转移玩家").changed() {
            o["transfer"]=if transfer { json!({"map":1,"x":1,"y":1,"page":0}) } else {V::Null};
        }
        if transfer {
            ui.small("地图、列、行从 1 开始。落点可选通路、起点或普通事件。");
            for (key,label) in [("map","地图"),("x","列"),("y","行"),("page","打开事件页（0 不打开）")] {
                number(ui,label,&mut o["transfer"][key],if key=="page"{0}else{1});
            }
        }
        ui.collapsing("受伤转为回复", |ui| {
            let mut items = vec![("", "未启用")];
            for row in arr(db) {
                items.push((st(&row["id"]), st(&row["name"])));
            }
            pick(ui, "absorb", &mut o["absorbKey"], &items);
            number(ui, "持有时触发概率 %", &mut o["absorbPercent"], 0);
            if num(&o["absorbPercent"]) > 100 {
                o["absorbPercent"] = json!(100);
            }
        });
        let mut combat = o["enemy"].is_object();
        if ui.checkbox(&mut combat, "按属性战斗").changed() {
            o["enemy"] = if combat {
                json!({"hp":4,"attack":2,"defense":0,"limit":0,"xp":10})
            } else {
                V::Null
            };
            if combat {
                o["hp"] = json!(0);
                o["clip"] = json!("EventStateBattle")
            }
        }
        if combat {
            let mut step = o["enemy"]["rounds"] == true;
            if ui.checkbox(&mut step, "逐回合攻击").changed() {
                o["enemy"]["rounds"] = json!(step);
            }
            muted(ui, "我方先攻，击败敌人后执行奖励。超时算战败。");
            for (k, t) in [
                ("hp", "敌方体力"),
                ("attack", "攻击"),
                ("defense", "防御"),
                ("limit", "回合上限（0 不限）"),
                ("xp", "经验"),
            ] {
                number(ui, t, &mut o["enemy"][k], if k == "hp" { 1 } else { 0 });
            }
        }
        if ui.small_button("＋ 改变地形").clicked() {
            list(&mut o["terrain"]).push(json!({"z":1,"x":1,"y":1}))
        }
        let mut del = None;
        for (j, r) in list(&mut o["terrain"]).iter_mut().enumerate() {
            ui.push_id(j, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (k, t) in [("z", "地图"), ("x", "列"), ("y", "行")] {
                        number(ui, t, &mut r[k], 1)
                    }
                    let mut wall = r["wall"] == true;
                    if ui.checkbox(&mut wall, "设墙（否则开路）").changed() {
                        r["wall"] = json!(wall)
                    }
                    if ui.small_button("移除").clicked() {
                        del = Some(j)
                    }
                });
            });
        }
        if let Some(j) = del {
            list(&mut o["terrain"]).remove(j);
        }
        if template {
            conditions(ui, "可选条件", &mut o["when"], db, false);
            conditions(ui, "依次执行", &mut o["do"], db, true);
            edit(ui, "后续事件 ID", &mut o["next"]);
        }
    });
}
impl Maker {
    fn quest_ui(&mut self, ui: &mut Ui) {
        title(ui, "任务与角色");
        if let Some(note) = self.d["quest"]["atlasNote"].as_str() {
            ui.colored_label(GOLD, "自编关卡 · 资料来源");
            muted(ui, note);
        }
        if ui.button("检查关卡").clicked() {
            self.note = match scenes::check(&self.lib, &self.d) {
                Ok(w) => format!("检查通过 · {} 条提示", w.len()),
                Err(e) => e,
            };
        }
        let db = play::fields(&self.d);
        let inferred = play::roster(&self.d);
        let q = &mut self.d["quest"];
        if q.is_null() {
            if ui.button("启用任务配置").clicked() {
                *q = json!({"seed":42,"levelXp":10})
            } else {
                muted(ui, "启用后可编辑角色名单、目标、公共事件和结局。");
                return;
            }
        }
        ui.horizontal_wrapped(|ui| {
            let count = q["texts"].as_object().map_or(0, |m| m.len());
            ui.label(format!("工程对白 · {count} 条"));
            if ui
                .button("合并 JSON")
                .on_hover_text("文本键到正文的对象。只补空缺，保留已有内容。")
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("对白表", &["json"])
                    .pick_file()
                {
                    let data = fs::read_to_string(path).ok().and_then(|s| {
                        serde_json::from_str::<V>(s.trim_start_matches('\u{feff}')).ok()
                    });
                    if let Some(m) = data
                        .as_ref()
                        .and_then(V::as_object)
                        .filter(|m| m.iter().all(|(k, v)| !k.is_empty() && v.is_string()))
                    {
                        let mut added = 0;
                        for (key, v) in m {
                            if !st(v).trim().is_empty() && st(&q["texts"][key]).is_empty() {
                                q["texts"][key] = v.clone();
                                added += 1;
                            }
                        }
                        self.note = format!("补入 {added} 条对白，请保存工程");
                    } else {
                        self.note = "无法读取对白表，请使用文本键到正文的 JSON 对象".into()
                    }
                }
            }
        });
        ui.collapsing("开局与成长", |ui| {
            number(ui, "随机种子", &mut q["seed"], 0);
            number(ui, "升级经验", &mut q["levelXp"], 1);
            for (k, t, n) in [
                ("max", "体力上限", 6),
                ("hp", "体力", 6),
                ("maxEnergy", "能量上限", 100),
                ("energy", "初始能量", 0),
                ("attack", "攻击", 1),
                ("defense", "防御", 0),
                ("points", "属性点", 0),
            ] {
                if !q["initial"][k].is_number() {
                    q["initial"][k] = json!(n)
                }
                number(
                    ui,
                    t,
                    &mut q["initial"][k],
                    if k == "maxEnergy" || k == "max" || k == "hp" {
                        1
                    } else {
                        0
                    },
                );
            }
        });
        if q["actors"].is_array() && ui.button("补入地图中新增的角色").clicked() {
            let mut src = self.d.clone();
            src["quest"]["actors"] = V::Null;
            let candidates = play::roster(&src);
            let q = &mut self.d["quest"];
            for a in candidates {
                if !arr(&q["actors"])
                    .iter()
                    .any(|r| r["id"] == a["id"] || arr(&r["aliases"]).contains(&a["id"]))
                {
                    list(&mut q["actors"]).push(a)
                }
            }
            return;
        }
        if !q["actors"].is_array() {
            muted(ui, "按地图自动识别角色。自定义名单后需手动添加新角色。");
            for r in &inferred {
                ui.label(format!(
                    "{} · {}",
                    st(&r["name"]),
                    if r["count"] == false {
                        "候选"
                    } else {
                        "计数"
                    }
                ));
            }
            if ui.button("转为自定义名单").clicked() {
                q["actors"] = json!(inferred)
            }
        }
        for (k, t) in [
            ("actors", "角色"),
            ("common", "公共事件"),
            ("goals", "任务目标"),
            ("endings", "结局"),
        ] {
            if k == "actors" && !q[k].is_array() {
                continue;
            }
            ui.separator();
            if k == "endings" {
                muted(ui, "出口按顺序匹配第一个结局。均不满足时禁止通行。")
            }
            if ui.button(format!("＋ {t}")).clicked() {
                let rows = list(&mut q[k]);
                let mut n = rows.len() + 1;
                while rows.iter().any(|a| a["id"] == format!("{k}{n}")) {
                    n += 1
                }
                rows.push(json!({"id":format!("{k}{n}"),"name":format!("{t} {n}"),"when":[]}));
            }
            let rows = list(&mut q[k]);
            let mut del = None;
            let mut up = None;
            for (j, r) in rows.iter_mut().enumerate() {
                ui.push_id((k, j), |ui| {
                    ui.collapsing(format!("{} · {}", j + 1, st(&r["name"])), |ui| {
                        edit(ui, "编号", &mut r["id"]);
                        edit(ui, "名称", &mut r["name"]);
                        if k == "actors" {
                            let fallback = st(&scenes::entry(st(&r["id"]))["supportKey"]);
                            if !fallback.is_empty() {
                                muted(ui, format!("默认支援文本键 {fallback}"))
                            }
                            edit(ui, "支援文本键", &mut r["supportKey"]);
                            let mut counted = r["count"] != false;
                            if ui.checkbox(&mut counted, "计入好友及支援名单").changed() {
                                r["count"] = json!(counted)
                            }
                            let mut aliases = arr(&r["aliases"])
                                .iter()
                                .map(st)
                                .collect::<Vec<_>>()
                                .join(",");
                            ui.label("关联事件 ID（逗号分隔）");
                            if ui.text_edit_singleline(&mut aliases).changed() {
                                r["aliases"] = json!(aliases
                                    .split([',', '，'])
                                    .map(str::trim)
                                    .collect::<Vec<_>>())
                            }
                        } else {
                            conditions(ui, "满足条件", &mut r["when"], &db, false);
                            if k == "common" {
                                conditions(ui, "执行效果", &mut r["do"], &db, true)
                            }
                            if k == "goals" {
                                let mut optional = r["optional"] == true;
                                if ui.checkbox(&mut optional, "可选目标").changed() {
                                    r["optional"] = json!(optional)
                                }
                            }
                        }
                        ui.horizontal(|ui| {
                            if j > 0 && ui.small_button("上移").clicked() {
                                up = Some(j)
                            }
                            if ui.small_button("删除").clicked() {
                                del = Some(j)
                            }
                        });
                    });
                });
            }
            if let Some(j) = del {
                rows.remove(j);
            } else if let Some(j) = up {
                rows.swap(j, j - 1)
            }
        }
    }
}
