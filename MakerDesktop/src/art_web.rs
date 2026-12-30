/// 网页编辑器模式的素材前缀。默认相对本机素材根，可用
/// GRIDMAKER_ASSET_ROOT 在构建时覆盖；打包成单文件 HTML 时不走这个路径。
const ASSET_ROOT: &str = match option_env!("GRIDMAKER_ASSET_ROOT") {
    Some(v) => v,
    None => "",
};

fn asset_path(relative: &str) -> Option<String> {
    if relative.contains(['\\', ':', '%']) || relative.chars().any(char::is_control)
        || relative.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    if ASSET_ROOT.is_empty() {
        Some(relative.to_string())
    } else {
        Some(format!("{ASSET_ROOT}/{relative}"))
    }
}

#[cfg(target_arch = "wasm32")]
use super::{inline_image, prepare, ColorImage, Context, Queue, Receiver, Request, Sender};

#[cfg(target_arch = "wasm32")]
async fn download(relative: &str) -> Option<Vec<u8>> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    // 打包版：整包内联，直接从页面里的资源表取
    if let Some(bytes) = super::super::browser::pack_bytes(relative) {
        return Some(bytes);
    }
    if super::super::browser::standalone(){return None;}
    let path = asset_path(relative)?;
    let encoded = String::from(js_sys::encode_uri_component(&path));
    let window = web_sys::window()?;
    let url = format!("/api/download?path={encoded}");
    for attempt in 0..2 {
        if attempt == 1 {
            // Keep this slot so an interrupted transfer need not wait behind the whole map.
            let pause = js_sys::Promise::new(&mut |resolve, _| {
                if window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 500).is_err() {
                    let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
                }
            });
            JsFuture::from(pause).await.ok()?;
        }
        let Ok(reply) = JsFuture::from(window.fetch_with_str(&url)).await else { continue };
        let response = reply.dyn_into::<web_sys::Response>().ok()?;
        if response.redirected() {return None}
        if response.status() >= 500 || response.status() == 408 {continue}
        if !response.ok() {return None}
        if let Ok(buffer) = JsFuture::from(response.array_buffer().ok()?).await {
            return Some(js_sys::Uint8Array::new(&buffer).to_vec());
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub(super) struct Loader {
    queue: Queue,
    jobs: Receiver<Request>,
    done: Sender<(String, Option<ColorImage>)>,
    pub(super) in_flight: usize,
}

#[cfg(target_arch = "wasm32")]
impl Loader {
    pub(super) fn new(jobs: Receiver<Request>, done: Sender<(String, Option<ColorImage>)>) -> Self {
        Self { queue: Queue::default(), jobs, done, in_flight: 0 }
    }

    pub(super) fn pump(&mut self, ctx: &Context) {
        // Count completed images too, until poll consumes them, to bound decoded memory.
        while self.in_flight < 3 {
            let Some((key, path, data, w, h)) = self.queue.next(self.jobs.try_iter()) else {
                break;
            };
            self.in_flight += 1;
            let done = self.done.clone();
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let decoded = match data {
                    Some(s) => inline_image(&s),
                    None => download(path.to_str().unwrap_or_default()).await
                        .and_then(|bytes| image::load_from_memory(&bytes).ok()),
                };
                let image = decoded.map(|im| prepare(&key, im, w, h));
                if done.send((key, image)).is_ok() {
                    ctx.request_repaint();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_relative_images() {
        let expected = if ASSET_ROOT.is_empty() {
            "HollowTV/地图 1.png".to_string()
        } else {
            format!("{ASSET_ROOT}/HollowTV/地图 1.png")
        };
        assert_eq!(asset_path("HollowTV/地图 1.png").as_deref(), Some(expected.as_str()));
    }

    #[test]
    fn refuses_ambiguous_or_escaping_paths() {
        for path in ["", "/x.png", "a/../x.png", "./a.png", "a//b", "C:/a", "..\\a",
            "%2e%2e/x", "a\0.png", "https://example.com/a.png"] {
            assert!(asset_path(path).is_none(), "{path:?}");
        }
    }
}
