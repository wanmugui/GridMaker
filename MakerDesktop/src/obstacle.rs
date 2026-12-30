// Shared by the desktop editor and gridscene. The rule belongs to the obstacle,
// not to the player's current cell.
pub fn obstacle_kind(c: &V) -> Option<&'static str> {
    if c["t"] != "wall" {
        return None;
    }
    match st(&c["ref"]) {
        "EventIconBrick" | "EventIconBrick2" | "EventIcon_Wall_Idle" => Some("breakWall"),
        "EventIcon_SuperWall_Idle" => Some("breakHard"),
        s if s.starts_with("EventIcon_Rock") && s.ends_with("_Idle") => Some("dig"),
        _ => None,
    }
}
pub fn result_allowed(k: &str) -> bool {
    matches!(
        k,
        "floor"
            | "blank"
            | "coin"
            | "diny"
            | "heal"
            | "key"
            | "chip"
            | "hollowStar"
            | "chest"
            | "trap"
            | "stress"
            | "intel"
            | "note"
            | "battle"
            | "shop"
            | "supply"
            | "fragile"
            | "box"
            | "normal"
            | "talk"
            | "beacon"
            | "purify"
            | "slot"
            | "upgrade"
            | "randomEvent"
            | "erosionCrystal"
    )
}
pub fn tool_name<'a>(d: &'a V, id: &str) -> Option<&'a str> {
    match id {
        "" => Some("无需道具"),
        "keys" => Some("钥匙"),
        "money" => Some("金币"),
        "chips" => Some("晶片"),
        "stars" => Some("金色圆章"),
        _ => arr(&d["mk17"]["db"])
            .iter()
            .find(|v| v["kind"] == "item" && v["id"] == id)
            .map(|v| st(&v["name"])),
    }
}
pub fn obstacle_prompt(lib: &V, d: &V, c: &V, i: usize) -> Result<V, String> {
    let rule = &c["breakable"];
    let cue = obstacle_kind(c).ok_or("需要墙壁或岩石图集")?;
    let dig = cue == "dig";
    let verb = if dig { "挖掘" } else { "破坏" };
    let item = rule["item"].as_str().ok_or("未配置所需道具")?;
    let name = tool_name(d, item).ok_or("所需道具不存在")?;
    let cost = rule["cost"].as_u64().ok_or("道具消耗必须是非负整数")?;
    if cost > 999999 || (item.is_empty() && cost != 0) {
        return Err("道具消耗设置无效".into());
    }
    let after = st(&rule["after"]);
    let def = tile(lib, after);
    if !result_allowed(after) || !def["cell"].is_object() {
        return Err("请选择有效的破坏后格子".into());
    }
    let clip = if dig {
        let id = st(&c["ref"])
            .trim_start_matches("EventIcon_")
            .trim_end_matches("_Idle");
        format!("EventState_{id}_DigBasis")
    } else {
        "EventIcon_SuperWall_Boom".into()
    };
    let mut cell = def["cell"].clone();
    for k in ["bg", "span17", "heightMode", "liftChannel"] {
        if !c[k].is_null() {
            cell[k] = c[k].clone()
        }
    }
    if let Some(amount) = rule["amount"].as_u64() {
        if amount > 999 {
            return Err("结果数量最多为 999".into());
        }
        cell["amount"] = json!(amount)
    }
    let label = if after == "blank" {
        "未激活格"
    } else {
        st(&def["label"])
    };
    let req = if item.is_empty() {
        name.into()
    } else if cost == 0 {
        format!("需要持有{name}，不消耗")
    } else {
        format!("消耗{name} × {cost}")
    };
    let title = if !st(&c["name"]).is_empty() {
        st(&c["name"])
    } else if dig {
        "岩石"
    } else if cue == "breakHard" {
        "强化墙"
    } else {
        "墙壁"
    };
    let text = format!(
        "{}{}{}后变为「{label}」。",
        st(&c["text"]),
        if st(&c["text"]).is_empty() { "" } else { "\n" },
        verb
    );
    Ok(
        json!({"name":title,"obstacleAt":i,"replacement":cell,"ref":c["ref"],"text":format!("{text}\n{req}"),"options":[{"label":verb,"type":"清障","clip":clip,"result":format!("已{verb}，露出「{label}」。")},{"label":"暂时离开","type":"离开"}]}),
    )
}
impl Play {
    pub fn obstacle_at(&self) -> Option<usize> {
        self.prompt
            .as_ref()?
            .get("obstacleAt")?
            .as_u64()
            .map(|i| i as usize)
    }
    fn obstacle_stats(&self, i: usize, o: &V) -> Option<Stats> {
        let p = self.prompt.as_ref()?;
        if !arr(&p["options"]).contains(o) {
            return None;
        }
        let mut s = self.stats.clone();
        if o["type"] == "离开" {
            return Some(s);
        }
        let w = ix(&self.d["w"]);
        if (i % w).abs_diff(self.pos % w) + (i / w).abs_diff(self.pos / w) != 1 {
            return None;
        }
        let c = &layer(&self.d, self.z)[i];
        let rule = &c["breakable"];
        if obstacle_kind(c).is_none() || !rule.is_object() || rule["after"] != p["replacement"]["t"]
        {
            return None;
        }
        let k = st(&rule["item"]);
        let cost = num(&rule["cost"]);
        if !k.is_empty()
            && (tool_name(&self.d, k).is_none()
                || self.get(k) < cost.max(1)
                || !change(&self.d, &mut s, k, "sub", cost, self.z, self.pos))
        {
            return None;
        }
        Some(s)
    }
    fn clear_obstacle(&mut self, i: usize, o: &V, time: f64) {
        let Some(s) = self.obstacle_stats(i, o) else {
            return;
        };
        self.remember();
        let mut p = self.prompt.take().unwrap();
        self.effect = Default::default();
        if o["type"] == "离开" {
            self.cue("cancel", "");
            self.note = "已取消清障".into();
            return;
        }
        let cue = obstacle_kind(&layer(&self.d, self.z)[i]).unwrap();
        self.stats = s;
        self.record_cell(self.z,i);
        layer_mut(&mut self.d, self.z)[i] = p["replacement"].take();
        self.cue(cue, "");
        self.effect = (st(&o["clip"]).to_owned(), time);
        self.note = st(&o["result"]).into();
        self.log.push(self.note.clone());
    }
}
