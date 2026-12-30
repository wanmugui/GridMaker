#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Bomb {
    pub z: usize,
    pub at: usize,
    pub left: usize,
    pub radius: usize,
    pub item: String,
}
pub fn timed(v: &V) -> bool {
    v["kind"] == "item"
        && v["bomb"]
            .as_bool()
            .unwrap_or_else(|| v["bomb"].is_object() || st(&v["name"]).contains("炸弹"))
}
pub fn fuse(v: &V) -> usize {
    v["bomb"]["steps"].as_u64().unwrap_or(3).clamp(1, 99) as usize
}
pub fn radius(v: &V) -> usize {
    v["bomb"]["radius"].as_u64().unwrap_or(1).clamp(1, 12) as usize
}

impl Play {
    fn place(&mut self, row: &V) {
        let id = st(&row["id"]);
        if self.bombs.iter().any(|b| b.z == self.z && b.at == self.pos) {
            self.note = "本格已有炸弹".into();
            return;
        }
        self.remember();
        self.stats.insert(id.into(), self.get(id) - 1);
        self.bombs.push(Bomb {
            z: self.z,
            at: self.pos,
            left: fuse(row),
            radius: radius(row),
            item: id.into(),
        });
        self.note = format!("已放置{} · {} 步后爆炸", st(&row["name"]), fuse(row));
        self.log.push(self.note.clone());
        self.cue("placeBomb", "");
    }
    // All rays see the same terrain on a given step. Resolve each hit only once.
    fn advance_bombs(&mut self, lib: &V, time: f64) {
        if self.bombs.is_empty() {
            return;
        }
        let mut due = vec![];
        self.bombs.retain_mut(|b| {
            b.left = b.left.saturating_sub(1);
            if b.left == 0 {
                due.push(b.clone());
                false
            } else {
                true
            }
        });
        if due.is_empty() {
            return;
        }
        let w = ix(&self.d["w"]);
        let h = ix(&self.d["h"]);
        let mut hits = std::collections::BTreeMap::new();
        for b in &due {
            let cells = layer(&self.d, b.z);
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                for dist in 0..=b.radius.min(12) {
                    let x = (b.at % w) as isize + dx * dist as isize;
                    let y = (b.at / w) as isize + dy * dist as isize;
                    if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                        break;
                    }
                    let i = y as usize * w + x as usize;
                    let c = &cells[i];
                    let t = st(&c["t"]);
                    if matches!(t, "blank" | "door" | "vault")
                        || t == "gate" && !self.power(num(&c["channel"]))
                    {
                        break;
                    }
                    let clip = if dist == 0 {
                        "Bomberman_Centerfire"
                    } else if dx == 0 {
                        "Bomberman_Edgefire_Vertical"
                    } else {
                        "Bomberman_Edgefire_Horizontal"
                    };
                    if b.z == self.z {
                        self.flames.insert(i, (time, clip));
                    }
                    if t == "wall" {
                        let rule = &c["breakable"];
                        let id = st(&rule["item"]);
                        if id == b.item || rule["bombable"].as_bool().unwrap_or(id.is_empty()) {
                            if let Ok(p) = obstacle_prompt(lib, &self.d, c, i) {
                                hits.insert((b.z, i), p["replacement"].clone());
                            }
                        }
                        break;
                    }
                    if t == "battle"
                        && !c["event16"].is_object()
                        && arr(&c["pages17"]).is_empty()
                        && !c["route17"].is_object()
                        && arr(&c["options"]).is_empty()
                        && c["bombable"] != false
                    {
                        hits.insert((b.z, i), V::Null);
                    }
                }
            }
        }
        let mut walls = 0;
        let mut enemies = 0;
        for ((z, i), replacement) in hits {
            self.record_cell(z,i);
            let c = &mut layer_mut(&mut self.d, z)[i];
            if replacement.is_null() {
                let reward = num(&c["amount"]).clamp(0, 999);
                *c = json!({"t":"floor","bg":c["bg"],"span17":c["span17"],"heightMode":c["heightMode"],"liftChannel":c["liftChannel"]});
                if self.z == z && self.pos == i {
                    self.prompt = None;
                }
                change(&self.d, &mut self.stats, "money", "add", reward, z, i);
                change(&self.d, &mut self.stats, "wins", "add", 1, z, i);
                enemies += 1;
            } else {
                *c = replacement;
                walls += 1;
            }
        }
        self.cue("explodeBomb", "");
        let msg = format!("炸弹引爆 · 清障 {walls} · 击败 {enemies}");
        self.log.push(msg.clone());
        if !self.ended {
            self.note = msg;
        }
    }
}

#[cfg(all(test, local_pack))]
mod bomb_tests {
    use super::*;
    fn setup_bomb() -> (V, V, Play) {
        let lib = load_library();
        let d = scenes::build(
            &lib,
            &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/bomb.scene.json"))).unwrap(),
        )
        .unwrap();
        let mut r = Play::new(&d).unwrap();
        for i in 20..=22 {
            r.step(i, 0., &lib)
        }
        (lib, d, r)
    }
    #[test]
    fn step_and_save() {
        let (lib, d, mut r) = setup_bomb();
        let b = &d["mk17"]["db"][0];
        r.use_item(b);
        r.use_item(b);
        assert_eq!(r.get("d1"), 2);
        r.step(22, 20., &lib);
        r.step(24, 30., &lib);
        assert_eq!(r.bombs[0].left, 2);
        r.step(23, 40., &lib);
        r.step(24, 50., &lib);
        assert!(r.prompt.is_none());
        assert_eq!(r.bombs[0].left, 1);
        r = Play::restore(&d, &r.snapshot(&d)).unwrap();
        r.step(22, 60., &lib);
        assert!(r.bombs.is_empty());
        assert_eq!(r.get("d1"), 2);
        assert_eq!(r.get("money"), 8);
        assert_eq!(r.get("wins"), 1);
        for (i, t) in [(13, "floor"), (24, "floor"), (31, "coin")] {
            assert_eq!(layer(&r.d, 0)[i]["t"], t);
        }
        r.rewind().unwrap();
        assert_eq!(r.bombs[0].left, 1);
        assert_eq!(r.get("money"), 0);
        assert_eq!(layer(&r.d, 0)[24]["t"], "wall");
    }
    #[test]
    fn blocked_and_scripted() {
        let (lib, d, mut r) = setup_bomb();
        let cells = layer_mut(&mut r.d, 0);
        cells[13]["pages17"] = json!([{"trigger":"action"}]);
        cells[23] = cells[24].clone();
        cells[23]["breakable"]["item"] = json!("");
        cells[23]["breakable"]["cost"] = json!(0);
        cells[23]["breakable"]["bombable"] = json!(false);
        r.use_item(&d["mk17"]["db"][0]);
        r.step(21, 1., &lib);
        r.step(20, 2., &lib);
        assert_eq!(layer(&r.d, 0)[13]["t"], "battle");
        assert_eq!(layer(&r.d, 0)[24]["t"], "wall");
        assert_eq!(r.get("wins"), 0);
    }
}
