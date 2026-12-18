use super::*;
fn lib() -> V {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/library.json"))).unwrap()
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
    let s: V = serde_json::from_str(include_str!("../../事件参考/旧站重启.json")).unwrap();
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
        &serde_json::from_str(include_str!("../../事件参考/拾取与主角复位.json")).unwrap(),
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
    let mut s: V = serde_json::from_str(include_str!("../../事件参考/自定举物.json")).unwrap();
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
        &serde_json::from_str(include_str!("../../事件参考/夜间中继站.json")).unwrap(),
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
    let bank: V = serde_json::from_str(include_str!("../../事件参考/音频库.json")).unwrap();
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
