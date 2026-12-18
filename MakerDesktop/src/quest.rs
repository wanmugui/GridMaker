// Shared by the desktop runtime and GridScene.
pub fn roster(d: &V) -> Vec<V> {
    if let Some(rows) = d["quest"]["actors"].as_array() {
        return rows.clone();
    }
    let mut rows = vec![];
    for z in 0..maps(d) {
        for c in arr(layer(d, z)) {
            let ev = &c["event16"];
            if arr(&ev["options"]).iter().any(|o| o["type"] == "交友") {
                let id = st(&ev["id"]);
                if !rows.iter().any(|a: &V| a["id"] == id) {
                    let entry = scenes::entry(id);
                    static VERIFIED: std::sync::OnceLock<std::collections::HashSet<&str>> =
                        std::sync::OnceLock::new();
                    let tasks = VERIFIED.get_or_init(|| {
                        arr(&scenes::catalog()["events"])
                            .iter()
                            .filter(|a| !st(&a["friendKey"]).is_empty())
                            .map(|a| st(&a["task"]))
                            .collect()
                    });
                    let counted =
                        !tasks.contains(st(&entry["task"])) || !st(&entry["friendKey"]).is_empty();
                    rows.push(json!({"id":id,"name":ev["name"],"count":counted}))
                }
            }
        }
    }
    rows
}
pub fn fields(d: &V) -> V {
    let mut db = arr(&d["mk17"]["db"]).to_vec();
    for a in roster(d) {
        for (prefix, label) in [("friend", "好友"), ("actor", "关系"), ("support", "已支援")]
        {
            db.push(json!({"id":format!("{prefix}:{}",st(&a["id"])),"name":format!("{} · {label}",st(&a["name"])),"kind":"readonly"}));
        }
    }
    V::Array(db)
}
pub fn valid_key(d: &V, k: &str, write: bool) -> bool {
    matches!(
        k,
        "money"
            | "hp"
            | "keys"
            | "chips"
            | "stars"
            | "self"
            | "attack"
            | "defense"
            | "max"
            | "points"
    ) || arr(&d["mk17"]["db"]).iter().any(|a| a["id"] == k)
        || !write
            && (matches!(
                k,
                "friends" | "steps" | "visits" | "wins" | "xp" | "level" | "supporters"
            ) || k.split_once(':').is_some_and(|(p, id)| {
                matches!(p, "actor" | "friend" | "support")
                    && !id.is_empty()
                    && (roster(d).iter().any(|a| a["id"] == id)
                        || !d["quest"]["actors"].is_array()
                            && !st(&scenes::entry(id)["friendKey"]).is_empty())
            }))
}
fn actor<'a>(d: &'a V, id: &str) -> &'a V {
    arr(&d["quest"]["actors"])
        .iter()
        .find(|a| a["id"] == id || arr(&a["aliases"]).iter().any(|x| x == id))
        .unwrap_or(&V::Null)
}
fn relation(d: &V, s: &mut Stats, id: &str, state: i64) {
    let a = actor(d, id);
    if a.is_null() {
        return;
    }
    let id = st(&a["id"]);
    s.insert(format!("actor:{id}"), state);
    s.insert(format!("friend:{id}"), (state == 2) as i64);
    let count = arr(&d["quest"]["actors"])
        .iter()
        .filter(|a| a["count"] != false && val(s, &format!("friend:{}", st(&a["id"])), 0, 0) == 1)
        .count();
    s.insert("friends".into(), count as i64);
}
impl Play {
    fn who<'a>(&'a self, o: &'a V) -> &'a str {
        if !st(&o["actor"]).is_empty() {
            st(&o["actor"])
        } else {
            st(&layer(&self.d, self.z)[self.pos]["event16"]["id"])
        }
    }
    pub fn objectives(&self) -> Vec<(String, bool)> {
        arr(&self.d["quest"]["goals"])
            .iter()
            .map(|g| {
                (
                    st(&g["name"]).into(),
                    matches(&self.stats, &g["when"], self.z, self.pos),
                )
            })
            .collect()
    }
    fn finish_id(&self) -> Option<String> {
        if arr(&self.d["quest"]["goals"])
            .iter()
            .any(|g| g["optional"] != true && !matches(&self.stats, &g["when"], self.z, self.pos))
        {
            return None;
        }
        let endings = arr(&self.d["quest"]["endings"]);
        if endings.is_empty() {
            return Some("exit".into());
        }
        endings
            .iter()
            .find(|e| matches(&self.stats, &e["when"], self.z, self.pos))
            .map(|e| st(&e["id"]).into())
    }
    fn common(&self, o: &V) -> &V {
        arr(&self.d["quest"]["common"])
            .iter()
            .find(|a| a["id"] == o["common"])
            .unwrap_or(&V::Null)
    }
    fn battle(&self, o: &V, s: &mut Stats) -> bool {
        let b = &o["enemy"];
        if !b.is_object() {
            return true;
        }
        let attack = val(s, "attack", 0, 0)
            .saturating_sub(num(&b["defense"]))
            .max(1);
        let turns = 1 + (num(&b["hp"]).max(1) - 1) / attack;
        let hit = num(&b["attack"])
            .saturating_sub(val(s, "defense", 0, 0))
            .max(0);
        let damage = if num(&b["limit"]) > 0 && turns > num(&b["limit"]) {
            i64::MAX
        } else {
            hit.saturating_mul(turns - 1)
        };
        s.insert("turns".into(), turns);
        change(&self.d, s, "hp", "sub", damage, self.z, self.pos);
        if val(s, "hp", 0, 0) == 0 {
            return false;
        }
        let old = val(s, "level", 0, 0);
        change(
            &self.d,
            s,
            "xp",
            "add",
            num(&b["xp"]).max(0),
            self.z,
            self.pos,
        );
        let level = 1 + val(s, "xp", 0, 0) / num(&self.d["quest"]["levelXp"]).max(1);
        s.insert("level".into(), level);
        change(
            &self.d,
            s,
            "points",
            "add",
            (level - old).max(0),
            self.z,
            self.pos,
        );
        change(&self.d, s, "wins", "add", 1, self.z, self.pos);
        true
    }
    fn terrain(&mut self, o: &V) {
        for row in arr(&o["terrain"]) {
            let z = ix(&row["z"]).wrapping_sub(1);
            let x = ix(&row["x"]);
            let y = ix(&row["y"]);
            let w = ix(&self.d["w"]);
            if z >= maps(&self.d) || x == 0 || y == 0 || x > w || y > ix(&self.d["h"]) {
                continue;
            }
            let i = (y - 1) * w + x - 1;
            let c = &mut layer_mut(&mut self.d, z)[i];
            if matches!(st(&c["t"]), "wall" | "floor")
                && !(self.z == z && self.pos == i)
                && !c["route17"].is_object()
            {
                c["t"] = json!(if row["wall"] == true { "wall" } else { "floor" });
            }
        }
    }
    fn remember(&mut self) {
        let images = self.d["images"].take();
        let snapshot = serde_json::to_value(&*self).unwrap();
        self.d["images"] = images;
        if self.history.len() >= 24 {
            self.history.remove(0);
        }
        self.history.push(snapshot)
    }
    pub fn rewind(&mut self) -> Result<(), String> {
        let mut p: Self = serde_json::from_value(self.history.pop().ok_or("已到回溯起点")?)
            .map_err(|e| e.to_string())?;
        p.history = std::mem::take(&mut self.history);
        p.d["images"] = self.d["images"].take();
        p.sounds.clear();
        p.effect = Default::default();
        p.held_item.clear();
        *self = p;
        Ok(())
    }
    pub fn snapshot(&self, src: &V) -> V {
        json!({"version":1,"project":src,"state":self})
    }
    pub fn restore(src: &V, data: &V) -> Result<Self, String> {
        if data["version"] != 1 || data["project"] != *src {
            return Err("快照版本或工程不一致".into());
        }
        let mut p: Self =
            serde_json::from_value(data["state"].clone()).map_err(|e| e.to_string())?;
        validate(&p.d)?;
        if p.z >= maps(&p.d)
            || p.pos >= arr(layer(&p.d, p.z)).len()
            || p.d["w"] != src["w"]
            || p.d["h"] != src["h"]
            || maps(&p.d) != maps(src)
            || p.get("max") < 1
        {
            return Err("快照位置或属性无效".into());
        }
        p.sounds.clear();
        p.effect = Default::default();
        p.held_item.clear();
        Ok(p)
    }
}
pub fn validate_rules(d: &V) -> Result<(), String> {
    let q = &d["quest"];
    if !q.is_null() && !q.is_object() {
        return Err("任务配置需要对象".into());
    }
    let check = |r: &V, write: bool| -> Result<(), String> {
        let k = st(&r["key"]);
        if !valid_key(d, k, write) {
            return Err(format!("未知变量或只读字段 {k}"));
        }
        let op = st(&r["op"]);
        if !(if write {
            matches!(
                op,
                "set" | "add" | "sub" | "flip" | "wear" | "takeoff" | "obtain"
            )
        } else {
            matches!(op, "eq" | "ne" | "lt" | "le" | "gt" | "ge")
        }) {
            return Err(format!("无效操作 {op}"));
        }
        Ok(())
    };
    for group in ["actors", "common", "goals", "endings"] {
        if !q[group].is_null() && !q[group].is_array() {
            return Err(format!("{group} 必须为列表"));
        }
        let mut ids = std::collections::HashSet::new();
        for row in arr(&q[group]) {
            for id in std::iter::once(&row["id"]).chain(arr(&row["aliases"])) {
                if st(id).trim().is_empty() || !ids.insert(st(id)) {
                    return Err(format!("{group} 编号为空或重复 {id}"));
                }
            }
            for r in arr(&row["when"]) {
                if matches!(st(&r["key"]), "self" | "visits") && group != "common" {
                    return Err("全局目标不能使用格子局部变量".into());
                }
                check(r, false)?
            }
            for r in arr(&row["do"]) {
                check(r, true)?
            }
        }
    }
    for z in 0..maps(d) {
        for c in arr(layer(d, z)) {
            for page in arr(&c["pages17"])
                .iter()
                .chain(std::iter::once(&c["event16"]))
            {
                for r in arr(&page["when"]) {
                    check(r, false)?
                }
                for o in arr(&page["options"]) {
                    for r in arr(&o["branch"]) {
                        check(r, false)?
                    }
                    for r in arr(&o["when"]) {
                        check(r, false)?
                    }
                    for r in arr(&o["do"]) {
                        check(r, true)?
                    }
                    if !st(&o["common"]).is_empty()
                        && !arr(&q["common"]).iter().any(|a| a["id"] == o["common"])
                    {
                        return Err(format!("未知公共事件 {}", o["common"]));
                    }
                    if !st(&o["actor"]).is_empty()
                        && !roster(d).iter().any(|a| {
                            a["id"] == o["actor"] || arr(&a["aliases"]).contains(&o["actor"])
                        })
                    {
                        return Err(format!("未知角色 {}", o["actor"]));
                    }
                    if (o["type"] == "交友" || o["relation"].is_i64())
                        && st(&o["actor"]).is_empty()
                        && (page["id"].is_number()
                            || q["actors"].is_array() && actor(d, st(&page["id"])).is_null())
                    {
                        return Err(format!("请给选项绑定角色 {}", o["label"]));
                    }
                    if o["relation"].is_i64() && !(0..=4).contains(&num(&o["relation"])) {
                        return Err("无效关系状态".into());
                    }
                    if o["enemy"].is_object() && num(&o["enemy"]["hp"]) < 1 {
                        return Err("敌方体力无效".into());
                    }
                    for r in arr(&o["terrain"]) {
                        let (m, x, y) = (ix(&r["z"]), ix(&r["x"]), ix(&r["y"]));
                        let w = ix(&d["w"]);
                        if m == 0 || m > maps(d) || x == 0 || x > w || y == 0 || y > ix(&d["h"]) {
                            return Err(format!("地形坐标越界 {r}"));
                        }
                        let target = &layer(d, m - 1)[(y - 1) * w + x - 1];
                        if !matches!(st(&target["t"]), "wall" | "floor")
                            || target["route17"].is_object()
                        {
                            return Err(format!("地形效果只允许普通墙或地板 {r}"));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
