use std::{env, fs, path::Path};
fn main() {
    println!("cargo:rustc-check-cfg=cfg(local_pack)");
    println!("cargo:rerun-if-env-changed=GRIDMAKER_PORTABLE");
    let out = env::var_os("OUT_DIR").unwrap();
    let files = [
        ("library.json", "starter.json", "library.json"),
        ("../事件参考/catalog.json", "starter.json", "catalog.json"),
        ("sound-links.json", "", "sounds.json"),
        (
            "../HollowTV/Models/Hollow_BaseUnit_TV_Model_01.obj",
            "",
            "shell.obj",
        ),
        (
            "../HollowTV/TVTextures/Hollow_BaseUnit_TV_01_01_D.png",
            "",
            "shell.png",
        ),
    ];
    let local = env::var_os("GRIDMAKER_PORTABLE").is_none()
        && files.iter().all(|(src, _, _)| Path::new(src).is_file());
    if local {
        println!("cargo:rustc-cfg=local_pack")
    }
    for (src, fallback, name) in files {
        println!("cargo:rerun-if-changed={src}");
        let dest = Path::new(&out).join(name);
        if local {
            fs::copy(src, dest).unwrap();
        } else if !fallback.is_empty() {
            println!("cargo:rerun-if-changed={fallback}");
            fs::copy(fallback, dest).unwrap();
        } else {
            fs::write(dest, if name == "sounds.json" { "{}" } else { "" }).unwrap();
        }
    }
    for name in [
        "自定举物",
        "拾取与主角复位",
        "主角换装演示",
        "升降电视墙",
        "旧站重启",
    ] {
        let src = format!("../事件参考/{name}.json");
        println!("cargo:rerun-if-changed={src}");
        println!("cargo:rerun-if-changed=example.json");
        fs::copy(
            if local && Path::new(&src).is_file() {
                &src
            } else {
                "example.json"
            },
            Path::new(&out).join(format!("{name}.json")),
        )
        .unwrap();
    }
}
