use super::*;
pub fn rows() -> Vec<V> {
    let data: Vec<[String; 6]> = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/board.json"))).unwrap();
    data.into_iter().map(|[id,label,art,base,original,path]|{
 let hint=match base.as_str(){
 "talk"=>"外观模板，需填写对白或绑定事件页。未推断原任务分支。",
 "lift"|"portal"=>"设置同频道的另一端后可传送。",
 _=>"使用编辑器同类格的默认规则，未绑定原任务脚本。"
 };
 json!({"id":format!("board{id}"),"label":label,"art":art,"base":base,"group":"预言之下","source":id,"original":original,"path":path,"effect":hint,"hint":hint,"trigger":base})
 }).collect()
}
pub fn install(lib: &mut V) {
    list(&mut lib["sheets"]).push(json!([
        "EventIconHollowItem_Enhance",
        "HollowTV/Screen/EventIcon/EventIconHollowItem_Enhance.png",
        24,
        8,
        16,
        256,
        128,
        119,
        4096,
        1024
    ]));
    for mut row in rows() {
        let mut c = tile(lib, st(&row["base"]))["cell"].clone();
        if !c.is_object() {
            continue;
        }
        c["boardId"] = row["source"].clone();
        c["ref"] = row["art"].clone();
        if row["base"] == "talk" {
            c["name"] = row["label"].clone();
            c["text"] = json!("");
        }
        if row["base"] == "wall" {
            c["breakable"] = json!({"item":"","cost":0,"after":"floor"});
        }
        row["cell"] = c;
        list(&mut lib["tiles"]).push(row)
    }
}

#[cfg(all(test, local_pack))]
mod tests {
    use super::*;
    #[test]
    fn board_art_and_logic_stay_separate() {
        let lib = load_library();
        let mut keys = std::collections::HashSet::new();
        let mut overlap = 0;
        for row in arr(&scenes::catalog()["boards"]) {
            let id = st(&row["id"]);
            assert!(keys.insert(id));
            assert_eq!(scenes::entry(id), row);
            let c = scenes::cell(&lib, &row["id"]).unwrap();
            assert_eq!(c["ref"], row["art"]);
            assert_eq!(c["t"], row["base"]);
            let sheet = arr(&lib["sheets"])
                .iter()
                .find(|a| a[0] == c["ref"])
                .unwrap();
            assert!(
                std::path::Path::new("..").join(st(&sheet[1])).is_file(),
                "{id}"
            );
            if scenes::template(&lib, &format!("AutoEvent{}", st(&row["source"]))).is_some() {
                overlap += 1;
            }
        }
        assert_eq!((keys.len(), overlap), (75, 49));
        let spec = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/board-demo.scene.json"))).unwrap();
        let d = scenes::build(&lib, &spec).unwrap();
        let mut r = play::Play::new(&d).unwrap();
        r.step(20, 0., &lib);
        let o = r.prompt.clone().unwrap();
        assert!(r.enabled(&o["options"][0]));
        assert!(!r.enabled(&o["options"][1]));
        r.choose(&o["options"][0], 1.);
        for i in 21..=25 {
            r.step(i, 2., &lib);
        }
        assert!(r.ended);
    }
}
