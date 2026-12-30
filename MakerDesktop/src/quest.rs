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
    let mut seen = std::collections::HashSet::new();
    for z in 0..maps(d) {
        for c in arr(layer(d, z)) {
            let k = st(&c["event16"]["id"]);
            if !k.is_empty() && seen.insert(k) {
                for (p, label) in [("seenEvent", "触发"), ("doneEvent", "完成")] {
                    db.push(json!({"id":format!("{p}:{k}"),"name":format!("{label} · {} · {k}",st(&c["name"])),"kind":"readonly"}));
                }
            }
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
            | "energy"
            | "maxEnergy"
            | "points"
    ) || arr(&d["mk17"]["db"]).iter().any(|a| a["id"] == k)
        || !write
            && (matches!(
                k,
                "friends" | "steps" | "visits" | "wins" | "xp" | "level" | "supporters"
            ) || k.split_once(':').is_some_and(|(p, id)| {
                if matches!(p, "seenEvent" | "doneEvent") {
                    return !id.is_empty() && scenes::entry(id)["task"].is_string();
                }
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
    fn fight_key(&self, o: &V) -> String {
        format!(
            "combat:{}:{}:{}:{}",
            self.z,
            self.pos,
            self.prompt.as_ref().map(|p| num(&p["id"])).unwrap_or(0),
            st(&o["enemy"]["id"])
        )
    }
    #[allow(dead_code)]
    pub fn enemy_health(&self, o: &V) -> i64 {
        self.stats
            .get(&self.fight_key(o))
            .copied()
            .unwrap_or_else(|| num(&o["enemy"]["hp"]))
            .max(1)
    }
    fn battle(&self, o: &V, s: &mut Stats) -> bool {
        let b = &o["enemy"];
        if !b.is_object() {
            return true;
        }
        let attack = val(s, "attack", 0, 0)
            .saturating_sub(num(&b["defense"]))
            .max(1);
        let key = self.fight_key(o);
        let counter = format!("{key}:turn");
        let elapsed = self.get(&counter);
        let hp = self.enemy_health(o);
        let manual = b["rounds"] == true;
        let turns = if manual { 1 } else { 1 + (hp - 1) / attack };
        let total = elapsed.saturating_add(turns);
        let hit = num(&b["attack"])
            .saturating_sub(val(s, "defense", 0, 0))
            .max(0);
        let remaining = if manual {
            hp.saturating_sub(attack).max(0)
        } else {
            0
        };
        let damage = if num(&b["limit"]) > 0 && total > num(&b["limit"]) {
            i64::MAX
        } else {
            hit.saturating_mul(if remaining > 0 { 1 } else { turns - 1 })
        };
        s.insert("turns".into(), total);
        if remaining > 0 {
            s.insert(key, remaining);
            s.insert(counter, total);
        } else {
            s.remove(&key);
            s.remove(&counter);
        }
        change(&self.d, s, "hp", "sub", damage, self.z, self.pos);
        if remaining > 0 || val(s, "hp", 0, 0) == 0 {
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
            self.record_cell(z,i);
            let c = &mut layer_mut(&mut self.d, z)[i];
            if matches!(st(&c["t"]), "wall" | "floor")
                && !(self.z == z && self.pos == i)
                && !c["route17"].is_object()
            {
                c["t"] = json!(if row["wall"] == true { "wall" } else { "floor" });
            }
        }
    }
    // Runtime map changes are cell-local. Keep the pre-action value once per
    // address, including when a move and explosion touch the same tile.
    fn record_cell(&mut self,z:usize,i:usize) {
        if let Some((_,undo))=self.history.last_mut() {
            if !undo.iter().any(|(m,n,_)|(*m,*n)==(z,i)) {
                undo.push((z,i,layer(&self.d,z)[i].clone()));
            }
        }
    }
    fn remember(&mut self) {
        if self.replaying {
            return;
        }
        let document = self.d.take();
        let snapshot = serde_json::to_value(&*self).unwrap();
        self.d = document;
        if self.history.len() >= 24 {
            self.history.remove(0);
        }
        self.history.push((snapshot,Vec::new()))
    }
    pub fn rewind(&mut self) -> Result<(), String> {
        let (state,undo)=self.history.pop().ok_or("已到回溯起点")?;
        let mut p: Self = serde_json::from_value(state)
            .map_err(|e| e.to_string())?;
        p.history = std::mem::take(&mut self.history);
        p.d = self.d.take();
        for (z,i,old) in undo {layer_mut(&mut p.d,z)[i]=old;}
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
        let old=&data["project"];
        let migrate=old!=src;
        if data["version"] != 1 || (migrate && crate::project::upgrade_snapshot_source(old)? != *src) {
            return Err("快照版本或工程不一致".into());
        }
        let mut p: Self =
            serde_json::from_value(data["state"].clone()).map_err(|e| e.to_string())?;
        if migrate {
            // Move the old pocket as a unit, including opened chest and destroyed walls.
            if layer(old,0)[485]["name"]=="补给箱" && layer(src,0)[439]["name"]=="补给箱" {
                for (from,to) in [(485usize,439usize),(486,440),(488,442)] {
                    let mut tile=layer(&p.d,0)[from].clone();
                    if tile==layer(old,0)[from] {tile=layer(src,0)[to].clone();}
                    layer_mut(&mut p.d,0)[to]=tile;
                    if p.z==0 && p.pos==from {p.pos=to;}
                    for b in &mut p.bombs {if b.z==0 && b.at==from {b.at=to;}}
                }
                for i in [485usize,486,488,489] {layer_mut(&mut p.d,0)[i]=layer(src,0)[i].clone();}
                if p.z==0 && p.pos==489 {p.pos=535;}
                for b in &mut p.bombs {if b.z==0 && b.at==489 {b.at=535;}}
            }
            if layer(old,0)[395]["name"]=="预言家" && layer(src,0)[349]["name"]=="预言家" {
                let remap=crate::project::opening_index;
                let prev=layer(&p.d,0).clone();
                if p.z==0 {
                    if let Some(active)=p.prompt.as_ref(){
                        if let Some(k)=arr(&prev[p.pos]["pages17"]).iter().position(|v|v==active || p.dialogue(v.clone())==*active){
                            p.prompt=Some(p.dialogue(layer(src,0)[remap(p.pos)]["pages17"][k].clone()));
                        }
                    }
                    p.pos=remap(p.pos);
                }
                for b in &mut p.bombs {if b.z==0 {b.at=remap(b.at);}}
                for i in 0..arr(&prev).len(){
                    let j=remap(i);
                    if j!=i { layer_mut(&mut p.d,0)[j]=if prev[i]==layer(old,0)[i] {layer(src,0)[j].clone()} else {prev[i].clone()}; }
                }
                for i in 386..=399 {layer_mut(&mut p.d,0)[i]=layer(src,0)[i].clone();}
            }
            // Patch only unchanged event tables; keep collected tiles and runtime edits.
            for z in 0..maps(src) {
                for (i,c) in arr(layer(src,z)).iter().enumerate() {
                    let before=&layer(old,z)[i]["pages17"];
                    if before==&c["pages17"] || &layer(&p.d,z)[i]["pages17"]!=before {continue}
                    if p.z==z && p.pos==i {
                        if let Some(active)=p.prompt.as_ref() {
                            if let Some(k)=arr(before).iter().position(|v|v==active || p.dialogue(v.clone())==*active) {
                                p.prompt=Some(p.dialogue(c["pages17"][k].clone()));
                            }
                        }
                    }
                    layer_mut(&mut p.d,z)[i]["pages17"]=c["pages17"].clone();
                }
            }
            for field in ["goals", "endings"] {
                if p.d["quest"][field]==old["quest"][field] && old["quest"][field]!=src["quest"][field] {
                    p.d["quest"][field]=src["quest"][field].clone();
                }
            }
            if p.d["mk17"]["db"]==old["mk17"]["db"] {p.d["mk17"]["db"]=src["mk17"]["db"].clone();}
        }
        validate(&p.d)?;
        p.stats.entry("maxEnergy".into()).or_insert(100);
        p.stats.entry("energy".into()).or_insert(0);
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
    if !q["texts"].is_null()
        && !q["texts"]
            .as_object()
            .is_some_and(|m| m.values().all(V::is_string))
    {
        return Err("对白表必须是文本键到正文的映射".into());
    }
    let check = |r: &V, write: bool| -> Result<(), String> {
        let k = st(&r["key"]);
        let source = st(&r["source"]);
        if !source.is_empty() && !valid_key(d, source, false) {
            return Err(format!("未知来源变量 {source}"));
        }
        let factor = st(&r["factorKey"]);
        if !factor.is_empty() && !valid_key(d, factor, false) {
            return Err(format!("未知倍率变量 {factor}"));
        }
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
