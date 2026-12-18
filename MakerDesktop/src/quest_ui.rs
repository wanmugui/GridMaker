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
        let sample = self.root.join("Audit/预言之下-验收/信号接力.grid.json");
        if cfg!(local_pack)
            && sample.is_file()
            && ui.button("打开示例 · 信号接力").clicked()
            && self.confirm()
        {
            self.open(sample);
            self.file = None;
            return;
        }
        if ui.button("打开示例 · 山口的信号").clicked() && self.confirm() {
            let s: V = serde_json::from_str(include_str!("../example.json")).unwrap();
            match scenes::build(&self.lib, &s) {
                Ok(d) => self.replace(d, None),
                Err(e) => self.note = e,
            }
            return;
        }
        if ui.button("检查工程").clicked() {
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
        ui.collapsing("开局与成长", |ui| {
            number(ui, "随机种子", &mut q["seed"], 0);
            number(ui, "升级经验", &mut q["levelXp"], 1);
            for (k, t, n) in [
                ("max", "体力上限", 6),
                ("hp", "体力", 6),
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
                    if k == "max" || k == "hp" { 1 } else { 0 },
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
