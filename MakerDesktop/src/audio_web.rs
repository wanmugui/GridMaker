use super::{gain, V};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::HtmlAudioElement;

/// 网页编辑器模式的音频前缀；可用 GRIDMAKER_ASSET_ROOT 在构建时覆盖。
const ASSET_ROOT: &str = match option_env!("GRIDMAKER_ASSET_ROOT") {
    Some(v) => v,
    None => "",
};

fn allowed(k: &str) -> bool {
    k.len() <= 255 && k.strip_suffix(".wav").is_some_and(|stem| {
        !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

pub(super) fn inventory() -> Vec<String> {
    // These legacy scene aliases are in Audio but not in the WEM catalog.
    let legacy = ["block.wav", "cancel.wav", "coin.wav", "confirm.wav", "door.wav",
        "heal.wav", "hit.wav", "lose.wav", "night-line.wav", "open.wav", "pickup.wav",
        "portal.wav", "push.wav", "relay.wav", "spark.wav", "step.wav", "switch.wav",
        "use.wav", "win.wav"];
    let bank: Vec<V> = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/audio-bank.json")))
        .expect("invalid audio catalog");
    let mut files: Vec<_> = bank.iter().filter_map(|row| row["file"].as_str())
        .chain(legacy).filter(|k| allowed(k)).map(str::to_owned).collect();
    files.sort_unstable();
    files.dedup();
    files
}

pub(super) struct Sink {
    media: HtmlAudioElement,
    alive: Rc<Cell<bool>>,
}

impl Sink {
    pub(super) fn start(k: &str, bgm: bool, a: &V, files: &[String],
                        error: &Rc<Cell<Option<String>>>) -> Result<Self, String> {
        if !super::super::browser::standalone() && (!allowed(k) || files.binary_search_by(|name| name.as_str().cmp(k)).is_err()) {
            return Err("不在原音频库中".into());
        }
        // 打包版：音频以内联 data URL 提供；编辑器网页版走 /api/download
        let url = match super::super::browser::pack_audio(k) {
            Some(u) => u,
            None if super::super::browser::standalone()=>return Err("离线音频缺失".into()),
            None => {
                let encoded = js_sys::encode_uri_component(&format!("{ASSET_ROOT}/Audio/{k}"));
                format!("/api/download?path={encoded}")
            }
        };
        let media = HtmlAudioElement::new_with_src(&url).map_err(|_| "浏览器无法创建播放器")?;
        media.set_loop(bgm);
        let alive = Rc::new(Cell::new(true));
        let sink = Self { media, alive: alive.clone() };
        sink.set_volume(if bgm { gain(a, "bgm", 32.) } else { gain(a, "sfx", 80.) });
        if bgm && super::super::browser::standalone() {
            let _ = js_sys::Reflect::set(&js_sys::global(), &"gmLoopMedia".into(), sink.media.as_ref());
        }
        let playing = sink.media.play().map_err(|_| "浏览器无法开始播放")?;
        let error = error.clone();
        let name = k.to_owned();
        spawn_local(async move {
            if JsFuture::from(playing).await.is_err() && alive.get() {
                error.set(Some(format!("{name} · 播放失败，请检查外盘和浏览器声音权限后重新试听")));
            }
        });
        Ok(sink)
    }

    pub(super) fn empty(&self) -> bool {
        self.media.ended() || self.media.paused()
    }

    pub(super) fn set_volume(&self, volume: f32) {
        self.media.set_volume(volume.clamp(0., 1.) as f64);
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.alive.set(false);
        let _ = self.media.pause();
        let _ = self.media.remove_attribute("src");
        self.media.load();
    }
}
