// Copies the optional local asset pack into OUT_DIR and picks a safe fallback
// for every file that is not available. `cfg(local_pack)` is only emitted when
// the build is not portable and the whole private pack is present.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(local_pack)");
    println!("cargo:rerun-if-env-changed=GRIDMAKER_PORTABLE");
    let out = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&out);

    let portable = env::var_os("GRIDMAKER_PORTABLE").is_some();
    let mut complete = !portable;

    // (source, fallback, out_name)
    // A fallback starting with '@' is a repository file copied when the pack is
    // missing; any other fallback is written literally. A source beginning with
    // '!' is mandatory for local_pack: if it is absent the build stays portable.
    let files: &[(&str, &str, &str)] = &[
        // Starter content that always ships with the repository.
        ("library.json", "@starter.json", "library.json"),
        ("../事件参考/catalog.json", "@starter.json", "catalog.json"),
        ("npc-source.json", "{}", "npc-source.json"),
        ("sound-links.json", "{}", "sounds.json"),
        // Private pack: event catalog and reference scenes.
        ("../事件参考/音频库.json", "[]", "audio-bank.json"),
        ("../事件参考/自定举物.json", "@example.json", "自定举物.json"),
        ("../事件参考/拾取与主角复位.json", "@example.json", "拾取与主角复位.json"),
        ("../事件参考/主角换装演示.json", "@example.json", "主角换装演示.json"),
        ("../事件参考/升降电视墙.json", "@example.json", "升降电视墙.json"),
        ("../事件参考/旧站重启.json", "@example.json", "旧站重启.json"),
        ("../事件参考/夜间中继站.json", "@example.json", "夜间中继站.json"),
        ("../board-demo.scene.json", "", "board-demo.scene.json"),
        ("../bomb.scene.json", "", "bomb.scene.json"),
        ("../fall.scene.json", "", "fall.scene.json"),
        ("../quarry.scene.json", "", "quarry.scene.json"),
        ("../prophecy.scene.json", "", "prophecy.scene.json"),
        ("../prophecy-01.scene.json", "@example.json", "prophecy-01.scene.json"),
        ("../journey.scene.json", "", "journey.scene.json"),
        ("../prophecy.route.txt", "", "prophecy.route.txt"),
        ("../journey.route.txt", "", "journey.route.txt"),
        ("../journey.manual.txt", "", "journey.manual.txt"),
        ("../prophecy-clips.json", "[]", "prophecy-clips.json"),
        // Private pack: fonts, images and the TV shell model.
        ("../dialogue-sc.otf", "", "dialogue-sc.otf"),
        ("../opening-terminal.png", "", "opening-terminal.png"),
        ("../assets/board-coin-reference.png", "", "board-coin-reference.png"),
        ("../HollowTV/Models/Hollow_BaseUnit_TV_Model_01.obj", "", "shell.obj"),
        ("../HollowTV/TVTextures/Hollow_BaseUnit_TV_01_01_D.png", "", "shell.png"),
        // Board table shipped only in the original development tree.
        ("src/board.json", "[]", "board.json"),
    ];

    for (src, fallback, name) in files {
        println!("cargo:rerun-if-changed={src}");
        let dest = out.join(name);
        if Path::new(src).is_file() {
            fs::copy(src, &dest).unwrap();
        } else {
            complete = false;
            if let Some(repo) = fallback.strip_prefix('@') {
                println!("cargo:rerun-if-changed={repo}");
                fs::copy(repo, &dest).unwrap();
            } else {
                fs::write(&dest, fallback).unwrap();
            }
        }
    }

    // Local-only campaign sources that the tests read directly.
    for src in [
        "../预言之下-正篇.gridmaker",
        "../预言之下-正篇.21e.gridmaker",
    ] {
        println!("cargo:rerun-if-changed={src}");
        if !Path::new(src).is_file() {
            complete = false;
        }
    }
    if !Path::new("../HollowTV").is_dir() {
        complete = false;
    }

    if complete {
        println!("cargo:rustc-cfg=local_pack")
    }
}
