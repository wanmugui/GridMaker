use serde_json::{json, Value as V};
use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
};
include!("../core.rs");
#[path = "../play.rs"]
mod play;
#[path = "../scenes.rs"]
mod scenes;
/// 命令行工具只跑当前工程，不做旧版战役快照迁移（那份逻辑挂在编辑器的 project 模块上）。
mod project {
    use super::*;
    pub(crate) fn upgrade_snapshot_source(_doc: &V) -> Result<V, String> {
        Err("命令行不迁移旧版战役快照".into())
    }
    pub(crate) fn opening_index(i: usize) -> usize {
        i
    }
}
fn run() -> Result<V, String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let arg = |n: usize| args.get(n).map(String::as_str).unwrap_or("");
    let lib: V =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/library.json"))).unwrap();
    let cat = scenes::catalog();
    match arg(0){
 "search"=>{let q=arg(1).to_lowercase();let mut res=vec![];
 for kind in ["tiles","events"]{if !arg(2).is_empty()&&arg(2)!=kind{continue}
 for a in arr(&cat[kind]){if q.split_whitespace().all(|word|a.to_string().to_lowercase().contains(word)){
 res.push(json!({"id":a["id"],"category":a["group"],"label":a["label"].as_str().unwrap_or(st(&a["name"])),"source":a["source"]}));}}}
 return Ok(json!({"count":res.len(),"results":res}))},
 "describe"=>{let k=arg(1);let a=scenes::entry(k);if a.is_null(){return Err(format!("未知编号 {k}"))}return Ok(json!({"info":a,"defaults":scenes::cell(&lib,&json!(k))?}))},
 "build"|"check"|"play"=>{},
 _=>return Err("gridscene search 关键词 [tiles|events] | describe 编号 | build 场景.json 新工程.json | check 文件 | play 文件 R,R,1,L".into())
 }
    let mut input = String::new();
    if arg(1) == "-" {
        io::stdin()
            .read_to_string(&mut input)
            .map_err(|e| e.to_string())?;
    } else {
        input = fs::read_to_string(arg(1)).map_err(|e| e.to_string())?;
    }
    let data: V =
        serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let doc = if data["maps"].is_array() {
        scenes::build(&lib, &data)?
    } else {
        data
    };
    let warnings = scenes::check(&lib, &doc)?;
    let mut result = json!({"actors":play::roster(&doc),"ok":true,"title":doc["title"],"maps":maps(&doc),"warnings":warnings});
    if arg(0) == "check" {
        result["fields"] = play::fields(&doc);
    }
    if arg(0) == "build" {
        let path = arg(2);
        if !path.to_ascii_lowercase().ends_with(".json") {
            return Err("输出必须是新的 .json 文件".into());
        }
        let bytes = serde_json::to_vec_pretty(&doc).unwrap();
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        result["file"] = json!(path)
    }
    if arg(0) == "play" {
        let mut p = play::Play::new(&doc)?;
        let mut trace = vec![];
        let mut save = None;
        let w = ix(&doc["w"]);
        for (n, a) in arg(2).split(',').filter(|s| !s.is_empty()).enumerate() {
            let prev = p.stats.clone();
            let event = p.prompt.as_ref().map(|v| v["id"].clone());
            let from = [p.z + 1, p.pos % w + 1, p.pos / w + 1];
            if p.ended && !matches!(a, "BACK" | "LOAD") {
                return Err("本次试玩已经结束".into());
            }
            if a == "SAVE" {
                save = Some(p.snapshot(&doc))
            } else if a == "LOAD" {
                p = play::Play::restore(&doc, save.as_ref().ok_or("暂无快照")?)?
            } else if a == "BACK" {
                p.rewind()?
            } else if let Some(k) = a.strip_prefix("use:") {
                let v = arr(&doc["mk17"]["db"])
                    .iter()
                    .find(|v| v["id"] == k)
                    .ok_or("不存在的数据项")?;
                p.use_item(v)
            } else if let Ok(j) = a.parse::<usize>() {
                let prompt = p.prompt.clone().ok_or("没有待选事件")?;
                let o = arr(&prompt["options"])
                    .get(j.checked_sub(1).ok_or("选项从 1 开始")?)
                    .ok_or("选项越界")?;
                if !p.enabled(o) {
                    return Err(format!("选项 {j} 条件未满足"));
                }
                p.choose(o, n as f64)
            } else {
                if p.prompt.is_some() {
                    return Err(format!("第 {} 步需要先选择选项", n + 1));
                }
                let delta = match a {
                    "R" => 1,
                    "L" => -1,
                    "D" => w as isize,
                    "U" => -(w as isize),
                    "A" => 0,
                    _ => return Err(format!("未知动作 {a}")),
                };
                let before = p.get("steps");
                p.step((p.pos as isize + delta) as usize, n as f64, &lib);
                if delta != 0 && p.get("steps") == before {
                    return Err(format!("第 {} 步受阻：{}", n + 1, p.note));
                }
            }
            let mut delta = json!({});
            for k in prev.keys().chain(p.stats.keys()) {
                if prev.get(k) != p.stats.get(k) {
                    delta[k] = json!([prev.get(k), p.stats.get(k)])
                }
            }
            trace.push(json!({"action":a,"event":event,"from":from,"option":a.parse::<usize>().ok(),"delta":delta,"ending":p.ending,"clip":p.effect.0,"at":[p.z+1,p.pos%w+1,p.pos/w+1],"message":p.note,"sounds":std::mem::take(&mut p.sounds)}));
        }
        result["trace"] = V::Array(trace);
        result["televisions"] = json!(arr(layer(&p.d, p.z))
            .iter()
            .enumerate()
            .map(|(i, _)| json!({"x":i%w+1,"y":i/w+1,"fog":p.fogged(i),"height":p.elevation(i)}))
            .collect::<Vec<_>>());
        result["options"] = p.prompt.clone().unwrap_or(V::Null)["options"].clone();
        result["won"] = json!(p.ended && p.get("hp") > 0);
        result["ending_id"] = json!(p.ending);
        result["goals"] = json!(p.objectives());
        result["enabled"] = json!(arr(&result["options"])
            .iter()
            .map(|o| p.enabled(o))
            .collect::<Vec<_>>());
        result["stats"] = json!(p.stats);
    }
    Ok(result)
}
fn main() {
    match run() {
        Ok(r) => println!("{r}"),
        Err(e) => {
            println!("{}", json!({"ok":false,"error":e}));
            std::process::exit(1)
        }
    }
}
