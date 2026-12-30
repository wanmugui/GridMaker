use super::*;
type Stats = HashMap<String, i64>;
fn key(k: &str, z: usize, i: usize) -> String {
    if ["self", "visits"].contains(&k) {
        format!("{k}:{z}:{i}")
    } else {
        k.into()
    }
}
fn val(v: &Stats, k: &str, z: usize, i: usize) -> i64 {
    *v.get(&key(k, z, i)).unwrap_or(&0)
}
fn rule_amount(v: &Stats, r: &V, z: usize, i: usize) -> i64 {
    let mut amount = num(&r["n"]);
    let source = st(&r["source"]);
    if !source.is_empty() {
        let key = st(&r["factorKey"]);
        let factor = if key.is_empty() {
            r["factor"].as_i64().unwrap_or(1)
        } else {
            val(v, key, z, i)
        };
        let scaled = val(v, source, z, i).saturating_mul(factor) / num(&r["divisor"]).max(1);
        amount = amount.saturating_add(scaled);
    }
    amount
}
fn matches(v: &Stats, rows: &V, z: usize, i: usize) -> bool {
    arr(rows).iter().all(|r| {
        let a = val(v, st(&r["key"]), z, i);
        let b = rule_amount(v, r, z, i);
        match st(&r["op"]) {
            "eq" => a == b,
            "ne" => a != b,
            "gt" => a > b,
            "lt" => a < b,
            "le" => a <= b,
            _ => a >= b,
        }
    })
}
fn change(d: &V, v: &mut Stats, k: &str, op: &str, n: i64, z: usize, i: usize) -> bool {
    let old = val(v, k, z, i);
    let mut a = match op {
        "add" => old.saturating_add(n),
        "sub" => old.saturating_sub(n),
        "flip" => (old == 0) as i64,
        "wear" if old == 0 => return false,
        "wear" => 2,
        "takeoff" => old.min(1),
        "obtain" => old.max(1),
        _ => n,
    };
    let db = arr(&d["mk17"]["db"]);
    if let Some(row) = db.iter().find(|r| r["id"] == k) {
        match st(&row["kind"]) {
            "sw" => {
                a = (a != 0) as i64;
                if num(&row["channel"]) > 0 {
                    v.insert(format!("ch{}", row["channel"]), a);
                }
            }
            "gear" if a == 2 => {
                for other in db {
                    if other["kind"] == "gear"
                        && other["slot"] == row["slot"]
                        && val(v, st(&other["id"]), z, i) == 2
                    {
                        v.insert(st(&other["id"]).into(), 1);
                    }
                }
            }
            "item" if a < 0 => return false,
            _ => (),
        }
    }
    if k == "maxEnergy" {
        a = a.max(1);
        if val(v, "energy", z, i) > a {
            v.insert("energy".into(), a);
        }
    }
    if k == "energy" {
        if a < 0 {
            return false;
        }
        a = a.min(*v.get("maxEnergy").unwrap_or(&100));
    }
    if k == "max" {
        a = a.max(1);
        if val(v, "hp", z, i) > a {
            v.insert("hp".into(), a);
        }
    }
    if matches!(k, "attack" | "defense" | "points" | "xp") && a < 0 {
        return false;
    }
    if k == "hp" {
        a = a.clamp(0, *v.get("max").unwrap_or(&6))
    }
    if ["money", "chips", "stars", "keys"].contains(&k) && a < 0 {
        return false;
    }
    v.insert(key(k, z, i), a);
    true
}
include!("quest.rs");
include!("obstacle.rs");
include!("bombs.rs");
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Play {
    #[serde(default)]
    pub bombs: Vec<Bomb>,
    #[serde(skip)]
    pub flames: HashMap<usize, (f64, &'static str)>,
    #[serde(default)]
    pub quick_item: String,
    #[serde(skip)]
    history: Vec<(V, Vec<(usize, usize, V)>)>,
    #[serde(skip)]
    replaying: bool,
    pub ending: String,
    pub seed: u64,
    pub sounds: Vec<String>,
    pub d: V,
    pub z: usize,
    pub pos: usize,
    pub stats: Stats,
    pub prompt: Option<V>,
    pub note: String,
    pub ended: bool,
    pub effect: (String, f64),
    #[serde(skip)]
    pub silver_burst: Option<(usize,usize,f64,i64)>,
    pub held_item: String,
    pub log: Vec<String>,
    pub seen: std::collections::HashSet<(usize, usize)>,
}
impl Play {
    pub fn new(src: &V) -> Result<Self, String> {
        validate_rules(src)?;
        let mut d = src.clone();
        let actors = roster(src);
        d["quest"]["actors"] = json!(actors);
        if num(&d["quest"]["levelXp"]) <= 0 {
            d["quest"]["levelXp"] = json!(10)
        }
        let mut spawn = vec![];
        for z in 0..maps(&d) {
            for (i, c) in arr(layer(&d, z)).iter().enumerate() {
                if c["t"] == "start" {
                    spawn.push((z, i))
                }
            }
        }
        if spawn.len() != 1 {
            return Err("试玩需要唯一的出发点".into());
        }
        let (z, pos) = spawn[0];
        let mut stats = Stats::new();
        for (k, a) in [
            ("level", 1),
            ("attack", 1),
            ("defense", 0),
            ("points", 0),
            ("xp", 0),
            ("hp", 6),
            ("max", 6),
            ("maxEnergy", 100),
            ("energy", 0),
            ("money", 0),
            ("keys", 0),
            ("steps", 0),
            ("chips", 0),
            ("stars", 0),
        ] {
            stats.insert(k.into(), a);
        }
        for k in [
            "max",
            "hp",
            "maxEnergy",
            "energy",
            "attack",
            "defense",
            "points",
        ] {
            if let Some(n) = d["quest"]["initial"][k].as_i64() {
                change(&d, &mut stats, k, "set", n, z, pos);
            }
        }
        for row in arr(&d["mk17"]["db"]) {
            change(
                &d,
                &mut stats,
                st(&row["id"]),
                "set",
                num(&row["init"]),
                z,
                pos,
            );
        }
        let note = st(&layer(&d, z)[pos]["text"]).to_owned();
        let origin = &layer(&d, z)[pos];
        if !d["player"]["ref"].is_string() && !st(&origin["ref"]).is_empty() {
            let old = origin["ref"].clone();
            d["player"]["ref"] = old;
        }
        let origin = &mut layer_mut(&mut d, z)[pos];
        *origin = json!({"t":"floor","bg":origin["bg"],"span17":origin["span17"],"heightMode":origin["heightMode"],"liftChannel":origin["liftChannel"]});
        let mut state = Self {
            quick_item: String::new(),
            bombs: vec![],
            flames: Default::default(),
            history: vec![],
            replaying: false,
            ending: String::new(),
            seed: src["quest"]["seed"].as_u64().unwrap_or(42),
            sounds: vec![],
            seen: Default::default(),
            d,
            z,
            pos,
            stats,
            prompt: None,
            note,
            ended: false,
            effect: Default::default(),
            silver_burst: None,
            held_item: String::new(),
            log: vec![],
        };
        state.reveal(state.view_radius());
        Ok(state)
    }
    pub fn get(&self, k: &str) -> i64 {
        val(&self.stats, k, self.z, self.pos)
    }
    fn expand_text(&self, text: &str) -> String {
        let mut parts = text.split('{');
        let mut out = parts.next().unwrap_or_default().to_string();
        for part in parts {
            if let Some((key, tail)) = part.split_once('}') {
                if let Some(value) = self.stats.get(key) {
                    out.push_str(&value.to_string());
                    out.push_str(tail);
                    continue;
                }
            }
            out.push('{');
            out.push_str(part);
        }
        out
    }
    pub(crate) fn dialogue(&self, mut page: V) -> V {
        for k in ["text", "footer"] {
            if let Some(text) = page[k].as_str() {
                page[k] = json!(self.expand_text(text));
            }
        }
        if page["textColors"].is_object() {
            let mut colors = json!({});
            for (phrase, color) in page["textColors"].as_object().unwrap() {
                colors[self.expand_text(phrase)] = color.clone();
            }
            page["textColors"] = colors;
        }
        for option in list(&mut page["options"]) {
            for k in ["label", "hint"] {
                if let Some(t) = option[k].as_str() {
                    option[k] = json!(self.expand_text(t));
                }
            }
        }
        page
    }
    pub fn page(&self, i: usize) -> Option<&V> {
        arr(&layer(&self.d, self.z)[i]["pages17"])
            .iter()
            .rev()
            .find(|p| p["trigger"] != "jump" && matches(&self.stats, &p["when"], self.z, i))
    }
    fn view_radius(&self) -> usize {
        self.d["mapRadii"][self.z]
            .as_u64()
            .map(|n| n.min(30) as usize)
            .unwrap_or_else(|| ix(&self.d["radius"]))
    }
    pub fn fogged(&self, i: usize) -> bool {
        self.view_radius() > 0 && !self.seen.contains(&(self.z, i))
    }
    pub fn elevation(&self, i: usize) -> f32 {
        let c = &layer(&self.d, self.z)[i];
        if self.fogged(i) {
            return -0.41;
        }
        let ch = num(&c["liftChannel"]).max(1);
        let powered = || self.power(ch);
        let h: f32 = match st(&c["heightMode"]) {
            "high" => 0.18,
            "low" => -0.32,
            "signal" => {
                if powered() {
                    0.18
                } else {
                    -0.32
                }
            }
            "inverse" => {
                if powered() {
                    -0.32
                } else {
                    0.18
                }
            }
            _ => match st(&c["t"]) {
                "wall" if !st(&c["ref"]).is_empty() => 0.09,
                "wall" | "blank" => -0.30,
                "floor" if !c["route17"].is_object() && c["box"] != true => -0.06,
                _ => 0.06,
            },
        };
        if self.pos == i {
            h.max(0.16_f32)
        } else {
            h
        }
    }
    pub fn power(&self, ch: i64) -> bool {
        self.get(&format!("ch{ch}")) != 0
            || (0..maps(&self.d)).any(|z| {
                arr(layer(&self.d, z))
                    .iter()
                    .any(|c| c["t"] == "plate" && c["box"] == true && num(&c["channel"]) == ch)
            })
    }
    pub fn use_item(&mut self, row: &V) {
        if self.ended || self.prompt.is_some() {
            return;
        }
        let id = st(&row["id"]);
        let n = self.get(id);
        let name = st(&row["name"]);
        if n < 1 {
            self.note = format!("{name} 已用完");
            return;
        }
        if timed(row) {
            self.place(row);
            return;
        }
        let gains = [
            ("hp", "max", num(&row["heal"])),
            ("energy", "maxEnergy", num(&row["energy"])),
        ];
        if row["kind"] != "gear"
            && (row["kind"] != "item"
                || !gains
                    .iter()
                    .any(|&(k, max, x)| x > 0 && self.get(k) < self.get(max)))
        {
            self.note = format!("{name} 当前无法使用");
            return;
        }
        self.remember();
        if row["kind"] == "gear" {
            change(
                &self.d,
                &mut self.stats,
                id,
                if n == 2 { "takeoff" } else { "wear" },
                0,
                self.z,
                self.pos,
            );
        } else {
            self.stats.insert(id.into(), n - 1);
            for (key, _, amount) in gains {
                if amount > 0 {
                    change(
                        &self.d,
                        &mut self.stats,
                        key,
                        "add",
                        amount,
                        self.z,
                        self.pos,
                    );
                }
            }
        }
        if self.get(id) != n {
            self.note = format!(
                "{} · {name}",
                if row["kind"] == "gear" {
                    if n == 2 {
                        "已卸下"
                    } else {
                        "已装备"
                    }
                } else {
                    "已使用"
                }
            );
            self.cue("use", "")
        }
    }
    fn destination(&self, target: &V) -> Option<(usize, usize)> {
        let z = ix(&target["map"]).checked_sub(1)?;
        let x = ix(&target["x"]).checked_sub(1)?;
        let y = ix(&target["y"]).checked_sub(1)?;
        let w = ix(&self.d["w"]);
        if z >= maps(&self.d) || x >= w || y >= ix(&self.d["h"]) {
            return None;
        }
        let i = y * w + x;
        let c = &layer(&self.d, z)[i];
        if !matches!(st(&c["t"]), "normal" | "floor" | "start") || c["box"] == true {
            return None;
        }
        let id = num(&target["page"]);
        if id > 0 && !arr(&c["pages17"]).iter().any(|p| num(&p["id"]) == id) {
            return None;
        }
        Some((z, i))
    }
    fn simulate(&self, o: &V) -> Option<Stats> {
        if o["transfer"].is_object() {
            self.destination(&o["transfer"])?;
        }
        let c = &layer(&self.d, self.z)[self.pos];
        let typ = st(&o["type"]);
        if typ != "离开" {
            match st(&c["t"]) {
                "purify" if self.get("stress") == 0 => return None,
                "cannon" | "catapult" if self.landing(c).is_none() => return None,
                "shop" if num(&o["hp"]) > 0 && self.get("hp") >= self.get("max") => return None,
                _ => (),
            }
            match typ {
                "支援" if self.get("friends") == 0 => return None,
                "交友"
                    if actor(&self.d, self.who(o)).is_null()
                        || self.get(&format!(
                            "friend:{}",
                            st(&actor(&self.d, self.who(o))["id"])
                        )) > 0 =>
                {
                    return None
                }
                "上层" | "下层" if self.alternate(typ == "上层", num(&c["channel"])).is_none() => {
                    return None
                }
                _ => (),
            }
        }
        let mut s = self.stats.clone();
        if !matches(&s, &o["when"], self.z, self.pos) {
            return None;
        }
        let shared = self.common(o);
        if !matches(&s, &shared["when"], self.z, self.pos) {
            return None;
        }
        if !self.battle(o, &mut s) {
            return Some(s);
        }
        for r in arr(&shared["do"]).iter().chain(arr(&o["do"])) {
            let mut amount = rule_amount(&s, r, self.z, self.pos);
            if r["floor"].is_i64() || r["ceiling"].is_i64() {
                let old = val(&s, st(&r["key"]), self.z, self.pos);
                let min = r["floor"].as_i64().unwrap_or(i64::MIN);
                let bonus = st(&r["ceilingBonusKey"]);
                let max = r["ceiling"].as_i64().unwrap_or(i64::MAX).saturating_add(
                    if bonus.is_empty() { 0 } else { val(&s, bonus, self.z, self.pos) }
                );
                if min > max {
                    return None;
                }
                amount = match st(&r["op"]) {
                    "add" => old
                        .saturating_add(amount)
                        .clamp(min, max)
                        .saturating_sub(old),
                    "sub" => old
                        .saturating_sub(amount)
                        .clamp(min, max)
                        .saturating_sub(old)
                        .saturating_neg(),
                    "set" => amount.clamp(min, max),
                    _ => amount,
                };
            }
            if !change(
                &self.d,
                &mut s,
                st(&r["key"]),
                st(&r["op"]),
                amount,
                self.z,
                self.pos,
            ) {
                return None;
            }
        }
        for (k, n) in [
            ("hp", num(&o["hp"])),
            (
                "money",
                if s.get("hp").copied().unwrap_or(0) + num(&o["hp"]) <= 0
                    && num(&o["hp"]) < 0
                    && num(&o["coins"]) > 0
                    && (c["t"] == "battle" || typ == "战斗")
                {
                    0
                } else {
                    num(&o["coins"])
                },
            ),
        ] {
            if !change(&self.d, &mut s, k, "add", n, self.z, self.pos) {
                return None;
            }
        }
        if typ == "交友" {
            relation(&self.d, &mut s, self.who(o), 2)
        } else if o["relation"].is_i64() {
            relation(&self.d, &mut s, self.who(o), num(&o["relation"]))
        }
        if typ == "支援" {
            let count = val(&s, "friends", 0, 0);
            s.insert("supporters".into(), count);
            for a in arr(&self.d["quest"]["actors"]) {
                let id = st(&a["id"]);
                let active = a["count"] != false && val(&s, &format!("friend:{id}"), 0, 0) > 0;
                s.insert(format!("support:{id}"), active as i64);
            }
        }
        Some(s)
    }
    pub fn enabled(&self, o: &V) -> bool {
        if let Some(i) = self.obstacle_at() {
            return self.obstacle_stats(i, o).is_some();
        }
        self.simulate(o).is_some()
    }
    pub fn choose(&mut self, o: &V, time: f64) {
        if self.ended || self.prompt.is_none() || !self.enabled(o) {
            return;
        }
        if let Some(i) = self.obstacle_at() {
            self.clear_obstacle(i, o, time);
            return;
        }
        let z = self.z;
        self.remember();
        let id = if o["type"] == "离开" {
            "cancel"
        } else if o["type"] == "战斗" || o["enemy"].is_object() || o["clip"] == "EventStateBattle"
        {
            "combat"
        } else {
            match st(&layer(&self.d, self.z)[self.pos]["t"]) {
                "shop" if num(&o["coins"]) < 0 => "buy",
                "chest" => "chest",
                "slot" => "slot",
                "resetSwitch" => "toggle",
                "purify" => "purify",
                "catapult" | "cannon" => "catapult",
                _ => "confirm",
            }
        };
        self.cue(id, st(&o["sound"]));
        self.resolve_choice(o, time);
        if z != self.z {
            self.cue("portal", "")
        }
        if self.ended {
            self.cue(if self.get("hp") > 0 { "win" } else { "lose" }, "")
        }
    }
    fn resolve_choice(&mut self, o: &V, time: f64) {
        let Some(s) = self.simulate(o) else { return };
        let before = self.get("hp");
        let mut previous = String::new();
        let mut branch_ok = matches(&s, &o["branch"], self.z, self.pos);
        if branch_ok {
            if let Some(percent) = o["chancePercent"].as_i64() {
                self.seed = self
                    .seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                branch_ok = (self.seed >> 32) % 100 < percent.clamp(0, 100) as u64;
            }
        }
        let msg = st(&o[if branch_ok { "result" } else { "otherwise" }]);
        if msg.contains("{before.") {
            previous = msg.to_owned();
            for (key, value) in &self.stats {
                previous = previous.replace(&format!("{{before.{key}}}"), &value.to_string());
            }
        }
        if !self.replaying && o["silverBurst"] == true {
            let key = st(&self.d["quest"]["silverKey"]);
            let gain = val(&s,key,self.z,self.pos).saturating_sub(self.get(key));
            if !key.is_empty() && gain > 0 {
                self.silver_burst = Some((self.z,self.pos,time,gain));
            }
        }
        self.stats = s;
        // Commit inferred theft before the success panel can be dismissed.
        if branch_ok && o["inferredFrom"] == "同章偷窃概率推断" && o["label"] == "偷窃" {
            let item = st(&o["when"][0]["key"]);
            if matches!(item, "d37" | "d269" | "d562") {
                change(&self.d, &mut self.stats, item, "set", 1, self.z, self.pos);
            }
        }
        if num(&o["riskHp"]) > 0 && num(&o["riskPercent"]) > 0 {
            self.seed = self
                .seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            if ((self.seed >> 32) % 100) < num(&o["riskPercent"]).min(100) as u64 {
                change(
                    &self.d,
                    &mut self.stats,
                    "hp",
                    "sub",
                    num(&o["riskHp"]),
                    self.z,
                    self.pos,
                );
            }
        }
        // Roll once on an actual loss, never during previews or affordability checks.
        let loss = before.saturating_sub(self.get("hp"));
        let absorb =
            loss > 0 && num(&o["absorbPercent"]) > 0 && self.get(st(&o["absorbKey"])) > 0 && {
                self.seed = self
                    .seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((self.seed >> 32) * 100 >> 32) < num(&o["absorbPercent"]).min(100) as u64
            };
        if absorb {
            change(
                &self.d,
                &mut self.stats,
                "hp",
                "set",
                before.saturating_add(loss),
                self.z,
                self.pos,
            );
        }
        if o["enemy"]["rounds"] == true
            && self.get("hp") > 0
            && self.stats.contains_key(&self.fight_key(o))
        {
            self.note = format!(
                "第 {} 回合  敌方剩余生命：{}\n受到 {} 伤害，生命：{}",
                self.get("turns"),
                self.enemy_health(o),
                before - self.get("hp"),
                self.get("hp")
            );
            self.log.push(self.note.clone());
            let id = self.prompt.as_ref().map(|v| num(&v["id"]));
            if let Some(raw) = arr(&layer(&self.d, self.z)[self.pos]["pages17"])
                .iter()
                .find(|v| Some(num(&v["id"])) == id)
            {
                self.prompt = Some(self.dialogue(raw.clone()));
            }
            return;
        }
        self.prompt = None;
        let target = num(&o[if branch_ok { "yes" } else { "no" }]);
        let msg = if previous.is_empty() {
            msg
        } else {
            previous.as_str()
        };
        self.note = if msg.is_empty() {
            st(&o["label"]).into()
        } else {
            self.expand_text(msg)
        };
        if absorb {
            self.note = format!("伤害转为回复！\n生命：{}=>{}", before, self.get("hp"));
        }
        self.effect = (st(&o["clip"]).into(), time);
        // Scripted knockouts may continue only to a valid local event page.
        let rescue = o["continueAtZero"] == true && target > 0
            && !o["transfer"].is_object()
            && arr(&layer(&self.d, self.z)[self.pos]["pages17"]).iter().any(|v| num(&v["id"]) == target);
        if self.get("hp") == 0 && !rescue {
            self.ended = true;
            self.note = "体力耗尽".into();
            return;
        }
        if o["enemy"].is_object() {
            self.note.push_str(&format!(
                " · {} 回合获胜 · 经验 +{}",
                self.get("turns"),
                num(&o["enemy"]["xp"]).max(0)
            ));
        }
        let c = layer(&self.d, self.z)[self.pos].clone();
        if let Some(id) = c["event16"]["id"].as_str().filter(|_| o["type"] != "离开") {
            *self.stats.entry(format!("doneEvent:{id}")).or_default() += 1;
        }
        self.terrain(o);
        if let Some((z, i)) = self.destination(&o["transfer"]) {
            if self.z == z {
                self.cue("portal", "");
            }
            self.z = z;
            self.pos = i;
            self.reveal(self.view_radius());
            self.log.push(self.note.clone());
            let id = num(&o["transfer"]["page"]);
            self.prompt = arr(&layer(&self.d, z)[i]["pages17"])
                .iter()
                .find(|p| num(&p["id"]) == id)
                .cloned()
                .map(|p| self.dialogue(p));
            return;
        }
        let keep = !(rescue && self.get("hp") == 0) && self.settle(o, &c);
        self.reveal(self.view_radius());
        self.log.push(self.note.clone());
        if keep {
            return;
        }
        if target > 0 {
            self.prompt = arr(&c["pages17"])
                .iter()
                .find(|p| num(&p["id"]) == target)
                .cloned()
                .map(|p| self.dialogue(p))
        }
        if !c["pages17"].is_array()
            && c["event16"]["repeat"] != true
            && o["type"] != "离开"
            && c["t"] != "shop"
            && c["t"] != "talk"
        {
            self.clear()
        }
    }
    fn clear(&mut self) {
        self.record_cell(self.z, self.pos);
        let c = &mut layer_mut(&mut self.d, self.z)[self.pos];
        *c = json!({"t":"floor","bg":c["bg"],"span17":c["span17"],"heightMode":c["heightMode"],"liftChannel":c["liftChannel"]})
    }
    pub fn interact(&mut self, manual: bool) {
        let c = layer(&self.d, self.z)[self.pos].clone();
        if let Some(p) = self.page(self.pos).cloned() {
            if p["trigger"] == "action" && !manual {
                self.note = "按空格互动".into();
                return;
            }
            *self
                .stats
                .entry(key("visits", self.z, self.pos))
                .or_default() += 1;
            self.prompt = Some(self.dialogue(p))
        } else if c["event16"].is_object() {
            let e = &c["event16"];
            let id = st(&e["id"]);
            if self.get(&format!("actor:{}", st(&actor(&self.d, id)["id"]))) == 0 {
                relation(&self.d, &mut self.stats, id, 1)
            }
            let id = st(&e["id"]);
            *self.stats.entry(format!("seenEvent:{id}")).or_default() += 1;
            *self
                .stats
                .entry(key("visits", self.z, self.pos))
                .or_default() += 1;
            self.prompt = Some(Self::template_prompt(&self.d, &c))
        } else if !c["pages17"].is_array() {
            self.prompt = Some(Self::simple_prompt(&c))
        }
    }
    pub fn cue(&mut self, id: &str, custom: &str) {
        let k = if custom.is_empty() {
            st(&self.d["audio"]["cues"][id])
        } else {
            custom
        };
        if k != "none" {
            self.sounds.push(if k.is_empty() {
                indexed_sound(id).into()
            } else {
                k.into()
            })
        }
    }
    #[allow(dead_code)]
    pub fn replay(src: &V, lib: &V, route: &str, limit: usize) -> Result<Self, String> {
        let mut p = Self::new(src)?;
        let w = ix(&src["w"]);
        p.replaying = true;
        let mut count = 0;
        for (i, key) in route.trim().split(',').take(limit).enumerate() {
            let fail = || format!("第 {} 步无法回放，检查关卡路径或选项条件", i + 1);
            if p.ended {
                return Err(fail());
            }
            if let Some(id) = key.strip_prefix("use:") {
                let row = arr(&src["mk17"]["db"])
                    .iter()
                    .find(|r| r["kind"] == "item" && r["id"] == id)
                    .ok_or_else(fail)?;
                let before = p.get(id);
                p.use_item(row);
                if before < 1 || p.get(id) != before - 1 {
                    return Err(fail());
                }
            } else if let Ok(n) = key.parse::<usize>() {
                let option = p
                    .prompt
                    .as_ref()
                    .and_then(|v| v["options"].get(n.checked_sub(1)?))
                    .cloned()
                    .ok_or_else(fail)?;
                if !p.enabled(&option) {
                    return Err(fail());
                }
                p.choose(&option, 0.);
            } else {
                let at = match key {
                    "L" if p.pos % w != 0 => p.pos - 1,
                    "R" if p.pos % w + 1 < w => p.pos + 1,
                    "D" => p.pos + w,
                    "U" if p.pos >= w => p.pos - w,
                    _ => return Err(fail()),
                };
                let old = (p.z, p.pos);
                if p.prompt.is_some() {
                    return Err(fail());
                }
                p.step(at, 0., lib);
                if old == (p.z, p.pos) && p.prompt.is_none() {
                    return Err(fail());
                }
            }
            count += 1;
        }
        if count != limit {
            return Err("回放超出路线长度".into());
        }
        p.replaying = false;
        p.sounds.clear();
        p.effect = Default::default();
        p.held_item.clear();
        Ok(p)
    }
    pub fn step(&mut self, i: usize, time: f64, lib: &V) {
        if self.ended || self.prompt.is_some() {
            return;
        }
        self.remember();
        let before = self.get("steps");
        let z = self.z;
        let old = self.pos;
        let c = arr(layer(&self.d, z)).get(i).cloned().unwrap_or_default();
        self.move_to(i, time, lib);
        if self.get("steps") == before {
            if self.prompt.is_some() {
                self.cue("open", st(&c["sound"]))
            } else if i != old {
                self.cue("block", "")
            }
            return;
        }
        self.flames.clear();
        self.advance_bombs(lib, time);
        self.cue("step", st(&c["stepSound"]));
        let id = if c["route17"]["mode"] == "fall" {
            "crack"
        } else if c["t"] == "lift" {
            "floorChange"
        } else if self.z != z || c["route17"].is_object() {
            "portal"
        } else if c["box"] == true {
            "push"
        } else if self.prompt.is_some() {
            "open"
        } else {
            match st(&c["t"]) {
                "coin" => "coin",
                "hollowStar" => "star",
                "key" => "key",
                "chip" | "customPickup" | "beacon" => "pickup",
                "lever" | "plate" => "switch",
                "gate" | "door" => "door",
                "vault" => "vault",
                "box" => "push",
                "trap" => "trap",
                "stress" => "hit",
                "fragile" => "crack",
                "heal" => "heal",
                "portal" | "lift" => "portal",
                _ => "",
            }
        };
        if !id.is_empty() || !st(&c["sound"]).is_empty() {
            self.cue(id, st(&c["sound"]))
        }
        if self.ended {
            self.cue(if self.get("hp") > 0 { "win" } else { "lose" }, "")
        }
    }
    fn move_to(&mut self, i: usize, time: f64, lib: &V) {
        if self.prompt.is_some() || self.ended {
            return;
        }
        let w = ix(&self.d["w"]);
        let z = self.z;
        let old = self.pos;
        let cells = layer(&self.d, z);
        let c = arr(cells).get(i).cloned().unwrap_or_default();
        let t = st(&c["t"]);
        let n = num(&c["amount"]).clamp(0, 999);
        let ch = num(&c["channel"]);
        if i == old {
            if matches!(t, "erosionCrystal" | "normal" | "choice" | "shop" | "talk") {
                self.interact(true)
            }
            return;
        }
        if c.is_null() || (i % w).abs_diff(old % w) + (i / w).abs_diff(old / w) != 1 {
            self.note = "请选择相邻格子".into();
            return;
        }
        let delta = i as isize - old as isize;
        if cells[old]["t"] == "arrow"
            && [1, w as isize, -1, -(w as isize)].get(ix(&cells[old]["dir"])) != Some(&delta)
        {
            self.note = "单向路禁止逆行".into();
            return;
        }
        if t == "wall" && c["breakable"].is_object() {
            if pickup_row(&self.d, st(&c["breakable"]["item"])).is_some_and(timed) {
                self.note = "请在附近放置炸弹，再移动等待引爆".into();
                return;
            }
            match obstacle_prompt(lib, &self.d, &c, i) {
                Ok(mut p) => {
                    let k = st(&c["breakable"]["item"]);
                    if !k.is_empty() {
                        p["text"] = json!(format!("{}，当前持有 {}。", st(&p["text"]), self.get(k)))
                    }
                    self.effect = Default::default();
                    self.held_item.clear();
                    self.prompt = Some(p);
                }
                Err(e) => self.note = e,
            }
            return;
        }
        if matches!(t, "blank" | "wall")
            || t == "gate" && !self.power(ch)
            || t == "door" && self.get("keys") < n
            || t == "vault" && self.get("money") < n
            || t == "exit" && (self.get("chips") < num(&c["need"]) || self.get("money") < n)
        {
            self.note = "无法通过，请检查障碍或条件".into();
            return;
        }
        // 上锁的事件门：格子声明 gateNeed（条件数组）时，条件未满足就挡在门外，
        // 并弹出这扇门的事件页（页面里的选项自己负责把解锁条件置上）。
        if c["gateNeed"].is_array() && !matches(&self.stats, &c["gateNeed"], z, i) {
            self.note = "需要达到条件才能通过".into();
            if let Some(p) = self.page(i).cloned() {
                self.prompt = Some(self.dialogue(p));
            }
            return;
        }
        let ending = if t == "exit" { self.finish_id() } else { None };
        if t == "exit" && ending.is_none() {
            self.note = "尚未满足任务目标或结局条件".into();
            return;
        }
        let mut dest = (z, i);
        let a = &c["route17"];
        if a.is_object() {
            let x = ix(&a["x"]);
            let y = ix(&a["y"]);
            if a["mode"] == "fall" && !can_fall(&self.d, z, a) {
                self.note = "坠落落点无效，请设置下层空闲通路".into();
                return;
            }
            if ix(&a["z"]) >= maps(&self.d) || x >= w || y >= ix(&self.d["h"]) {
                self.note = "落点越界".into();
                return;
            }
            dest = (ix(&a["z"]), x + y * w);
            let q = &layer(&self.d, dest.0)[dest.1];
            if q["t"] != "floor" || q["box"] == true {
                self.note = "连接落点不可达".into();
                return;
            }
        } else if t == "portal" || t == "lift" {
            let targets: Vec<_> = (0..maps(&self.d))
                .filter(|k| if t == "lift" { *k != z } else { *k == z })
                .flat_map(|k| {
                    arr(layer(&self.d, k))
                        .iter()
                        .enumerate()
                        .map(move |(j, v)| (k, j, v))
                })
                .filter(|(k, j, v)| (*k, *j) != (z, i) && v["t"] == t && num(&v["channel"]) == ch)
                .collect();
            let Some(&(k, j, _)) = targets
                .iter()
                .find(|(k, j, _)| (*k, *j) > (z, i))
                .or_else(|| targets.first())
            else {
                self.note = "缺少同频道目标".into();
                return;
            };
            dest = (k, j)
        }
        let fragile = cells[old]["t"] == "fragile";
        if t == "box" || c["box"] == true {
            let j = (i as isize + delta) as usize;
            if !matches!(st(&cells[j]["t"]), "floor" | "plate")
                || cells[j]["box"] == true
                || cells[j]["route17"].is_object()
                || (j % w).abs_diff(i % w) > 1
            {
                self.note = "无法推箱".into();
                return;
            }
            self.record_cell(z, i);
            self.record_cell(z, j);
            let l = layer_mut(&mut self.d, z);
            l[j]["box"] = json!(true);
            l[i]["box"] = json!(false);
            if t == "box" {
                l[i] = json!({"t":"floor"})
            }
        }
        if fragile {
            self.record_cell(z, old);
            layer_mut(&mut self.d, z)[old] = json!({"t":"blank"})
        }
        if let Some(trail) = layer(&self.d, z)[old]["trail"]
            .as_str()
            .filter(|k| !k.is_empty())
            .map(str::to_owned)
        {
            self.record_cell(z, old);
            let last = &mut layer_mut(&mut self.d, z)[old];
            if (matches!(st(&last["t"]), "floor" | "gate") && !trail.starts_with("EventIcon_RPG_Grass"))
                || (last["t"] == "floor" && arr(&last["pages17"]).is_empty() && last["box"] != true && st(&last["ref"]).is_empty()) {
                last["ref"] = json!(trail);
                last["bg"] = last["ref"].clone();
                last["connected"] = json!(false);
            }
        }
        self.z = dest.0;
        self.pos = dest.1;
        self.held_item.clear();
        self.reveal(self.view_radius());
        *self.stats.entry("steps".into()).or_default() += 1;
        self.note = format!(
            "{}   ({}, {})",
            map_name(&self.d, self.z),
            self.pos % w + 1,
            self.pos / w + 1
        );
        self.effect = (
            if a["mode"] == "fall" {
                "EventState_CollapseFloor_01"
            } else if !st(&c["arrivalClip"]).is_empty()
                && arrival_allowed(lib, t, st(&c["arrivalClip"]))
            {
                st(&c["arrivalClip"])
            } else if a["mode"] == "portal" {
                "EventStateTransitEnd"
            } else {
                if t == "talk" && !st(&c["ref"]).is_empty() {
                    st(&c["ref"])
                } else if !st(&c["event16"]["enter"]).is_empty() {
                    st(&c["event16"]["enter"])
                } else {
                    st(&tile(lib, t)["clip"])
                }
            }
            .into(),
            time,
        );
        match t {
            "customPickup" => {
                let id = st(&c["itemId"]);
                if let Some(row) = pickup_row(&self.d, id) {
                    self.note = format!("{} +{}", st(&row["name"]), n.max(1));
                    change(&self.d, &mut self.stats, id, "add", n.max(1), z, i);
                    self.held_item = pickup_key(&c, row);
                    self.clear()
                } else {
                    self.effect = Default::default();
                    self.note = "自定拾取尚未绑定道具".into()
                }
            }
            "coin" | "key" | "chip" | "hollowStar" | "heal" | "trap" | "door" | "vault" => {
                let (k, amt) = match t {
                    "coin" => {
                        let bonus = self.d["quest"]["coinBonusKey"]
                            .as_str()
                            .map_or(0, |k| self.get(k));
                        ("money", n.saturating_add(n.saturating_mul(bonus) / 100))
                    }
                    "key" => ("keys", n),
                    "chip" => ("chips", 1),
                    "hollowStar" => ("stars", 1),
                    "heal" => ("hp", n),
                    "trap" => ("hp", -n),
                    "door" => ("keys", -n),
                    _ => ("money", -n),
                };
                change(&self.d, &mut self.stats, k, "add", amt, z, i);
                self.clear()
            }
            "lever" => {
                let id = format!("ch{ch}");
                let a = 1 - self.get(&id);
                self.stats.insert(id, a);
                for v in arr(&self.d["mk17"]["db"]) {
                    if v["kind"] == "sw" && num(&v["channel"]) == ch {
                        self.stats.insert(st(&v["id"]).into(), a);
                    }
                }
            }
            "erosionCrystal" | "talk" | "normal" | "choice" | "shop" => self.interact(false),
            "stress" => {
                let a = self.get("stress") + n;
                self.stats.insert("stress".into(), a % 3);
                change(&self.d, &mut self.stats, "hp", "sub", a / 3, z, i);
                self.clear()
            }
            "beacon" => {
                self.reveal(n as usize);
                self.clear()
            }
            "chest" | "battle" | "note" | "intel" | "diny" | "purify" | "slot" | "upgrade"
            | "supply" | "resetSwitch" | "catapult" | "cannon" | "randomEvent" => {
                self.effect = Default::default();
                self.prompt = Self::special_prompt(&c, lib, self.get("hp"))
            }
            "exit" => {
                self.ended = true;
                self.ending = ending.unwrap_or_default();
                let ending_name = arr(&self.d["quest"]["endings"])
                    .iter()
                    .find(|a| a["id"] == self.ending)
                    .map(|a| st(&a["name"]))
                    .unwrap_or("");
                self.note = format!("已抵达出口 · 通关成功 {ending_name}")
            }
            "start" | "gate" | "floor" | "arrow" | "fragile" | "plate" | "portal" | "lift"
            | "box" => (),
            _ => self.note = format!("{} · 特殊规则请用原版核验", st(&tile(lib, t)["label"])),
        }
        if self.get("hp") == 0 {
            self.ended = true;
            self.note = "体力耗尽".into()
        }
        self.log.push(self.note.clone())
    }
}
impl Play {
    fn alternate(&self, up: bool, ch: i64) -> Option<(usize, usize)> {
        let z = if up {
            self.z + 1
        } else {
            self.z.checked_sub(1)?
        };
        let cells = arr(layer(&self.d, z));
        let i = cells
            .iter()
            .position(|c| c["t"] == "lift" && num(&c["channel"]) == ch)
            .or_else(|| {
                cells
                    .get(self.pos)
                    .filter(|v| v["t"] == "floor" && v["box"] != true)
                    .map(|_| self.pos)
            })?;
        Some((z, i))
    }
    fn landing(&self, c: &V) -> Option<usize> {
        let w = ix(&self.d["w"]);
        let n = ix(&c["amount"]);
        if n == 0 || n > 18 {
            return None;
        }
        let (x, y) = (self.pos % w, self.pos / w);
        let (a, b) = match ix(&c["dir"]) {
            0 => (x + n, y),
            1 => (x, y + n),
            2 => (x.checked_sub(n)?, y),
            3 => (x, y.checked_sub(n)?),
            _ => return None,
        };
        if a >= w || b >= ix(&self.d["h"]) {
            return None;
        }
        let i = b * w + a;
        let v = &layer(&self.d, self.z)[i];
        (v["t"] == "floor" && v["box"] != true).then_some(i)
    }
    pub fn simple_prompt(c: &V) -> V {
        let options = match st(&c["t"]) {
            "choice" => {
                json!([{"label":c["a"],"hp":c["ah"],"coins":c["ac"]},{"label":c["b"],"hp":c["bh"],"coins":c["bc"]}])
            }
            "shop" => {
                json!([{"label":"购买补给","hp":3,"coins":-num(&c["amount"])},{"label":"离开"}])
            }
            "talk" => json!([{"label":"结束对话"}]),
            _ => {
                json!([{"label":c["first15"],"hp":c["hp15"],"coins":c["amount"]},{"label":c["second15"],"hp":c["altHp15"],"coins":c["gain15"]}])
            }
        };
        let mut prompt = json!({"text":c["text"],"name":c["name"],"options":options});
        if c["t"] == "talk" {
            prompt["ref"] = c["ref"].clone();
            prompt["speak"] = c["talkArt"].clone();
        }
        prompt
    }
    pub fn template_prompt(d: &V, c: &V) -> V {
        let mut e = c["event16"].clone();
        for k in ["text", "name"] {
            if !st(&c[k]).is_empty() {
                e[k] = c[k].clone()
            }
        }
        let texts = &d["quest"]["texts"];
        if st(&e["text"]).is_empty() && !st(&e["key"]).is_empty() {
            if let Some(line) = texts[st(&e["key"])].as_str().filter(|s| !s.is_empty()) {
                e["text"] = json!(line)
            }
        }
        if st(&e["text"]).is_empty() && !st(&e["annotation"]).is_empty() {
            e["text"] = e["annotation"].clone()
        }
        for o in list(&mut e["options"]) {
            if st(&o["key"]).is_empty() {
                continue;
            }
            if let Some(line) = texts[st(&o["key"])].as_str().filter(|s| !s.is_empty()) {
                o["result"] = json!(line)
            }
        }
        e
    }
    pub fn special_prompt(c: &V, lib: &V, hp_now: i64) -> Option<V> {
        let t = st(&c["t"]);
        let n = num(&c["amount"]).clamp(0, 999);
        let def = tile(lib, t);
        let (label, hp, coins) = match t {
            "chest" => ("打开宝箱", 0, n),
            "battle" => ("迎战", -1, n),
            "note" => ("阅读", 0, 0),
            "intel" => ("收集情报", 0, 0),
            "diny" => ("拾取", 0, n),
            "purify" => ("净化", 0, -n),
            "slot" => ("抽奖", 0, -n),
            "upgrade" => ("升级", 0, -n),
            "supply" => ("兑换钥匙", 0, -n),
            "resetSwitch" => ("重置开关", 0, 0),
            "catapult" => ("弹射", 0, 0),
            "cannon" => ("发射", 0, 0),
            "randomEvent" => ("调查", 0, 0),
            _ => return None,
        };
        let mut clip = st(&def["clip"]).to_string();
        if matches!(t, "cannon" | "catapult") {
            clip = clip.replace("Right", ["Right", "Down", "Left", "Up"][ix(&c["dir"]) % 4])
        }

        Some(
            json!({"name":if st(&c["name"]).is_empty(){st(&def["label"])}else{st(&c["name"])},"text":if !st(&c["text"]).is_empty(){st(&c["text"]).to_string()}else if t=="battle"{if hp_now<=1{"前方有敌人。现在迎战会耗尽体力，要先离开寻找补给吗？".to_owned()}else{format!("敌人挡住了去路。迎战会消耗 1 点体力，胜利可获得 {n} 枚金币。")}}else{st(&scenes::entry(t)["effect"]).to_owned()},"options":[{"label":label,"hp":hp,"coins":coins,"clip":clip},{"label":"暂时离开","type":"离开"}]}),
        )
    }
    fn settle(&mut self, o: &V, c: &V) -> bool {
        let t = st(&c["t"]);
        let typ = st(&o["type"]);
        let n = num(&c["amount"]).clamp(0, 999);
        if typ == "离开" {
            return true;
        }
        let ch = num(&c["channel"]);
        if t == "randomEvent" || t == "slot" || matches!(typ, "判定" | "抽奖") {
            self.seed = self
                .seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
        }
        let rand = self.seed >> 32;
        if self.get("hp") == 0 {
            self.ended = true;
            self.note = "体力耗尽".into();
            return true;
        }
        match t {
            "intel" => *self.stats.entry("chips".into()).or_default() += n,
            "supply" => *self.stats.entry("keys".into()).or_default() += 1,
            "upgrade" => {
                *self.stats.entry("max".into()).or_default() += 1;
                *self.stats.entry("hp".into()).or_default() += 1;
            }
            "resetSwitch" => {
                for (k, v) in &mut self.stats {
                    if k.strip_prefix("ch")
                        .is_some_and(|x| x.parse::<u32>().is_ok())
                    {
                        *v = 0
                    }
                }
                for row in arr(&self.d["mk17"]["db"]) {
                    if row["kind"] == "sw" && num(&row["channel"]) > 0 {
                        self.stats.insert(st(&row["id"]).into(), 0);
                    }
                }
            }
            "cannon" | "catapult" => {
                if let Some(j) = self.landing(c) {
                    self.pos = j
                }
                return true;
            }
            "randomEvent" => {
                if rand % 2 == 0 {
                    *self.stats.entry("money".into()).or_default() += n;
                    self.note = format!("金币 +{n}")
                } else {
                    *self.stats.entry("hp".into()).or_default() -= 1;
                    self.note = "体力 −1".into();
                    if self.get("hp") == 0 {
                        self.ended = true;
                        self.note = "体力耗尽".into()
                    }
                }
            }
            "purify" => {
                self.stats.insert("stress".into(), 0);
            }
            _ => (),
        }
        if t == "slot" || typ == "抽奖" {
            let win = [0, 1, 3][rand as usize % 3];
            *self.stats.entry("money".into()).or_default() += win;
            self.note = format!("抽奖获得 {win} 金币")
        }
        match typ {
            "支援" => {
                let count = self.get("supporters");
                let mut names = vec![];
                let mut lines = vec![];
                for a in arr(&self.d["quest"]["actors"]) {
                    let id = st(&a["id"]);
                    if self.get(&format!("support:{id}")) == 0 {
                        continue;
                    }
                    let name = st(&a["name"]);
                    names.push(name);
                    let k = a["supportKey"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| st(&scenes::entry(id)["supportKey"]));
                    if !k.is_empty() {
                        if let Some(line) = self.d["quest"]["texts"][k]
                            .as_str()
                            .filter(|t| !t.is_empty())
                        {
                            lines.push(format!("{name}　{line}"))
                        }
                    }
                }
                if !names.is_empty() {
                    self.note
                        .push_str(&format!("\n出战 {count} 人 · {}", names.join("、")));
                }
                for line in lines {
                    self.note.push('\n');
                    self.note.push_str(&line)
                }
                change(
                    &self.d,
                    &mut self.stats,
                    "hp",
                    "add",
                    count,
                    self.z,
                    self.pos,
                );
            }
            "救援" => *self.stats.entry("chips".into()).or_default() += 1,
            "判定" => {
                if rand % 2 == 0 {
                    *self.stats.entry("money".into()).or_default() += 1;
                    self.note = "判定成功 · 金币 +1".into()
                } else {
                    self.note = "判定未通过".into()
                }
            }
            "机关" | "金币门" => {
                let k = format!("ch{ch}");
                let a = (typ == "金币门" || self.get(&k) == 0) as i64;
                self.stats.insert(k, a);
                for v in arr(&self.d["mk17"]["db"]) {
                    if v["kind"] == "sw" && num(&v["channel"]) == ch {
                        self.stats.insert(st(&v["id"]).into(), a);
                    }
                }
            }
            "上层" | "下层" => {
                if let Some((z, i)) = self.alternate(typ == "上层", ch) {
                    self.z = z;
                    self.pos = i
                }
                return true;
            }
            _ => (),
        }
        let next = st(&o["next"]);
        if !next.is_empty() {
            static LIB: std::sync::OnceLock<V> = std::sync::OnceLock::new();
            let lib = LIB.get_or_init(|| load_library());
            if let Ok(mut node) = scenes::cell(lib, &json!(next)) {
                let custom = &self.d["links16"][next];
                if custom.is_object() {
                    node["event16"] = custom.clone();
                    for k in ["ref", "name", "text", "channel"] {
                        node[k] = custom[k].clone()
                    }
                }
                self.record_cell(self.z, self.pos);
                layer_mut(&mut self.d, self.z)[self.pos] = node;
                self.interact(true);
                return true;
            }
        }
        matches!(t, "supply" | "slot" | "resetSwitch")
    }
    fn reveal(&mut self, radius: usize) {
        if self.view_radius() == 0 {
            return;
        }
        let w = ix(&self.d["w"]);
        for i in 0..w * ix(&self.d["h"]) {
            if (i % w).abs_diff(self.pos % w) + (i / w).abs_diff(self.pos / w) <= radius {
                self.seen.insert((self.z, i));
            }
        }
    }
}
