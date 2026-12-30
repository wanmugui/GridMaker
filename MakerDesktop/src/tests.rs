use super::*;
fn lib() -> V {
    load_library()
}
fn select(r: &mut Play, i: usize) {
    let o = r.prompt.as_ref().unwrap()["options"][i].clone();
    assert!(r.enabled(&o));
    r.choose(&o, 1.0)
}
#[test]
fn demo_branch_and_connections() {
    let l = lib();
    let d = &l["maps"][0];
    let mut r = Play::new(d).unwrap();
    r.step(19, 0., &l);
    select(&mut r, 0);
    assert_eq!(r.get("d4"), 2);
    assert_eq!(r.get("d3"), 2);
    r.step(20, 0., &l);
    r.step(21, 0., &l);
    select(&mut r, 0);
    assert_eq!(r.get("d1"), 1);
    assert!(!r.power(1));
    select(&mut r, 0);
    assert_eq!(r.get("d3"), 0);
    assert_eq!(r.get("d1"), 2);
    select(&mut r, 0);
    assert!(r.power(1));
    assert_eq!(r.get("d2"), 1);
    for j in 22..=26 {
        r.step(j, 1., &l)
    }
    assert_eq!((r.z, r.pos), (1, 18));
    r.step(19, 2., &l);
    r.step(18, 2., &l);
    assert_eq!((r.z, r.pos), (0, 26));
    for i in [25, 24, 33] {
        r.step(i, 3., &l)
    }
    assert_eq!((r.z, r.pos), (1, 28));
    for j in [19, 20, 21, 22, 23, 24, 25, 26] {
        r.step(j, 4., &l)
    }
    assert!(r.ended);
    assert_eq!(Play::new(d).unwrap().get("d1"), 0);
}
#[test]
fn unavailable_choice_and_inventory() {
    let l = lib();
    let mut r = Play::new(&l["maps"][0]).unwrap();
    r.step(19, 0., &l);
    select(&mut r, 1);
    r.step(20, 0., &l);
    r.step(21, 0., &l);
    let o = r.prompt.as_ref().unwrap()["options"][0].clone();
    assert!(!r.enabled(&o));
    select(&mut r, 1);
    r.use_item(&l["maps"][0]["mk17"]["db"][3]);
    assert_eq!(r.get("d4"), 2);
    r.step(21, 0., &l);
    assert!(r.enabled(&o));
    select(&mut r, 0);
    assert_eq!(r.get("d3"), 1);
}
#[test]
fn preserves_unknown_project_fields() {
    let l = lib();
    for (i, m) in arr(&l["maps"]).iter().enumerate() {
        let mut d = m.clone();
        d["extra"] = json!({"custom":true});
        d["cells"][0]["extension"] = json!([1, 2, 3]);
        let path =
            std::env::temp_dir().join(format!("GridMaker-{}-{}.json", std::process::id(), i));
        assert!(!path.exists());
        save_file(&d, &path).unwrap();
        assert_eq!(load_file(&path).unwrap(), d);
        d["title"] = json!("再保存");
        save_file(&d, &path).unwrap();
        assert_eq!(load_file(&path).unwrap(), d);
        fs::remove_file(&path).unwrap();
    }
}
#[test]
fn boxes_and_plates() {
    let l = lib();
    let mut r = Play::new(&l["maps"][2]).unwrap();
    r.step(11, 0., &l);
    assert!(r.power(1));
    r.step(20, 0., &l);
    assert_eq!(r.pos, 20)
}
#[test]
fn no_partial_deductions() {
    let l = lib();
    let r = Play::new(&l["maps"][0]).unwrap();
    let o = json!({"do":[{"key":"money","op":"add","n":5},{"key":"d3","op":"sub","n":1}]});
    assert!(!r.enabled(&o));
    assert_eq!(r.get("money"), 0);
}
#[test]
fn map_resize_and_new() {
    let l = lib();
    let d = &l["maps"][0];
    let larger = resized(d, &l, 12, 7, false);
    validate(&larger).unwrap();
    assert_eq!(
        layer(&larger, 0)[2 * 12 + 3]["pages17"],
        layer(d, 0)[21]["pages17"]
    );
    assert_eq!(arr(layer(&larger, 1)).len(), 84);
    let smaller = resized(d, &l, 6, 5, false);
    assert!(!layer(&smaller, 1)[12]["route17"].is_object());
    let empty = resized(&l["maps"][1], &l, 3, 3, true);
    validate(&empty).unwrap();
    assert_eq!(Play::new(&empty).unwrap().pos, 0);
    assert_eq!(empty["cells"][8]["t"], "exit");
}
#[test]
fn handoff_fixture() {
    let Some(path) = std::env::var_os("GRIDMAKER_FIXTURE") else {
        return;
    };
    let l = lib();
    let mut d = resized(&l["maps"][0], &l, 10, 6, false);
    d["title"] = json!("夜班检票口 · 桌面版互通测试");
    d["cells"][0]["bg"] = l["bg"][1][2].clone();
    save_file(&d, Path::new(&path)).unwrap();
}

#[test]
#[cfg(local_pack)]
fn catalog_roundtrip() {
    let l = lib();
    let cat = scenes::catalog();
    let d = scenes::build(&l, &json!({"maps":[{"rows":["###","S.E","###"]}]})).unwrap();
    let mut ids = std::collections::HashSet::new();
    for row in arr(&cat["tiles"]).iter().chain(arr(&cat["events"])) {
        let id = st(&row["id"]);
        assert!(ids.insert(id));
        assert_eq!(scenes::entry(id), row);
        let c = scenes::cell(&l, &row["id"]).unwrap();
        for a in arr(&row["animations"]) {
            assert!(a["present"] == true && ix(&a["frames"]) > 0, "{id} {a}")
        }
        if row["options"].is_array() {
            let mut r = Play::new(&d).unwrap();
            layer_mut(&mut r.d, 0)[4] = c;
            r.step(4, 0., &l);
            let p = r.prompt.as_ref().unwrap();
            assert_eq!(p["id"], id);
            assert_eq!(arr(&p["options"]).len(), arr(&row["options"]).len());
            for (o, desc) in arr(&p["options"]).iter().zip(arr(&row["options"])) {
                assert_eq!(o["label"], desc["label"]);
                assert_eq!(o["type"], desc["kind"]);
                assert_eq!(o["clip"], desc["clip"]);
            }
        } else {
            assert_eq!(c["t"], id);
        }
    }
    assert_eq!(ids.len(), 1036);
}
#[test]
#[cfg(local_pack)]
fn sample_power() {
    let l = lib();
    let s: V = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/旧站重启.json"))).unwrap();
    let d = scenes::build(&l, &s).unwrap();
    for option in [0, 1] {
        let mut r = Play::new(&d).unwrap();
        r.step(11, 0., &l);
        select(&mut r, 0);
        r.step(12, 1., &l);
        select(&mut r, option);
        if option == 0 {
            select(&mut r, 0)
        }
        r.step(13, 2., &l);
        assert_eq!(r.pos, 13 - option);
        assert_eq!(r.get("d2"), 1 - option as i64);
    }
}

#[test]
fn elevation_visibility_channel_and_motion() {
    let l = lib();
    let d=scenes::build(&l,&json!({"radius":1,"maps":[{"rows":["#####","SAB.E","#####"]}],"legend":{"A":"lever","B":{"id":"floor","heightMode":"signal","liftChannel":1}}})).unwrap();
    let mut r = Play::new(&d).unwrap();
    assert!(r.fogged(7));
    assert!(r.elevation(7) < r.elevation(6));
    r.step(6, 0., &l);
    assert!(!r.fogged(7));
    assert!(r.elevation(7) > 0.);
    r.stats.insert("ch1".into(), 0);
    assert!(r.elevation(7) < 0.);
    r.step(5,1.,&l);
    assert_eq!(r.pos,5);
    assert!(!r.fogged(7), "走远后已探索格仍然可见");
    assert!(r.fogged(8));
    let restored:Play=serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
    assert!(!restored.fogged(7));
    assert!(restored.fogged(8));
    let mut tv = tv::Stage::new(&Context::default());
    let a = tv.height(0, 7, -0.32, 0.);
    assert_eq!(tv.height(0, 7, 0.18, 1.), a);
    let b = tv.height(0, 7, 0.18, 1.19);
    assert!(b > a && b < 0.18);
    assert!((tv.height(0, 7, 0.18, 1.4) - 0.18).abs() < 0.001);
}

#[test]
#[cfg(local_pack)]
fn light_geometry_budget() {
    let ctx = Context::default();
    let mut tv = tv::Stage::new(&ctx);
    let mut count = |light, phase, offset| {
        tv.light = light;
        let frame = ctx.run(Default::default(), |ctx| {
            tv.draw(
                &ctx.layer_painter(LayerId::background()),
                Rect::from_center_size(pos2(240., 200.), vec2(120., 108.)),
                None,
                phase,
                offset,
                0.,
            );
        });
        frame
            .shapes
            .iter()
            .map(|s| {
                if let Shape::Mesh(m) = &s.shape {
                    m.indices.len() / 3
                } else {
                    0
                }
            })
            .sum::<usize>()
    };
    assert_eq!(count(false, 0., Vec2::ZERO), 420);
    assert_eq!(count(true, 0., Vec2::ZERO), 440);
    assert_eq!(count(true, 1., vec2(1., 0.)), 568);
    assert_eq!(count(true, 1., Vec2::ZERO), 1296);
}

#[test]
#[cfg(local_pack)]
fn avatar_project_and_runtime() {
    let l = lib();
    let s = json!({"player":{"ref":"Avocaboo_Idle","name":"向导"},"maps":[{"rows":["###","S..","###"]},{"rows":["###","..E","###"]}],"links":[{"from":[1,2,2],"to":[2,1,2]}]});
    let mut d = scenes::build(&l, &s).unwrap();
    let mut r = Play::new(&d).unwrap();
    r.step(4, 1., &l);
    assert_eq!(r.z, 1);
    assert_eq!(avatar::key(&r.d), "Avocaboo_Idle");
    assert!(layer(&r.d, 0)[3]["ref"].is_null());
    let bytes = include_bytes!("../../HollowTV/TVTextures/Hollow_BaseUnit_TV_01_01_D.png");
    avatar::import(&mut d, bytes, "test.png").unwrap();
    d["player"]["cols"] = json!(2);
    d["player"]["frames"] = json!(2);
    assert_eq!(avatar::crop(&d, 0.1).min.x, 0.5);
    let path = std::env::temp_dir().join(format!("GridMaker-avatar-{}.json", std::process::id()));
    assert!(!path.exists());
    save_file(&d, &path).unwrap();
    let restored = load_file(&path).unwrap();
    fs::remove_file(path).unwrap();
    assert_eq!(restored, d);
    scenes::check(&l, &restored).unwrap();
    let mut r = Play::new(&restored).unwrap();
    r.step(4, 1., &l);
    assert_eq!(r.z, 1);
    assert!(avatar::key(&r.d).starts_with("img"));
    assert!(avatar::import(&mut d, b"invalid", "bad.png").is_err());
}

#[test]
#[cfg(local_pack)]
fn pickup_sequence() {
    let l = lib();
    let d = scenes::build(
        &l,
        &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/拾取与主角复位.json"))).unwrap(),
    )
    .unwrap();
    let mut r = Play::new(&d).unwrap();
    assert_eq!(layer(&r.d, 0)[12]["ref"], "Item_Collect_Coin");
    for clip in [
        "EventStateSwitchState_Press",
        "EventStateGetCoin",
        "EventStateGetStar",
        "EventStateGetKey",
        "EventEStateGetCoin",
    ] {
        r.step(r.pos + 1, 1., &l);
        assert_eq!(r.effect.0, clip);
        assert_eq!(avatar::key(&r.d), "Avocaboo_Idle");
    }
    assert_eq!(layer(&r.d, 0)[11]["t"], "lever");
    assert_eq!(layer(&r.d, 0)[12]["t"], "floor");
    assert_eq!(r.get("money"), 2);
    assert_eq!(r.get("stars"), 1);
    assert_eq!(r.get("chips"), 0);
}

#[test]
fn crystal_scene_never_grants_a_pickup() {
    let l = lib();
    assert!(scenes::cell(&l, &json!({"id":"chip","arrivalClip":"EventStateGetStar"})).is_err());
    let d=scenes::build(&l,&json!({"legend":{"C":"chip","X":"erosionCrystal"},"maps":[{"rows":["#####","SCX.E","#####"]}]})).unwrap();
    let mut r = Play::new(&d).unwrap();
    r.step(6, 1., &l);
    assert_eq!(r.effect.0, "EventIconHollowItemChip");
    assert_eq!(r.get("chips"), 1);
    r.step(7, 2., &l);
    assert_eq!(
        r.prompt.as_ref().unwrap()["ref"],
        "EventIconStory01_ActivatedCrystal"
    );
    select(&mut r, 0);
    assert_eq!(r.get("chips"), 1);
    assert_eq!(r.get("stars"), 0);
    assert_eq!(layer(&r.d, 0)[7]["t"], "erosionCrystal");
}

#[test]
#[cfg(local_pack)]
fn custom_pickup_inventory() {
    let l = lib();
    let mut s: V = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/自定举物.json"))).unwrap();
    let d = scenes::build(&l, &s).unwrap();
    let mut r = Play::new(&d).unwrap();
    for i in 11..=13 {
        r.step(i, 1., &l)
    }
    assert_eq!(r.get("d1"), 1);
    assert_eq!(r.held_item, "EventIconHollowProp_Key");
    r.step(14, 2., &l);
    assert!(r.held_item.is_empty());
    assert_eq!(r.get("chips"), 1);
    r.step(13, 3., &l);
    assert_eq!(r.get("d1"), 1);
    s["legend"]["C"]["itemId"] = json!("d2");
    assert!(scenes::build(&l, &s).is_err());
}

#[test]
#[cfg(local_pack)]
fn audio_events_music_and_frame_markers() {
    let l = lib();
    let d = scenes::build(
        &l,
        &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/夜间中继站.json"))).unwrap(),
    )
    .unwrap();
    let mut r = Play::new(&d).unwrap();
    let mut a = audio::Audio::new(Path::new(".."));
    a.quiet = true;
    a.sync(&mut r, None, &l);
    r.step(1, 0., &l);
    a.sync(&mut r, None, &l);
    r.step(9, 0., &l);
    a.sync(&mut r, None, &l);
    r.step(10, 1., &l);
    for t in [0., 0.1, 0.65, 0.72, 2.1] {
        a.sync(&mut r, Some(("EventStateGetCoin", 1., t)), &l)
    }
    assert_eq!(
        a.heard,
        [
            "night-line.wav",
            indexed_sound("block"),
            "step.wav",
            indexed_sound("switch"),
            "step.wav",
            indexed_sound("coin"),
            "spark.wav"
        ]
    );
    for i in [11, 12, 9] {
        r.step(i, 2., &l);
        a.sync(&mut r, None, &l)
    }
    assert_eq!(r.z, 1);
    assert_eq!(a.heard.iter().filter(|s| *s == "relay.wav").count(), 1);
    select(&mut r, 0);
    a.sync(&mut r, None, &l);
    assert_eq!(a.heard.last().unwrap(), "confirm.wav");
    r.step(10, 3., &l);
    a.sync(&mut r, None, &l);
    assert_eq!(a.heard.last().unwrap(), "push.wav");
    r.d["audio"]["muted"] = json!(true);
    let n = a.heard.len();
    r.step(11, 4., &l);
    a.sync(&mut r, None, &l);
    assert_eq!(a.heard.len(), n);
    a.stop();
}
#[test]
#[cfg(local_pack)]
fn decode_bank_and_mix_offline() {
    use rodio::{Decoder, Sink};
    use std::io::BufReader;
    let decode = |s: &str| {
        Decoder::new(BufReader::new(
            fs::File::open(Path::new("../Audio").join(s)).unwrap(),
        ))
        .unwrap()
    };
    for (k, _) in audio::CUES {
        assert!(decode(indexed_sound(k)).any(|x| x != 0));
    }
    for k in ["night-line.wav", "relay.wav"] {
        assert!(decode(k).any(|x| x != 0));
    }
    let (s, mut out) = Sink::new_idle();
    s.append(decode("coin.wav"));
    s.set_volume(0.5);
    assert!(out.by_ref().take(2000).any(|x| x.abs() > 0.01));
    s.stop();
    assert!(out.skip(3000).take(2048).all(|x| x == 0.));
}

#[test]
#[ignore = "requires an installed audio output"]
#[cfg(local_pack)]
fn silent_output_device() {
    use rodio::{Decoder, OutputStream, Sink};
    let (_device, handle) = OutputStream::try_default().expect("默认音频设备不可用");
    let bg = Sink::try_new(&handle).unwrap();
    let fx = Sink::try_new(&handle).unwrap();
    bg.set_volume(0.);
    fx.set_volume(0.);
    let open =
        |k: &str| std::io::BufReader::new(fs::File::open(Path::new("../Audio").join(k)).unwrap());
    bg.append(Decoder::new_looped(open(indexed_sound("music"))).unwrap());
    fx.append(Decoder::new(open(indexed_sound("step"))).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert!(!bg.empty() && fx.empty());
    bg.stop();
}

#[test]
#[cfg(local_pack)]
fn indexed_audio_inventory() {
    use rodio::Decoder;
    let bank: V = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/audio-bank.json"))).unwrap();
    let mut kinds = [0; 3];
    for row in arr(&bank) {
        let k = st(&row["file"]);
        if k.is_empty() {
            kinds[2] += 1;
            continue;
        }
        kinds[usize::from(row["kind"] == "BGM")] += 1;
        let f = fs::File::open(Path::new("../Audio").join(k)).unwrap();
        let mut decoder = Decoder::new(std::io::BufReader::new(f)).unwrap();
        assert!(decoder.next().is_some(), "{k}");
    }
    assert_eq!(kinds, [579, 11, 13]);
    for (id, _) in audio::CUES {
        assert!(arr(&bank)
            .iter()
            .any(|v| v["file"] == indexed_sound(id) && v["kind"] == "SFX"))
    }
    assert!(indexed_sound("step").contains("_Maze_Move_690052580."));
}

#[test]
#[cfg(local_pack)]
fn quest_aliases_and_conditional_ending() {
    let l = lib();
    let mut spec = json!({
        "maps":[{"rows":["#####","Sab.E","#####"]}],
        "legend":{"a":"AutoEvent102070120","b":"AutoEvent102070146"},
        "quest":{"actors":[{"id":"hero","aliases":["AutoEvent102070120","AutoEvent102070146"]}],
          "endings":[{"id":"team","when":[{"key":"friend:hero","op":"eq","n":1}]}]}
    });
    let d = scenes::build(&l, &spec).unwrap();
    let mut p = Play::new(&d).unwrap();
    p.step(6, 0., &l);
    assert_eq!(p.get("actor:hero"), 1);
    select(&mut p, 0);
    p.step(7, 1., &l);
    assert!(!p.enabled(&p.prompt.as_ref().unwrap()["options"][0]));
    assert_eq!(p.get("friends"), 1);
    assert_eq!(p.get("actor:hero"), 2);
    let snapshot = p.snapshot(&d);
    let mut changed = d.clone();
    changed["title"] = json!("changed");
    assert!(Play::restore(&changed, &snapshot).is_err());
    spec["quest"]["actors"][0]["aliases"][1] = json!("hero");
    assert!(scenes::build(&l, &spec).is_err());
}
#[test]
fn quest_rng_and_terrain_rewind() {
    let l = lib();
    let mut spec = json!({"maps":[{"rows":["####","Sa#E","####"]}],"quest":{"seed":33},
        "legend":{"a":{"id":"normal","pages":[{"options":[{"label":"open","type":"抽奖","terrain":[{"z":1,"x":3,"y":2}]}]}]}}});
    let d = scenes::build(&l, &spec).unwrap();
    let mut p = Play::new(&d).unwrap();
    p.step(5, 0., &l);
    let saved = p.snapshot(&d);
    select(&mut p, 0);
    let expected = p.stats.clone();
    assert_eq!(p.d["cells"][6]["t"], "floor");
    p.rewind().unwrap();
    assert_eq!(p.d["cells"][6]["t"], "wall");
    assert_eq!(p.seed, 33);
    select(&mut p, 0);
    assert_eq!(p.stats, expected);
    let mut restored = Play::restore(&d, &saved).unwrap();
    select(&mut restored, 0);
    assert_eq!(restored.stats, expected);
    spec["legend"]["a"]["pages"][0]["options"][0]["terrain"][0]["x"] = json!(4);
    assert!(scenes::build(&l, &spec).is_err());
}
#[test]
#[cfg(local_pack)]
fn quest_local_animation_pixels() {
    let l = lib();
    let mut ids = std::collections::BTreeSet::new();
    for a in arr(&scenes::catalog()["events"])
        .iter()
        .filter(|a| st(&a["task"]).contains("预言之下"))
    {
        let v = scenes::template(&l, st(&a["id"])).unwrap();
        for k in ["ref", "enter", "speak", "finish"] {
            ids.insert(st(&v[k]));
        }
        for o in arr(&v["options"]) {
            ids.insert(st(&o["clip"]));
        }
    }
    ids.remove("");
    assert!(ids.len() >= 11);
    for k in ids {
        let sheet = arr(&l["sheets"]).iter().find(|a| a[0] == k).unwrap();
        let img = image::open(Path::new("..").join(st(&sheet[1])))
            .unwrap()
            .into_rgba8();
        let (w, h, cols, n) = (ix(&sheet[5]), ix(&sheet[6]), ix(&sheet[4]), ix(&sheet[7]));
        let frame = |i: usize| {
            image::imageops::crop_imm(
                &img,
                (ix(&sheet[11]) + i % cols * w) as u32,
                (ix(&sheet[12]) + i / cols * h) as u32,
                w as u32,
                h as u32,
            )
            .to_image()
        };
        let first = frame(0);
        assert!((1..n).any(|i| frame(i) != first), "static {k}");
    }
}

#[test]
fn portable_quest_routes() {
    let l = lib();
    let d = scenes::build(
        &l,
        &serde_json::from_str(include_str!("../example.json")).unwrap(),
    )
    .unwrap();
    for (choice, ending) in [(0, "together"), (1, "alone")] {
        let mut r = Play::new(&d).unwrap();
        r.step(6, 0., &l);
        select(&mut r, choice);
        r.step(7, 1., &l);
        r.step(8, 2., &l);
        select(&mut r, 1);
        r.step(9, 3., &l);
        assert!(!r.ended);
        r.step(8, 4., &l);
        select(&mut r, 0);
        r.step(9, 5., &l);
        assert_eq!(r.ending, ending);
    }
}

#[cfg(local_pack)]
#[test]
fn local_event_choices_and_source_keys() {
    let l = lib();
    let mut total = 0;
    let mut count = 0;
    let mut key_count = 0;
    for record in arr(&scenes::catalog()["events"])
        .iter()
        .filter(|v| v["task"] == "预言之下")
    {
        let id = st(&record["id"]);
        let d = scenes::build(
            &l,
            &json!({"maps":[{"rows":["###","SaE","###"]}],"legend":{"a":id}}),
        )
        .unwrap();
        count += 1;
        let source = &record["sourceData"];
        key_count += arr(&source["keys"]).len();
        if source["useIdle"] == true {
            assert_eq!(d["cells"][4]["ref"], source["skins"]["Default"]["Idle"]);
        }
        for (j, option) in arr(&record["options"]).iter().enumerate() {
            let mut p = Play::new(&d).unwrap();
            p.step(4, 0., &l);
            let selected = p.prompt.as_ref().unwrap()["options"][j].clone();
            if option["kind"] == "支援" || option["kind"] == "交易" {
                assert!(!p.enabled(&selected));
                p.stats.insert(
                    if option["kind"] == "交易" {
                        "money".into()
                    } else {
                        "friends".into()
                    },
                    1,
                );
            }
            select(&mut p, j);
            let exit = option["kind"] == "离开";
            assert_eq!(p.get(&format!("doneEvent:{id}")), if exit { 0 } else { 1 });
            assert_eq!(p.get(&format!("seenEvent:{id}")), 1);
            assert_eq!(p.effect.0, st(&option["clip"]));
            if exit {
                assert_eq!(p.d["cells"][4]["event16"]["id"], id)
            }
            total += 1;
        }
    }
    assert_eq!((count, total), (69, 155));
    if key_count > 0 {
        assert_eq!(key_count, 1578)
    }
}
#[cfg(local_pack)]
#[test]
fn text_key_dialogue_and_support() {
    let l = lib();
    let id = "AutoEvent102070120";
    let mut d=scenes::build(&l,&json!({"maps":[{"rows":["####","SabE","####"]}],"legend":{"a":id,"b":"AutoEvent102070105"}})).unwrap();
    let event = &d["cells"][5]["event16"];
    let key = st(&event["key"]).to_string();
    d["quest"]["texts"] = json!({key:"样例开场","AutoEvent102070120_30":"样例交友","AutoEvent102070105_35":"样例支援"});
    let mut p = Play::new(&d).unwrap();
    p.step(5, 0., &l);
    assert_eq!(p.prompt.as_ref().unwrap()["text"], "样例开场");
    select(&mut p, 0);
    assert_eq!(p.note, "样例交友");
    p.step(6, 1., &l);
    select(&mut p, 0);
    assert!(p.note.contains("热望") && p.note.contains("样例支援"));
}

#[cfg(local_pack)]
#[test]
fn database_pickup_brush(){
 let ctx=Context::default();
 let mut m=Maker::new(&ctx, None).unwrap();
 m.d=scenes::build(&m.lib,&json!({"maps":[{"rows":["#####","S...E","#####"]}],"db":[{"kind":"item","name":"饮料","id":"d1","energy":40,"init":0,"quickIcon":3}]})).unwrap();
 m.z=0;
 m.tool=Tool::Tile;
 m.paint="item:d1".into();
 m.paint_at(6);
 layer_mut(&mut m.d,0)[6]["amount"]=json!(3);
 m.d["mk17"]["db"][0]["quickIcon"]=json!(4);
 let (art,_,label)=details::visual(&m.d,0,&layer(&m.d,0)[6],tile(&m.lib,"customPickup"),6,0.);
 assert_eq!(art,"ActivePropsSkill04");
 assert_eq!(label,"饮料 ×3");
 scenes::check(&m.lib,&m.d).unwrap();
 let mut p=Play::new(&m.d).unwrap();
 p.step(6,0.,&m.lib);
 assert_eq!(p.held_item,art);
 assert_eq!(p.get("d1"),3);
 p.step(7,1.,&m.lib);
 p.step(6,2.,&m.lib);
 assert_eq!(p.get("d1"),3);
 p.use_item(&m.d["mk17"]["db"][0]);
 assert_eq!((p.get("d1"),p.get("energy")),(2,40));
}

#[test]
#[cfg(local_pack)]
fn prophecy_first_clip() {
    let l = lib();
    let d = toolbar::decode_level(&l, include_str!(concat!(env!("OUT_DIR"), "/prophecy-01.scene.json"))).unwrap();
    for (choices, expected) in [([1,2,3,3,2], [2,3,3]), ([1;5], [6,1,1])] {
        let mut p = Play::new(&d).unwrap();
        for i in 43..=48 { p.step(i,0.,&l); }
        for n in [1,1,1,1,1,2,1,1,1,1,1,1] { select(&mut p,n-1); }
        for (i, n) in choices.into_iter().enumerate() {
            assert_eq!(p.prompt.as_ref().unwrap()["footer"], format!("剩余点数：{}",5-i));
            assert_eq!(p.get("d5"),0);
            select(&mut p,n-1);
        }
        assert_eq!(p.get("points"),0);
        assert_eq!(["d1","d2","d3"].map(|k|p.get(k)),expected);
        for _ in 0..3 { select(&mut p,0); }
        assert_eq!(p.get("d5"),1);
        for i in [61,74,87] { p.step(i,0.,&l); }
        assert!(p.ended);
    }
}
#[test]
#[cfg(local_pack)]
fn journey_branches() {
    let l = lib();
    let d = toolbar::decode_level(&l, include_str!(concat!(env!("OUT_DIR"), "/journey.scene.json"))).unwrap();
    for (ally, ending, count) in [("eternal","friends",8), ("anger","home",1)] {
        let mut p = Play::new(&d).unwrap();
        for (i, k) in include_str!(concat!(env!("OUT_DIR"), "/journey.route.txt")).trim().split(',').enumerate() {
            let k = if ally == "anger" && matches!(i,78|132|147|180|203|218|224|290) { "2" } else { k };
            let old = (p.z,p.pos);
            let w = ix(&d["w"]);
            match k {
                "R" => p.step(p.pos + 1,0.,&l),
                "L" => p.step(p.pos - 1,0.,&l),
                "D" => p.step(p.pos + w,0.,&l),
                "U" => p.step(p.pos - w,0.,&l),
                _ => select(&mut p,k.parse::<usize>().unwrap()-1),
            }
            if i == 34 { assert_eq!(p.get("d11"),0); }
            if i == 52 { assert_eq!(p.get("money"),324); }
            if p.z != old.0 {
                let loc = (p.z,p.pos);
                p.rewind().unwrap();
                assert_eq!((p.z,p.pos),old);
                p.step(if old.0==0 {old.1-1} else {old.1+1},0.,&l);
                assert_eq!((p.z,p.pos),loc);
                p = Play::restore(&d,&p.snapshot(&d)).unwrap();
            }
        }
        assert!(p.ended);
        assert_eq!(p.ending,ending);
        assert_eq!(p.get(&format!("friend:{ally}")),1);
        assert_eq!(p.get("friends"),count);
        assert_eq!(p.get("d21"),1250);
        assert_eq!(p.get("d26"),5);
        assert_eq!(p.get("d28"),0);
        assert_eq!(p.get("d29"),3);
    }
}
#[test]
#[cfg(local_pack)]
fn manual_combat_preserves_turns_and_pays_once() {
    let l = lib();
    let d = toolbar::decode_level(&l,include_str!(concat!(env!("OUT_DIR"), "/journey.scene.json"))).unwrap();
    let mut p = Play::replay(&d,&l,include_str!(concat!(env!("OUT_DIR"), "/journey.route.txt")),354).unwrap();
    assert!(p.prompt.is_some());
    let opt = json!({"label":"攻击","enemy":{"rounds":true,"hp":2500,"attack":510},"coins":27});
    let gold=p.get("money");
    let hp=p.get("hp");
    p.choose(&opt,0.);
    assert_eq!(p.get("money"),gold);
    assert!(p.get("hp")<hp);
    assert_eq!(p.enemy_health(&opt),2500-p.get("attack"));
    p=Play::restore(&d,&p.snapshot(&d)).unwrap();
    let first=p.enemy_health(&opt);
    let quick=json!({"enemy":{"hp":2500,"attack":510},"coins":27});
    assert_eq!(p.enemy_health(&quick),first);
    p.choose(&quick,0.);
    assert_eq!(p.get("money"),gold+27);
    assert_eq!(p.get("turns"),3);
    p.choose(&quick,0.);
    assert_eq!(p.get("money"),gold+27);
}

#[test]
#[cfg(local_pack)]
fn journey_checkpoints_and_manual_route() {
    let l = lib();
    let d = toolbar::decode_level(&l, include_str!(concat!(env!("OUT_DIR"), "/journey.scene.json"))).unwrap();
    let fast = include_str!(concat!(env!("OUT_DIR"), "/journey.route.txt")).trim();
    let manual = include_str!(concat!(env!("OUT_DIR"), "/journey.manual.txt")).trim();
    for (step, _) in toolbar::JOURNEY_STOPS {
        let p = Play::replay(&d, &l, fast, step).unwrap();
        assert!(!p.ended && p.sounds.is_empty());
        assert_eq!(p.prompt.is_some(),matches!(step,31|36|77|387));
    }
    let a = Play::replay(&d,&l,fast,fast.split(',').count()).unwrap();
    let b = Play::replay(&d,&l,manual,manual.split(',').count()).unwrap();
    assert!(a.ended && b.ended);
    assert_eq!(a.stats,b.stats);
    assert_eq!(a.ending,b.ending);
}
#[test]
#[cfg(local_pack)]
fn prophecy_script_reaches_first_growth() {
    let l=lib();
    let d=toolbar::decode_level(&l,include_str!(concat!(env!("OUT_DIR"), "/prophecy.scene.json"))).unwrap();
    let route=include_str!(concat!(env!("OUT_DIR"), "/prophecy.route.txt"));
    let at=|i| Play::replay(&d,&l,route,i).unwrap();
    for (n,stamp) in [(6,14.3),(10,19.),(25,55.),(31,77.),(41,97.5),(47,114.),(50,120.5),(63,145.)] {
        assert_eq!(at(n).prompt.unwrap()["sourceTime"].as_f64(),Some(stamp));
    }
    assert_eq!(at(26).note,"力量已提升\n力量：1=>2\n攻击：5=>6\n暴击伤害：150%=>151%");
    let v=at(43);
    assert!(!v.enabled(&v.prompt.as_ref().unwrap()["options"][0]));
    assert_eq!(at(50).get("d11"),26);
    assert_eq!(at(52).get("hp"),34);
    let growth=at(63);
    assert_eq!(growth.get("hp"),10);
    assert_eq!(growth.get("money"),324);
    let p=at(65);
    assert!(!p.ended && p.prompt.is_none());
    for (step, hp, coins, attack) in [
        (73,26,324,6),(87,43,904,6),(97,19,1690,6),(116,38,2270,6),
        (142,59,2850,6),(148,59,600,8),(158,41,948,8),(179,41,948,8),
        (189,31,1344,8),(198,27,2004,13),(205,24,2004,13),(218,14,2400,15),
    ] {
        let v=at(step);
        assert!(v.prompt.is_some(),"step {step}");
        assert_eq!(["hp","money","attack"].map(|k|v.get(k)),[hp,coins,attack],"step {step}");
    }
    let room=at(248);
    let opts=&room.prompt.as_ref().unwrap()["options"];
    assert_eq!([0,1,2].map(|i:usize|room.enabled(&opts[i])),[false,true,false]);
    let failed=at(268);
    assert_eq!((failed.get("hp"),failed.get("d35")),(50,4));
    let shoes=at(290);
    assert_eq!(["d37","d7","friends","hp","money"].map(|k|shoes.get(k)),[2,5,2,60,1901]);
    let south=at(381);
    assert_eq!(["hp","money","attack","d8","d9"].map(|k|south.get(k)),[38,5777,19,20,5]);
    for (i,can_buy) in [(398,false),(521,true)] {
        let p=at(i);
        assert_eq!(p.enabled(&p.prompt.as_ref().unwrap()["options"][0]),can_buy);
        assert!(!p.enabled(&p.prompt.as_ref().unwrap()["options"][1]));
    }
    let smith=at(597);
    assert!(!smith.enabled(&smith.prompt.as_ref().unwrap()["options"][0]));
    let west=at(647);
    assert_eq!(["money","attack","hp","d56","d57","d64"].map(|k|west.get(k)),[6485,29,73,1,1,1]);
    let mut back=at(74);
    let original=back.d.clone();
    let pos=back.pos;
    back.step(back.pos+ix(&d["w"]),0.,&l); back.step(back.pos+1,0.,&l); back.step(back.pos+1,0.,&l);
    assert!(back.d!=original);
    for _ in 0..3 {back.rewind().unwrap();}
    assert_eq!(back.pos,pos);
    assert_eq!(back.d,original);
    let gift=at(769);
    assert_eq!(gift.get("d21"),0);
    let placed=at(803);
    assert_eq!(placed.bombs[0].left,3);
    assert_eq!(placed.get("d31"),1);
    let mut fuse=at(805);
    assert_eq!(fuse.bombs[0].left,1);
    let at_bomb=fuse.bombs[0].at;
    fuse.step(fuse.pos-1,0.,&l);
    for i in [at_bomb-1,at_bomb+1] {assert_eq!(layer(&fuse.d,0)[i]["t"],"floor");}
    fuse.rewind().unwrap();
    for i in [at_bomb-1,at_bomb+1] {assert_eq!(layer(&fuse.d,0)[i]["t"],"wall");}
    assert_eq!(fuse.bombs[0].left,1);
    let book=at(833);
    assert_eq!(["money","hp","d3","d8","d9","d10","d22","d23","d24"].map(|k|book.get(k)),[12961,295,11,40,10,2,1562,1952,1952]);
    let blast=at(924);
    assert_eq!(blast.bombs[0].left,3);
    assert!(at(927).bombs.is_empty());
    let shield=at(982);
    assert_eq!(["money","hp","attack","d1","d2","d3","d7","d8","d31","d61"].map(|k|shield.get(k)),[1707,392,32,18,16,13,17,48,0,1]);
    for (step,hp,attack,money) in [(1032,392,42,1707),(1054,436,42,2643),(1071,414,45,3579),(1085,393,43,4515),(1100,353,47,5475),(1127,483,47,6411),(1140,437,51,7347),(1155,412,55,8259),(1165,387,55,9147),(1186,387,55,16947)] {
        let run=at(step);
        assert_eq!(["hp","attack","money","d78"].map(|k|run.get(k)),[hp,attack,money,800],"step {step}");
    }
    let greed=at(1186);
    assert_eq!(["d1","d2","d3","d101","d102","friend:greed"].map(|k|greed.get(k)),[26,17,15,8,1,1]);
    let theft=at(1268);
    assert_eq!(["money","d31","d65","d104"].map(|k|theft.get(k)),[17878,1,1,1]);
    for (percent,page) in [(0,3),(100,11)] {
        let mut run=at(1199);
        let seed=run.seed;
        run.prompt.as_mut().unwrap()["options"][0]["chancePercent"]=json!(percent);
        select(&mut run,0);
        assert_eq!(run.prompt.as_ref().unwrap()["id"],page);
        run.rewind().unwrap();
        assert_eq!(run.seed,seed);
    }
    let mentor=at(1285);
    assert_eq!(["money","attack","d1","d21","d31","d105"].map(|k|mentor.get(k)),[8874,63,30,11,2,2]);
    let gate=at(1299);
    assert_eq!([gate.get("d106"),gate.get("d107")],[1,0]);
    let anger=at(1445);
    assert_eq!(["money","hp","attack","d1","d2","d3","d78","d146","d148","friend:anger"].map(|k|anger.get(k)),[1305,321,74,31,21,21,1600,55,1,1]);
    let price=at(1536);
    assert_eq!([price.get("d151"),price.get("d152")],[625,27]);
    assert!(!price.enabled(&price.prompt.as_ref().unwrap()["options"][1]));
    let joy=at(1663);
    assert_eq!(["money","hp","attack","d1","d2","d3","d10","d31","d78","friend:patience","friend:joy"].map(|k|joy.get(k)),[17110,303,70,29,23,34,5,3,2400,1,1]);
    let mut scaled=at(1638);
    scaled.stats.insert("attack".into(),50);
    select(&mut scaled,0);
    select(&mut scaled,0);
    assert_eq!(scaled.get("money"),870+5000+6600);
    assert_eq!(at(1738).get("d164"),26);
    assert_eq!(at(1949).get("money"),33101);
    assert_eq!(at(1970).get("money"),85818);
    let sword=at(2045);
    assert_eq!(["hp","money","attack","d1","d2","d3","d6","d7","d8","d9","d10","d164","d193","friends"].map(|k|sword.get(k)),[386,21208,119,39,33,52,223,28,186,51,6,38,1,8]);
    assert_eq!(at(2124).get("d164"),38);
    assert_eq!(at(2155).get("d164"),40);
    let officer=at(2210);
    assert_eq!(["hp","money","attack","d1","d2","d3","d6","d7","d8","d9","d10","d164","d213","friends"].map(|k|officer.get(k)),[381,28531,171,48,36,64,232,31,235,63,7,42,1,9]);
    let dog=at(2250);
    assert_eq!([dog.get("friend:dog"),dog.get("d62")],[1,1]);
    let shield=at(2281);
    assert_eq!(["hp","money","d61","d62","d63","friends"].map(|k|shield.get(k)),[531,23531,0,0,1,11]);
    for pct in [0,100] {
        let mut fight=at(2321);
        fight.prompt.as_mut().unwrap()["options"][0]["absorbPercent"]=json!(pct);
        let seed=fight.seed;
        select(&mut fight,0);
        assert_eq!(fight.get("hp"),if pct==100 {587} else {475});
        fight.rewind().unwrap();
        assert_eq!((fight.seed,fight.get("hp")),(seed,531));
    }
    let plaza=at(2466);
    assert_eq!(["hp","money","d31"].map(|k|plaza.get(k)),[465,91433,1]);
    let boost=at(2558);
    assert_eq!(["hp","money","attack","d1","d2","d3","d6","d7","d8","d9","d10","d164"].map(|k|boost.get(k)),[1240,6464,339,66,54,75,260,43,257,69,10,50]);
    assert_eq!([at(2672).get("attack"),at(2731).get("hp")],[354,164]);
    let armor=at(2743);
    assert_eq!(["d265","friends","hp","money"].map(|k|armor.get(k)),[1,13,2164,4582]);
    let blade=at(2873);
    assert_eq!(["d268","d269","attack","hp"].map(|k|blade.get(k)),[15,1,732,148]);
    assert_eq!([at(2891).get("d247"),at(2895).get("d247")],[3595,851]);
    let mut dark=at(2905); select(&mut dark,0);
    assert_eq!((dark.z,dark.get("friends"),dark.get("attack")),(1,14,728));
    assert!(!dark.fogged(dark.pos));
    assert!(dark.fogged(dark.pos+4));
    dark.rewind().unwrap();
    assert_eq!(dark.z,0);
    assert!(!dark.fogged(dark.pos+4));
    let inn=at(2944);
    assert_eq!([inn.get("hp"),inn.get("money")],[30,3582]);
    let wave=at(3174);
    assert_eq!([wave.get("hp"),wave.get("money")],[987,68328]);
    let jail=at(3312);
    assert_eq!(["money","d2","d3","d266","d350"].map(|k|jail.get(k)),[28739,73,98,1,1]);
    let lesson=at(3415);
    assert_eq!(["hp","money","d3"].map(|k|lesson.get(k)),[632,7034,109]);
    let rock=at(3487);
    assert_eq!(["d384","hp","money","attack"].map(|k|rock.get(k)),[1,838,16983,812]);
    let trained=at(3604);
    assert_eq!(["hp","money","attack","d1","d2","d3","d7","d8","d10","d387"].map(|k|trained.get(k)),[1266,22218,844,97,82,115,60,387,16,109]);
    let final_lesson=at(3897);
    assert_eq!(["hp","money","attack","d2"].map(|k|final_lesson.get(k)),[1465,32061,928,100]);
    let hero=at(4012);
    assert_eq!(["hp","attack","d523","d524","d529"].map(|k|hero.get(k)),[1179,955,-424,668,5]);
    let down=at(4028);
    assert!(!down.ended && down.prompt.is_some());
    assert_eq!([down.get("hp"),down.get("d532")],[0,-217]);
    let mut last=at(4092);
    assert_eq!(["d530","d531","hp","attack","d536","d2"].map(|k|last.get(k)),[6360962,688,999297,9550,7,200]);
    select(&mut last,0);
    assert_eq!(last.get("d530"),-7639038);
    let mut farewell=at(4106);
    let people=arr(layer(&farewell.d,2)).iter()
        .filter(|c|st(&c["name"]).starts_with("道别 · ")).collect::<Vec<_>>();
    assert_eq!(people.len(),16);
    for person in people {
        let idle=&person["pages17"][0]["ref"];
        assert!(arr(&l["sheets"]).iter().any(|sheet|sheet[0]==*idle && num(&sheet[7])>1),"{idle}");
    }
    select(&mut farewell,0);
    assert_eq!(farewell.silver_burst.unwrap().3,5000);
    let end_run=at(4176);
    assert!(end_run.ended);
    assert_eq!(end_run.ending,"together");
    assert_eq!((end_run.z,end_run.get("d542"),end_run.get("d78")),(2,16,74000));
    let end=at(219);
    assert_eq!(["hp","d31","d8","d9","friend:eternal"].map(|k|end.get(k)),[29,1,28,7,1]);
    assert_eq!(["d1","d2","d3","d7","d8","d9","d15"].map(|k|p.get(k)),[2,3,5,1,16,4,1]);
}
