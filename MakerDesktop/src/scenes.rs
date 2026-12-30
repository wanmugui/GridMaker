use super::*;
use std::sync::OnceLock;
pub fn catalog() -> &'static V {
    static CAT: OnceLock<V> = OnceLock::new();
    CAT.get_or_init(|| {
        enrich_catalog(
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/catalog.json"))).unwrap(),
        )
    })
}
pub fn entry(id: &str) -> &'static V {
    let cat = catalog();
    let pool = if id.starts_with("board") {"boards"} else if id.ends_with(|c: char| c.is_ascii_digit()) {
        "events"
    } else {
        "tiles"
    };
    arr(&cat[pool])
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or(&V::Null)
}
pub fn template<'a>(lib: &'a V, id: &str) -> Option<&'a V> {
    arr(&lib["events"])
        .iter()
        .find(|r| r[1]["id"] == id)
        .map(|v| &v[1])
}
fn overlay(v: &mut V, from: &V, ignore: &[&str]) {
    if let Some(m) = from.as_object() {
        for (k, val) in m {
            if !ignore.contains(&k.as_str()) {
                v[k] = val.clone()
            }
        }
    }
}
pub fn cell(lib: &V, s: &V) -> Result<V, String> {
    let id = if s.is_string() { st(s) } else { st(&s["id"]) };
    let mut out = if let Some(ev) = template(lib, id) {
        let mut v = tile(lib, "normal")["cell"].clone();
        let mut q = ev.clone();
        overlay(&mut q, s, &["id", "bg"]);
        for k in ["name", "text", "ref", "channel"] {
            v[k] = q[k].clone()
        }
        v["event16"] = q;
        v
    } else {
        let mut v = tile(lib, id)["cell"].clone();
        if !v.is_object() {
            return Err(format!("未知格子或任务编号 {id}"));
        }
        overlay(&mut v, s, &["id", "t", "event16", "pages", "pages17"]);
        if !arrival_allowed(lib, id, st(&v["arrivalClip"])) {
            return Err(format!("{} 的踩入动画与道具不匹配，请使用默认动画", id));
        }
        if id == "erosionCrystal" {
            for k in ["name", "ref", "text"] {
                if s[k].is_string() {
                    v["pages17"][0][k] = s[k].clone()
                }
            }
        }
        if s["pages"].is_array() {
            if !matches!(id, "normal" | "erosionCrystal") || arr(&s["pages"]).is_empty() {
                return Err("pages 必须用于 normal 或 erosionCrystal 且至少有一页".into());
            }
            let mut pages = vec![];
            for (i, p) in arr(&s["pages"]).iter().enumerate() {
                let mut pg = lib["page"].clone();
                pg["id"] = json!(i + 1);
                overlay(&mut pg, p, &["options"]);
                let mut opts = vec![];
                for o in arr(&p["options"]) {
                    let mut a = lib["choice"].clone();
                    overlay(&mut a, o, &[]);
                    opts.push(a)
                }
                if opts.is_empty() {
                    return Err(format!("第 {} 页没有选项", i + 1));
                }
                pg["options"] = json!(opts);
                pages.push(pg);
            }
            v["ref"] = pages[0]["ref"].clone();
            v["pages17"] = json!(pages);
        }
        v
    };
    if s["bg"].is_string() {
        out["bg"] = s["bg"].clone()
    }
    Ok(out)
}
pub fn build(lib: &V, s: &V) -> Result<V, String> {
    let m = arr(&s["maps"]);
    if m.is_empty() || m.len() > 12 {
        return Err("maps 需要 1 至 12 张地图".into());
    }
    let w = st(&m[0]["rows"][0]).chars().count();
    let h = arr(&m[0]["rows"]).len();
    if !(3..=64).contains(&w) || !(3..=64).contains(&h) {
        return Err("地图列数须为 3–64，行数须为 3–64".into());
    }
    let mut layers = vec![];
    let mut names = vec![];
    for (z, map) in m.iter().enumerate() {
        let mut cells = vec![];
        names.push(map["name"].clone());
        if arr(&map["rows"]).len() != h {
            return Err("各地图尺寸必须相同".into());
        }
        for (y, row) in arr(&map["rows"]).iter().enumerate() {
            if st(row).chars().count() != w {
                return Err(format!("地图 {} 第 {} 行宽度应为 {w}", z + 1, y + 1));
            }
            for (x, ch) in st(row).chars().enumerate() {
                let k = ch.to_string();
                let sym = &s["legend"][&k];
                let default = json!(match ch {
                    '#' => "wall",
                    '.' => "floor",
                    'S' => "start",
                    'E' => "exit",
                    _ => "",
                });
                let c = cell(lib, if sym.is_null() { &default } else { sym })
                    .map_err(|e| format!("地图 {} ({},{}) 符号 {ch}: {e}", z + 1, x + 1, y + 1))?;
                cells.push(c);
            }
        }
        layers.push(V::Array(cells));
    }
    let mut d = lib["maps"][1].clone();
    for k in ["player", "images", "imageRefs", "audio", "quest"] {
        if !s[k].is_null() {
            d[k] = s[k].clone()
        }
    }
    d["title"] = json!(s["title"].as_str().unwrap_or("AI 场景"));
    d["level"] = json!(0);
    d["w"] = json!(w);
    d["h"] = json!(h);
    d["radius"] = json!(ix(&s["radius"]).min(30));
    if m.iter().any(|map| map["radius"].is_u64()) {
        d["mapRadii"] = json!(m.iter().map(|map| map["radius"].as_u64().map(|v| v.min(30))).collect::<Vec<_>>());
    }
    d["cells"] = layers.remove(0);
    d["others"] = V::Array(layers);
    d["mk17"] = json!({"names":names,"db":arr(&s["db"]),"seq":arr(&s["db"]).len()});
    if m.iter().any(|row| row["depth"].is_i64()) {
        d["mk17"]["depths"] = json!(m
            .iter()
            .enumerate()
            .map(|(z, row)| row["depth"].as_i64().unwrap_or(z as i64))
            .collect::<Vec<_>>());
    }
    for link in arr(&s["links"]) {
        let coord = |a: &V| -> Result<(usize, usize, usize), String> {
            let (z, x, y) = (ix(&a[0]), ix(&a[1]), ix(&a[2]));
            if z == 0 || z > m.len() || x == 0 || x > w || y == 0 || y > h {
                return Err(format!("连接坐标无效 {a}"));
            }
            Ok((z - 1, x - 1, y - 1))
        };
        let src = coord(&link["from"])?;
        let target = coord(&link["to"])?;
        if src == target {
            return Err("连接两端不能相同".into());
        }
        if link["mode"] == "fall" && link["pair"] == true {
            return Err("坠落连接只能单向".into());
        }
        let pair = link["mode"] != "fall" && link["pair"] != false;
        for ((z, x, y), (tz, tx, ty)) in [(src, target), (target, src)] {
            let c = &mut layer_mut(&mut d, z)[y * w + x];
            if c["t"] != "floor" || c["route17"].is_object() {
                return Err(format!("连接源需为空闲通路 {z}/{x}/{y}"));
            }
            c["route17"] = json!({"mode":link["mode"].as_str().unwrap_or("walk"),"z":tz,"x":tx,"y":ty,"pair":pair,"dir":if z==src.0&&x==src.1&&y==src.2{0}else{2}});
            if !pair {
                break;
            }
        }
    }
    check(lib, &d)?;
    Ok(d)
}
pub fn check(lib: &V, d: &V) -> Result<Vec<String>, String> {
    validate(d)?;
    play::validate_rules(d)?;
    let w = ix(&d["w"]);
    let h = ix(&d["h"]);
    let mut start = 0;
    let mut exit = 0;
    let mut warnings = vec![];
    if let Some(k) = d["player"]["ref"].as_str() {
        if !matches!(k,""|"EventIconQuestion") && !arr(&lib["sheets"]).iter().any(|a| a[0] == k)
            && !k
                .strip_prefix("img")
                .and_then(|n| n.parse::<usize>().ok())
                .is_some_and(|i| d["images"][i].is_string())
        {
            return Err(format!("主角形象不存在 {k}"));
        }
    }
    let mut ids = std::collections::HashSet::new();
    for row in arr(&d["mk17"]["db"]) {
        let k = st(&row["id"]);
        if !k.starts_with('d')
            || k[1..].parse::<u32>().is_err()
            || !ids.insert(k)
            || !matches!(st(&row["kind"]), "item" | "gear" | "sw" | "var")
        {
            return Err(format!("无效或重复的数据项 {k}"));
        }
    }
    for z in 0..maps(d) {
        for (i, c) in arr(layer(d, z)).iter().enumerate() {
            let t = st(&c["t"]);
            let loc = format!("地图 {} ({},{})", z + 1, i % w + 1, i / w + 1);
            if !c["breakable"].is_null() {
                play::obstacle_prompt(lib, d, c, i).map_err(|e| format!("{loc} {e}"))?;
            }
            if t == "customPickup" {
                if !arr(&d["mk17"]["db"])
                    .iter()
                    .any(|r| r["kind"] == "item" && r["id"] == c["itemId"])
                {
                    return Err(format!("{loc} 自定拾取需要绑定数据库道具"));
                }
                let k = st(&c["ref"]);
                if !arr(&lib["sheets"]).iter().any(|a| a[0] == k)
                    && !k
                        .strip_prefix("img")
                        .and_then(|n| n.parse::<usize>().ok())
                        .is_some_and(|i| d["images"][i].is_string())
                {
                    return Err(format!("{loc} 拾取图片不存在 {k}"));
                }
            }
            if !arrival_allowed(lib, t, st(&c["arrivalClip"])) {
                warnings.push(format!("{loc} 演出和物品不匹配，使用默认演出"))
            }
            if tile(lib, t).is_null() {
                return Err(format!("{loc} 未知类型 {t}"));
            }
            if t == "start" {
                start += 1
            }
            if t == "exit" {
                exit += 1
            }
            if t == "portal" || t == "lift" {
                let ok = (0..maps(d)).any(|j| {
                    (j == z) == (t == "portal")
                        && arr(layer(d, j)).iter().enumerate().any(|(k, b)| {
                            (j, k) != (z, i) && b["t"] == t && b["channel"] == c["channel"]
                        })
                });
                if !ok {
                    return Err(format!("{loc} 缺少同频道配对"));
                }
            }
            if c["route17"].is_object() {
                let a = &c["route17"];
                let (x, y) = (ix(&a["x"]), ix(&a["y"]));
                if a["mode"] == "fall" && !can_fall(d, z, a) {
                    return Err(format!("{loc} 坠落需要下层空闲通路作为落点"));
                }
                if t != "floor"
                    || ix(&a["z"]) >= maps(d)
                    || x >= w
                    || y >= h
                    || layer(d, ix(&a["z"]))[y * w + x]["t"] != "floor"
                    || !matches!(st(&a["mode"]), "walk" | "portal" | "fall")
                {
                    return Err(format!("{loc} 连接无效"));
                }
            }
            let ev = &c["event16"];
            if ev.is_object() {
                let k = st(&ev["id"]);
                if template(lib, k).is_none() {
                    return Err(format!("{loc} 未知模板 {k}"));
                }
                if entry(k)["group"] == "通用调查" {
                    warnings.push(format!("{loc} {k} 为通用调查占位"))
                }
                if arr(&ev["options"]).is_empty() {
                    return Err(format!("{loc} 缺少选项"));
                }
                for o in arr(&ev["options"]) {
                    let id = st(&o["next"]);
                    if !id.is_empty() && template(lib, id).is_none() {
                        return Err(format!("{loc} 未知后续事件 {id}"));
                    }
                }
            }
            let pages = arr(&c["pages17"]);
            let mut seen = std::collections::HashSet::new();
            for p in pages {
                if num(&p["id"]) <= 0
                    || !seen.insert(num(&p["id"]))
                    || arr(&p["options"]).is_empty()
                {
                    return Err(format!("{loc} 事件页编号或选项无效"));
                }
                for o in arr(&p["options"]) {
                    for field in ["yes", "no"] {
                        if num(&o[field]) != 0 && !pages.iter().any(|a| a["id"] == o[field]) {
                            return Err(format!("{loc} 分支指向不存在的事件页"));
                        }
                    }
                    for (data, write) in [
                        (&p["when"], false),
                        (&o["when"], false),
                        (&o["branch"], false),
                        (&o["do"], true),
                    ] {
                        for r in arr(data) {
                            let k = st(&r["key"]);
                            if !play::valid_key(d, k, write) {
                                return Err(format!("{loc} 未知变量 {k}"));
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
                                return Err(format!("{loc} 无效操作 {op}"));
                            }
                        }
                    }
                }
            }
        }
    }
    if start != 1 || (exit == 0 && d["quest"]["inProgress"] != true) {
        return Err(format!(
            "需要唯一出发点和至少一个出口，实际 {start} / {exit}"
        ));
    }
    Ok(warnings)
}
