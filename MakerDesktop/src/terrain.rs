use super::*;
pub fn extend(lib: &mut V) {
    let mut rows = vec![];
    for (id, label, key) in [
        ("solidWall", "墙壁", "EventIcon_Wall_Idle"),
        ("superWall", "强化墙", "EventIcon_SuperWall_Idle"),
        ("fence", "围栏", "EventIcon_Fence_Horizontal"),
        ("rock", "岩石", "EventIcon_Rock1Energy0_Hard1_Idle"),
        ("fall", "坠落点", "EventIcon_CollapseFloor_Broken_01"),
    ] {
        if id != "fall" && !arr(&lib["sheets"]).iter().any(|s| s[0] == key) {
            continue;
        }
        let base = if id == "fall" { "floor" } else { "wall" };
        let mut c = tile(lib, base)["cell"].clone();
        if id == "fall" {
            c["route17"] = json!({"mode":"fall","pair":false})
        } else {
            c["ref"] = json!(key);
            if id != "fence" {
                c["breakable"] = json!({"item":"","cost":0,"after":"floor"})
            }
        }
        let hint = if id == "fall" {
            "踏入后落到更深的地图。在连接页选择落点。"
        } else {
            "阻挡通行，可在属性中更换样式。墙体与岩石可配置清障规则。"
        };
        let row = json!({"id":id,"label":label,"base":base,"group":"障碍与落差","art":key,"cell":c,"hint":hint,"trigger":"踏入","effect":hint});
        list(&mut lib["tiles"]).push(row.clone());
        rows.push(row);
    }
    lib["terrain"] = V::Array(rows)
}
impl Maker {
    pub fn depth_ui(&mut self, ui: &mut Ui) {
        let mut n = depth(&self.d, self.z);
        ui.horizontal(|ui| {
            ui.label("地图深度");
            if ui
                .add(DragValue::new(&mut n).range(-99..=99))
                .on_hover_text("数值越大，楼层越低。相同深度表示同层。")
                .changed()
            {
                let mut levels: Vec<_> = (0..maps(&self.d)).map(|i| depth(&self.d, i)).collect();
                levels[self.z] = n;
                self.d["mk17"]["depths"] = json!(levels);
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(local_pack)]
#[test]
    fn demo_reaches_exit() {
        let lib = load_library();
        let d = scenes::build(
            &lib,
            &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/fall.scene.json"))).unwrap(),
        )
        .unwrap();
        let mut p = Play::new(&d).unwrap();
        for i in 20..=25 {
            p.step(i, i as f64, &lib);
            if i == 22 {
                assert_eq!((p.z, p.pos), (1, 22))
            }
        }
        assert!(p.ended);
    }
    #[test]
    fn one_way_drop() {
        let lib = load_library();
        let spec = json!({"maps":[{"depth":-1,"rows":["#####","S..##","#####"]},{"depth":2,"rows":["#####","##..E","#####"]}],"links":[{"mode":"fall","from":[1,2,2],"to":[2,3,2]}]});
        let mut d = scenes::build(&lib, &spec).unwrap();
        scenes::check(&lib, &d).unwrap();
        let mut p = Play::new(&d).unwrap();
        p.step(6, 1., &lib);
        assert_eq!((p.z, p.pos), (1, 7));
        assert_eq!(p.effect.0, "EventState_CollapseFloor_01");
        assert!(layer(&d, 1)[7]["route17"].is_null());
        p.step(8, 2., &lib);
        p.step(7, 3., &lib);
        assert_eq!((p.z, p.pos), (1, 7));
        for bad in [
            json!({"t":"wall"}),
            json!({"t":"floor","box":true}),
            json!({"t":"floor","route17":{}}),
        ] {
            let mut v = d.clone();
            layer_mut(&mut v, 1)[7] = bad;
            assert!(scenes::check(&lib, &v).is_err());
        }
        d["mk17"]["depths"] = json!([0, 0]);
        assert!(scenes::check(&lib, &d).is_err());
        let mut p = Play::new(&d).unwrap();
        p.step(6, 1., &lib);
        assert_eq!((p.z, p.pos), (0, 5));
    }
    #[test]
    fn inactive_expansion_and_solid_wall() {
        let mut lib = load_library();
        extend(&mut lib);
        let d = resized(&lib["maps"][0], &lib, 12, 7, false);
        for z in 0..maps(&d) {
            assert_eq!(layer(&d, z)[83]["t"], "blank");
        }
        for row in arr(&lib["terrain"]) {
            if row["id"] == "fall" {
                continue;
            }
            let mut p = Play::new(&d).unwrap();
            let old = p.pos;
            layer_mut(&mut p.d, p.z)[old + 1] = row["cell"].clone();
            p.step(old + 1, 0., &lib);
            assert_eq!(p.pos, old);
        }
    }
}

impl Maker {
    pub fn obstacle_editor(&mut self, ui: &mut Ui) {
        let c = &layer(&self.d, self.z)[self.sel];
        let kind = play::obstacle_kind(c);
        if kind.is_none() && c["breakable"].is_null() {
            return;
        }
        let mut rule = c["breakable"].clone();
        let mut enabled = rule.is_object();
        cast::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let dig = kind == Some("dig");
            if ui
                .checkbox(&mut enabled, if dig { "允许挖掘" } else { "允许破坏" })
                .changed()
            {
                rule = if enabled {
                    json!({"item":"","cost":0,"after":"floor"})
                } else {
                    V::Null
                }
            }
            if !enabled {
                return;
            }
            if kind.is_none() {
                ui.colored_label(GOLD, "请恢复墙壁或岩石图集，或关闭破坏功能");
                return;
            }
            let mut id = st(&rule["item"]).to_owned();
            ComboBox::from_label("所需道具")
                .selected_text(play::tool_name(&self.d, &id).unwrap_or("道具已缺失"))
                .show_ui(ui, |ui| {
                    for k in ["", "keys", "money", "chips", "stars"] {
                        ui.selectable_value(
                            &mut id,
                            k.into(),
                            play::tool_name(&self.d, k).unwrap(),
                        );
                    }
                    for row in arr(&self.d["mk17"]["db"])
                        .iter()
                        .filter(|r| r["kind"] == "item")
                    {
                        ui.selectable_value(
                            &mut id,
                            st(&row["id"]).into(),
                            format!("{} · {}", st(&row["name"]), st(&row["id"])),
                        );
                    }
                });
            if rule["item"] != id {
                rule["cost"] = json!(if id.is_empty() { 0 } else { 1 });
                rule["item"] = json!(id);
            }
            let timed = pickup_row(&self.d, &id).is_some_and(play::timed);
            let mut bombable = rule["bombable"].as_bool().unwrap_or(id.is_empty());
            if ui
                .checkbox(
                    &mut bombable,
                    if timed {
                        "也允许其他炸弹破坏"
                    } else {
                        "允许炸弹破坏"
                    },
                )
                .changed()
            {
                rule["bombable"] = json!(bombable)
            }
            if timed {
                muted(
                    ui,
                    "放置时消耗 1 个，爆炸不重复扣除。仅匹配的炸弹生效，勾选后允许其他炸弹。",
                );
            } else if !id.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("消耗数量");
                    let mut n = num(&rule["cost"]);
                    if ui.add(DragValue::new(&mut n).range(0..=999999)).changed() {
                        rule["cost"] = json!(n)
                    }
                    muted(ui, "0 仅检查持有");
                });
            } else {
                muted(ui, "自定义工具可在「数据」中新增道具");
            }
            let mut after = st(&rule["after"]).to_owned();
            ComboBox::from_label(if dig {
                "挖掘后变为"
            } else {
                "破坏后变为"
            })
            .selected_text(st(&tile(&self.lib, &after)["label"]))
            .show_ui(ui, |ui| {
                for row in arr(&self.lib["tiles"])
                    .iter()
                    .filter(|v| play::result_allowed(st(&v["id"])))
                {
                    ui.selectable_value(
                        &mut after,
                        st(&row["id"]).into(),
                        if row["id"] == "blank" {
                            "未激活格"
                        } else {
                            st(&row["label"])
                        },
                    );
                }
            });
            if rule["after"] != after {
                rule["after"] = json!(after);
                rule.as_object_mut().unwrap().remove("amount");
            }
            if matches!(
                after.as_str(),
                "coin"
                    | "key"
                    | "diny"
                    | "heal"
                    | "trap"
                    | "chest"
                    | "stress"
                    | "battle"
                    | "shop"
                    | "supply"
                    | "purify"
                    | "slot"
                    | "upgrade"
                    | "beacon"
            ) {
                let mut n = rule["amount"]
                    .as_i64()
                    .unwrap_or(num(&tile(&self.lib, &after)["cell"]["amount"]));
                ui.horizontal(|ui| {
                    ui.label("结果格数量");
                    if ui.add(DragValue::new(&mut n).range(0..=999)).changed() {
                        rule["amount"] = json!(n)
                    }
                });
            }
            muted(
                ui,
                if dig {
                    "音效 · 开始挖掘 / 岩石碎裂"
                } else if kind == Some("breakHard") {
                    "音效 · 破坏强化墙"
                } else {
                    "音效 · 破坏墙壁"
                },
            );
        });
        if rule != c["breakable"] {
            let c = &mut layer_mut(&mut self.d, self.z)[self.sel];
            if enabled {
                c["breakable"] = rule
            } else {
                c.as_object_mut().unwrap().remove("breakable");
            }
        }
    }
}
#[cfg(test)]
mod clearance_tests {
    use super::*;
    #[cfg(local_pack)]
#[test]
    fn clear_and_rewind() {
        let lib = load_library();
        let d = scenes::build(
            &lib,
            &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/quarry.scene.json"))).unwrap(),
        )
        .unwrap();
        let mut p = Play::new(&d).unwrap();
        let i = p.pos + 1;
        let old = p.pos;
        p.step(i, 1., &lib);
        let opts = p.prompt.as_ref().unwrap()["options"].clone();
        assert_eq!(p.obstacle_at(), Some(i));
        assert!(p.enabled(&opts[0]));
        p.choose(&opts[1], 1.1);
        assert_eq!(p.get("d1"), 1);
        assert_eq!(layer(&p.d, 0)[i]["t"], "wall");
        p.step(i, 2., &lib);
        p.choose(&opts[0], 2.1);
        assert_eq!(p.get("d1"), 0);
        assert_eq!(p.pos, old);
        assert_eq!(layer(&p.d, 0)[i]["t"], "floor");
        assert_eq!(p.effect.0, "EventIcon_SuperWall_Boom");
        assert!(p.sounds.contains(&indexed_sound("breakHard").to_owned()));
        p.choose(&opts[0], 2.2);
        assert_eq!(p.get("d1"), 0);
        let snap = p.snapshot(&d);
        p.rewind().unwrap();
        assert_eq!(p.get("d1"), 1);
        assert_eq!(layer(&p.d, 0)[i]["t"], "wall");
        let mut p = Play::restore(&d, &snap).unwrap();
        p.step(i, 3., &lib);
        p.step(i + 1, 4., &lib);
        let opt = p.prompt.as_ref().unwrap()["options"][0].clone();
        p.choose(&opt, 4.2);
        assert_eq!(p.get("d2"), 1);
        assert_eq!(layer(&p.d, 0)[i + 1]["t"], "coin");
        assert_eq!(p.effect.0, "EventState_Rock1Energy0_Hard1_DigBasis");
        p.step(i + 1, 5., &lib);
        assert_eq!(p.get("money"), 5);
        let mut p = Play::new(&d).unwrap();
        p.stats.insert("d1".into(), 0);
        p.step(i, 1., &lib);
        assert!(!p.enabled(&opts[0]));
        p.choose(&opts[0], 2.);
        assert_eq!(layer(&p.d, 0)[i]["t"], "wall");
        let mut bad = d.clone();
        layer_mut(&mut bad, 0)[i]["breakable"]["item"] = json!("missing");
        assert!(scenes::check(&lib, &bad).is_err());
    }
    #[test]
    #[cfg(local_pack)]
    fn dig_sheet_coverage() {
        let lib = load_library();
        let mut count = 0;
        for a in arr(&lib["sheets"]) {
            let c = json!({"t":"wall","ref":a[0],"breakable":{"after":"floor","cost":0,"item":""}});
            if play::obstacle_kind(&c) != Some("dig") {
                continue;
            }
            let p = play::obstacle_prompt(&lib, &V::Null, &c, 1).unwrap();
            assert!(arr(&lib["sheets"]).iter().any(
                |s| s[0] == p["options"][0]["clip"] && Path::new("..").join(st(&s[1])).exists()
            ));
            count += 1;
        }
        assert!(count >= 13);
    }
}
