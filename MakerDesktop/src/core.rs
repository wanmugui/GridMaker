fn arr(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
#[allow(dead_code)] fn list(v: &mut V) -> &mut Vec<V> {
    if !v.is_array() {
        *v = json!([])
    }
    v.as_array_mut().unwrap()
}
fn st(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn num(v: &V) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn ix(v: &V) -> usize {
    num(v).max(0) as usize
}
fn maps(d: &V) -> usize {
    arr(&d["others"]).len() + 1
}
fn layer(d: &V, z: usize) -> &V {
    let k = ix(&d["level"]);
    if z == k {
        &d["cells"]
    } else {
        &d["others"][if z > k { z - 1 } else { z }]
    }
}
fn layer_mut(d: &mut V, z: usize) -> &mut V {
    let k = ix(&d["level"]);
    if z == k {
        &mut d["cells"]
    } else {
        &mut d["others"][if z > k { z - 1 } else { z }]
    }
}
fn tile<'a>(lib: &'a V, t: &str) -> &'a V {
    arr(&lib["tiles"])
        .iter()
        .find(|a| a["id"] == t)
        .unwrap_or(&V::Null)
}
fn map_name(d: &V, z: usize) -> String {
    let n = st(&d["mk17"]["names"][z]);
    if n.is_empty() {
        format!("地图 {}", z + 1)
    } else {
        n.into()
    }
}
fn validate(d: &V) -> Result<(), String> {
    let w = ix(&d["w"]);
    let h = ix(&d["h"]);
    if d["v"] != 1
        || !(3..=18).contains(&w)
        || !(3..=16).contains(&h)
        || ix(&d["level"]) >= maps(d)
        || maps(d) > 12
        || !d["images"].is_array()
    {
        return Err("不是有效的格间工程".into());
    }
    for z in 0..maps(d) {
        let l = arr(layer(d, z));
        if l.len() != w * h || l.iter().any(|v| !v["t"].is_string()) {
            return Err("地图数据不完整".into());
        }
    }
    Ok(())
}

fn arrival_allowed(lib:&V, t:&str,clip:&str)->bool{
matches!(clip,""|"none") || tile(lib,t)["clip"]==clip ||
matches!((t,clip),("coin","EventEStateGetCoin"|"EventIconGetCoin")|("plate","EventStateSwitchTrigger_Press"))
}

fn indexed_sound(id:&str)->&'static str{
 static BANK:std::sync::OnceLock<V>=std::sync::OnceLock::new();
 st(&BANK.get_or_init(||serde_json::from_str(include_str!(concat!(env!("OUT_DIR"),"/sounds.json"))).unwrap())[id])
}
