use super::*;
pub fn visual(d: &V, z: usize, c: &V, a: &V, i: usize, time: f64) -> (String, Rect, String) {
    let t = st(&c["t"]);
    let w = ix(&d["w"]);
    let h = ix(&d["h"]);
    let x = i % w;
    let y = i / w;
    let mut art = c["skin"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(st(&c["ref"]))
        .to_owned();
    if art.is_empty() {
        art = st(&a["art"]).into()
    }
    if let Some(id) = c["img"].as_u64() {
        art = format!("img{id}")
    }
    let bg = st(&c["bg"]);
    let mut crop = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    if !bg.is_empty()
        && matches!(t, "floor" | "blank" | "wall")
        && !(c["boardId"].is_string() && !art.is_empty())
        && !(t == "wall" && !art.is_empty())
    {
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
    if t == "customPickup" {
        if let Some(row) = pickup_row(d, st(&c["itemId"])) {
            art = pickup_key(c, row);
            if st(&c["name"]).is_empty() {
                label = format!("{} ×{}", st(&row["name"]), num(&c["amount"]).clamp(1, 999));
            }
            if art.starts_with("ActivePropsSkill") {
                crop = Rect::from_center_size(pos2(0.5, 0.5), vec2(2., 1.));
            }
        }
    }
    if c["route17"].is_object() {
        let route = &c["route17"];
        art = if route["mode"] == "fall" {
            "EventIcon_CollapseFloor_Broken_01"
        } else if route["mode"] == "portal" {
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
        label = if route["mode"] == "fall" {
            if route["z"].is_u64() {
                format!("↓ {}", map_name(d, ix(&route["z"])))
            } else {
                "待设落点".into()
            }
        } else {
            format!("→ {}", map_name(d, ix(&route["z"])))
        };
        crop = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
    }

    if t == "floor" && c["connected"] == true && w > 0 {
        let open = |j: usize| !matches!(st(&layer(d, z)[j]["t"]), "blank" | "wall" | "");
        let mask = (x > 0 && open(i - 1)) as usize
            + 2 * (x + 1 < w && open(i + 1)) as usize
            + 4 * (y > 0 && open(i - w)) as usize
            + 8 * (y + 1 < h && open(i + w)) as usize;
        let suffix = [
            "Single", "L", "R", "RL", "T", "TL", "TR", "TRL", "D", "DL", "DR", "DRL", "TD", "LTD",
            "RTD", "FullLink",
        ][mask];
        art = format!("EventIcon_Path_{suffix}");
    }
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
    (art, crop, label)
}

fn rules(d: &V, rows: &V) -> String {
    arr(rows)
        .iter()
        .map(|r| {
            let k = st(&r["key"]);
            let name = arr(&d["mk17"]["db"])
                .iter()
                .find(|e| e["id"] == k)
                .map(|e| st(&e["name"]))
                .unwrap_or(match k {
                    "hp" => "体力",
                    "money" => "金币",
                    "keys" => "钥匙",
                    "self" => "独立开关",
                    "chips" => "晶片",
                    "visits" => "互动次数",
                    "steps" => "步数",
                    _ => k,
                });
            let op = match st(&r["op"]) {
                "eq" => "=",
                "ne" => "≠",
                "ge" => "≥",
                "le" => "≤",
                "gt" => ">",
                "lt" => "<",
                "set" => "设为",
                "add" => "+",
                "sub" => "-",
                "flip" => return format!("切换{name}"),
                "wear" => return format!("装备{name}"),
                "takeoff" => return format!("卸下{name}"),
                "obtain" => return format!("获得{name}"),
                v => v,
            };
            let mut text = format!("{name} {op} {}", num(&r["n"]));
            let source = st(&r["source"]);
            if !source.is_empty() {
                let key = arr(&d["mk17"]["db"])
                    .iter()
                    .find(|e| e["id"] == source)
                    .map(|e| st(&e["name"]))
                    .unwrap_or(source);
                text.push_str(&format!(
                    " + {key} × {} ÷ {}",
                    r["factorKey"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| r["factor"].as_i64().unwrap_or(1).to_string()),
                    num(&r["divisor"]).max(1)
                ));
            }
            text
        })
        .collect::<Vec<_>>()
        .join("，")
}
fn prompt(lib: &V, d: &V, c: &V, page: usize) -> V {
    if c["breakable"].is_object() {
        return play::obstacle_prompt(lib, d, c, 0).unwrap_or_default();
    }
    if c["pages17"].is_array() {
        return c["pages17"][page].clone();
    }
    if c["event16"].is_object() {
        return Play::template_prompt(d, c);
    }
    if matches!(
        st(&c["t"]),
        "talk" | "choice" | "normal" | "shop" | "erosionCrystal"
    ) {
        return Play::simple_prompt(c);
    }
    Play::special_prompt(c, lib, 2).unwrap_or(V::Null)
}
fn options(ui: &mut Ui, d: &V, p: &V) {
    for (i, o) in arr(&p["options"]).iter().enumerate() {
        ui.separator();
        ui.colored_label(MINT, format!("{:02}    {}", i + 1, st(&o["label"])));
        let mut changes = vec![];
        for (k, name) in [("hp", "体力"), ("coins", "金币")] {
            let n = num(&o[k]);
            if n != 0 {
                changes.push(format!("{name} {n:+}"))
            }
        }
        if !arr(&o["when"]).is_empty() {
            muted(ui, format!("可选条件   {}", rules(d, &o["when"])))
        }
        if !arr(&o["do"]).is_empty() {
            changes.push(rules(d, &o["do"]))
        }
        if !changes.is_empty() {
            ui.label(changes.join("  ·  "));
        }
        if !arr(&o["branch"]).is_empty() {
            muted(ui, format!("执行后判断   {}", rules(d, &o["branch"])))
        }
        if let Some(rate) = o["chancePercent"].as_i64() {
            muted(ui, format!("条件成立后成功率   {rate}%"));
        }
        for (flag, msg, label) in [("yes", "result", "满足"), ("no", "otherwise", "否则")] {
            let mut line = st(&o[msg]).to_owned();
            if num(&o[flag]) > 0 {
                line.push_str(&format!(" → 事件页 {}", num(&o[flag])))
            }
            if !line.is_empty() {
                if o["chancePercent"].is_i64() || !arr(&o["branch"]).is_empty() {
                    line = format!("{label}   {line}")
                }
                ui.label(line);
            }
        }
        if !st(&o["next"]).is_empty() {
            muted(ui, format!("后续事件   {}", st(&o["next"])))
        }
    }
}
impl Maker {
    pub fn event_details(&mut self, ui: &mut Ui) {
        let d = &self.d;
        let lib = &self.lib;
        let c = &layer(d, self.z)[self.sel];
        let t = st(&c["t"]);
        let def = tile(lib, t);
        let w = ix(&d["w"]);
        let pages = arr(&c["pages17"]);
        let route = &c["route17"];
        let id = c["event16"]["id"].as_str().unwrap_or(t);
        let info = scenes::entry(id);
        let time = ui.input(|i| i.time);
        let (map, crop, _) = visual(d, self.z, c, def, self.sel, time);
        let header = if t == "wall" {
            match st(&c["ref"]) {
                "EventIcon_Wall_Idle" => "墙壁",
                "EventIcon_SuperWall_Idle" => "强化墙",
                k if k.starts_with("EventIcon_Fence_") => "围栏",
                k if k.starts_with("EventIcon_Rock") => "岩石",
                "" => "未激活障碍",
                _ => "自定义障碍",
            }
        } else if t == "blank" {
            "未激活格"
        } else if route["mode"] == "fall" {
            "坠落点"
        } else if route.is_object() {
            "地图连接"
        } else if !pages.is_empty() {
            "多页事件"
        } else if c["event16"].is_object() {
            "任务事件"
        } else {
            st(&def["label"])
        };
        ui.horizontal(|ui| {
            title(ui, header);
            muted(
                ui,
                format!("X {}   Y {}", self.sel % w + 1, self.sel / w + 1),
            );
            if ui
                .small_button(if route.is_object() {
                    "编辑连接"
                } else {
                    "编辑事件"
                })
                .clicked()
            {
                self.tab = if route.is_object() { 3 } else { 1 }
            }
        });
        if !pages.is_empty() {
            self.page = self.page.min(pages.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for (j, p) in pages.iter().enumerate() {
                    ui.selectable_value(&mut self.page, j, format!("页 {}", num(&p["id"])));
                }
            });
        }
        let p = prompt(lib, d, c, self.page);
        let trigger = match st(&p["trigger"]) {
            _ if p["obstacleAt"].is_u64() => "相邻尝试进入",
            "action" => "主动互动",
            "jump" => "仅分支跳转",
            "touch" => "踏入触发",
            _ if route.is_object() => "踏入换图",
            _ => st(&info["trigger"]),
        };
        let mut clips = vec![];
        let mut add = |label: String, k: &str| {
            if !k.is_empty() && k != "none" && !clips.iter().any(|(_, v): &(String, String)| v == k)
            {
                clips.push((label, k.to_owned()))
            }
        };
        add("地图".into(), &map);
        if route["mode"] == "fall" {
            add("坠落".into(), "EventState_CollapseFloor_01")
        }
        add("事件页".into(), st(&p["ref"]));
        add("对话".into(), st(&p["speak"]));
        let arrival = st(&c["arrivalClip"]);
        if !st(&p["enter"]).is_empty() {
            add("入场".into(), st(&p["enter"]))
        } else if !arrival.is_empty() && arrival_allowed(lib, t, arrival) {
            add("踩入".into(), arrival)
        } else if !arr(&p["options"])
            .iter()
            .any(|o| !st(&o["clip"]).is_empty())
            && t != "talk"
            && pages.is_empty()
            && !route.is_object()
            && !c["event16"].is_object()
        {
            add("演出".into(), st(&def["clip"]))
        }
        for (i, o) in arr(&p["options"]).iter().enumerate() {
            add(
                if p["obstacleAt"].is_u64() {
                    st(&o["label"]).into()
                } else {
                    format!("选项 {}", i + 1)
                },
                st(&o["clip"]),
            )
        }
        add("结束".into(), st(&p["finish"]));
        cast::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let key = ui.make_persistent_id(("detail", self.z, self.sel, self.page, id, &map));
            let mut idx = ui
                .data(|data| data.get_temp::<usize>(key).unwrap_or(0))
                .min(clips.len().saturating_sub(1));
            if clips.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for (i, (label, k)) in clips.iter().enumerate() {
                        ui.selectable_value(&mut idx, i, label).on_hover_text(k);
                    }
                });
                ui.data_mut(|data| data.insert_temp(key, idx));
            }
            let name = p["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(st(&c["name"]));
            ui.horizontal_top(|ui| {
                if let Some((_, k)) = clips.get(idx) {
                    let (r, res) = ui.allocate_exact_size(vec2(110., 82.), Sense::hover());
                    ui.painter().rect_filled(r, 6., BG);
                    if ui.is_rect_visible(r) {
                        let uv = if k == &map {
                            crop
                        } else {
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
                        };
                        let timer = if k == "EventIcon_Path_Single" {
                            path_idle_time(time, self.sel)
                        } else {
                            time
                        };
                        if !self.art.show(ui.painter(), d, k, r, timer, uv) {
                            ui.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                if self.art.failed(k) {
                                    if cfg!(target_arch = "wasm32") { "读取失败，等待重试" } else { "读取失败" }
                                } else {
                                    "加载中…"
                                },
                                FontId::proportional(13.),
                                DIM,
                            );
                        }
                    }
                    res.on_hover_text(k);
                }
                ui.vertical(|ui| {
                    if !name.is_empty() {
                        ui.strong(name);
                    }
                    if !trigger.is_empty() {
                        ui.colored_label(MINT, trigger);
                    }
                    muted(ui, id);
                    if !st(&info["source"]).is_empty() {
                        muted(ui, st(&info["source"]))
                    }
                });
            });
            if route.is_object() {
                if route["mode"] == "fall" && !can_fall(d, self.z, route) {
                    ui.colored_label(GOLD, "请在连接页指定下层的空闲通路");
                    return;
                }
                ui.label(format!(
                    "{} → {}  ({}, {})",
                    if route["mode"] == "fall" {
                        "单向坠落"
                    } else if route["mode"] == "portal" {
                        "传送门"
                    } else {
                        "通路"
                    },
                    map_name(d, ix(&route["z"])),
                    ix(&route["x"]) + 1,
                    ix(&route["y"]) + 1
                ));
                return;
            }
            if !arr(&p["when"]).is_empty() {
                muted(ui, format!("生效条件   {}", rules(d, &p["when"])))
            }
            let text = p["text"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or(st(&c["text"]));
            if !text.is_empty() {
                ui.label(text);
            } else if p.is_null() {
                ui.label(st(&info["effect"]));
            } else {
                muted(ui, "尚未填写对白")
            }
            if t == "battle" && c["event16"].is_null() {
                muted(ui, "按体力大于 1 预览")
            }
            if p.is_null() {
                match t {
                    "lever" | "gate" | "plate" | "portal" | "lift" | "resetSwitch" => {
                        muted(ui, format!("频道  {}", num(&c["channel"])))
                    }
                    "coin" | "key" | "heal" | "trap" | "door" | "vault" | "chip" | "hollowStar"
                    | "stress" => muted(ui, format!("配置数量  {}", num(&c["amount"]))),
                    "exit" => muted(ui, format!("所需晶片  {}", num(&c["need"]))),
                    _ => {}
                }
            }
            if arr(&p["options"]).len() > 3 {
                ui.collapsing(
                    format!("查看 {} 个选项与结果", arr(&p["options"]).len()),
                    |ui| options(ui, d, &p),
                );
            } else {
                options(ui, d, &p)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn details_track_pages_templates_and_runtime() {
        let lib = load_library();
        let mut d = lib["maps"][0].clone();
        let c = json!({"t":"normal","pages17":[{"name":"a"},{"name":"b","trigger":"jump"}]});
        assert_eq!(prompt(&lib, &d, &c, 1)["name"], "b");
        let template = json!({"t":"normal","event16":{"key":"line","options":[{"key":"out"}]}});
        d["quest"] = json!({"texts":{"line":"hello","out":"result"}});
        let p = prompt(&lib, &d, &template, 0);
        assert_eq!(p["text"], "hello");
        assert_eq!(p["options"][0]["result"], "result");
        let mut run = Play::new(&lib["maps"][0]).unwrap();
        let battle = json!({"t":"battle","amount":5});
        let i = run.pos + 1;
        layer_mut(&mut run.d, run.z)[i] = battle.clone();
        run.step(i, 1., &lib);
        assert_eq!(
            run.prompt.unwrap()["options"],
            prompt(&lib, &d, &battle, 0)["options"]
        );
    }
}
