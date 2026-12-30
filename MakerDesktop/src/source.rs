// Keep local state bindings separate from authored maps and the portable build.
fn binding(id: &str) -> &'static V {
    static SOURCE: std::sync::OnceLock<V> = std::sync::OnceLock::new();
    &SOURCE.get_or_init(|| {
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/npc-source.json"))).unwrap()
    })[id]
}
fn load_library() -> V {
    let mut lib: V =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/library.json"))).unwrap();
    for pair in list(&mut lib["events"]) {
        let ev = &mut pair[1];
        let record = binding(st(&ev["id"]));
        if record["useIdle"] != true {
            continue;
        }
        let id = &record["idle"]["id"];
        ev["ref"] = id.clone();
        ev["speak"] = id.clone();
        if ev["enter"] == "EventIcon_NPC_Unknown_Start" {
            ev["enter"] = json!("EventStatePlayerOn_Event")
        }
        for opt in list(&mut ev["options"]) {
            if opt["clip"] == "EventIcon_NPC_Unknown_Idle_Speak" {
                opt["clip"] = id.clone()
            }
        }
    }
    #[cfg(local_pack)]
    list(&mut lib["sheets"]).extend(serde_json::from_str::<Vec<V>>(include_str!(concat!(env!("OUT_DIR"), "/prophecy-clips.json"))).expect("invalid playback sheets"));
    board::install(&mut lib);
    lib
}
fn enrich_catalog(mut cat: V) -> V {
    for row in list(&mut cat["events"]) {
        let record = binding(st(&row["id"]));
        if record.is_null() {
            continue;
        }
        row["sourceData"] = record.clone();
        if record["useIdle"] != true {
            continue;
        }
        let id = &record["idle"]["id"];
        row["art"] = id.clone();
        row["speak"] = id.clone();
        if row["enter"] == "EventIcon_NPC_Unknown_Start" {
            row["enter"] = json!("EventStatePlayerOn_Event")
        }
        let entry = row["enter"].clone();
        for opt in list(&mut row["options"]) {
            if opt["clip"] == "EventIcon_NPC_Unknown_Idle_Speak" {
                opt["clip"] = id.clone()
            }
        }
        let clips = list(&mut row["animations"]);
        clips.retain(|a| {
            !st(&a["id"]).starts_with("EventIcon_NPC_Unknown")
                && a["id"] != "EventIcon_Battle_Elite"
        });
        clips.insert(0, record["idle"].clone());
        if entry == "EventStatePlayerOn_Event" && !clips.iter().any(|a| a["id"] == entry) {
            if let Some(anim) = record.get("arrival") {
                clips.push(anim.clone());
            }
        }
    }
    cat["boards"]=V::Array(board::rows());
    cat
}
