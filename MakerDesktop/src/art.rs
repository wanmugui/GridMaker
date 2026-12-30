use super::*;
use base64::Engine;
use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
type Job = (String, PathBuf, Option<String>, u32, u32);
enum Request {
    Load(Job),
    Focus(String),
    Visible(Vec<String>),
}
#[cfg(any(test, target_arch = "wasm32"))]
#[path = "art_web.rs"]
mod art_web;

#[derive(Default)]
struct Queue {
    jobs: std::collections::VecDeque<Job>,
    focus: String,
}
impl Queue {
    fn next(&mut self, requests: impl Iterator<Item = Request>) -> Option<Job> {
        for req in requests {
            match req {
                Request::Load(job) => self.jobs.push_back(job),
                Request::Focus(k) => self.focus = k,
                Request::Visible(keys) => self.jobs.make_contiguous()
                    .sort_by_key(|job| !keys.contains(&job.0)),
            }
        }
        let pos = self.jobs.iter().position(|job| job.0 == self.focus).unwrap_or(0);
        self.jobs.remove(pos)
    }
}

fn inline_image(s: &str) -> Option<image::DynamicImage> {
    let (_, b) = s.split_once(',')?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b).ok()?;
    image::load_from_memory(&bytes).ok()
}

fn prepare(k: &str, im: image::DynamicImage, w: u32, h: u32) -> ColorImage {
    // Path sheets are aligned 2x atlases; keep the fast box downsample.
    let im = if k.starts_with("EventIcon_Path_") && im.width() == w * 2 && im.height() == h * 2 {
        im.thumbnail_exact(w, h)
    } else if im.width() > w || im.height() > h {
        im.resize(w, h, image::imageops::FilterType::Triangle)
    } else {
        im
    };
    let r = im.into_rgba8();
    ColorImage::from_rgba_unmultiplied([r.width() as _, r.height() as _], r.as_raw())
}

pub struct Art {
    #[cfg(target_arch = "wasm32")]
    web: art_web::Loader,
    pub film: Option<(String, f64)>,
    started: Option<(f64, f64)>,
    root: PathBuf,
    sheets: HashMap<String, V>,
    cache: HashMap<String, (TextureHandle, f64)>,
    last_poll: f64,
    waiting: HashSet<String>,
    failed: HashSet<String>,
    #[cfg(target_arch = "wasm32")]
    retry: HashMap<String,(f64,u32)>,
    tx: Sender<Request>,
    priority: String,
    rx: Receiver<(String, Option<ColorImage>)>,
}
impl Art {
    pub fn new(lib: &V, root: PathBuf) -> Self {
        let mut sheets = HashMap::new();
        for a in arr(&lib["sheets"]) {
            sheets
                .entry(st(&a[0]).to_owned())
                .or_insert_with(|| a.clone());
        }
        for a in arr(&lib["bg"]) {
            let k = st(&a[2]);
            let mini = k.ends_with("_Mini.png")
                && num(&a[4]) == 512
                && num(&a[5]) == 1024
                && !k.contains("EventVideo");
            let data = sheets.get(st(&a[3])).cloned().unwrap_or_else(|| {
                if mini {
                    json!(["", k, 12, 1, 16, 32, 32, 16, 512, 1024])
                } else {
                    json!(["", k, 1, 1, 1, a[4], a[5], 1, a[4], a[5]])
                }
            });
            sheets.insert(k.into(), data);
        }
        for key in crate::hud::assets() {
            let path = if key == "ChessBoardItemIcon_Key" {
                format!("HollowTV/Supplement/PNG/{key}.png")
            } else {
                format!("HollowTV/Interface/{key}.png")
            };
            sheets.insert(key, json!(["", path, 1, 1, 1, 1, 1, 1, 1, 1]));
        }
        let (tx, jobs) = mpsc::channel::<Request>();
        let (done, rx) = mpsc::channel();
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let mut queue = Queue::default();
            loop {
                let first = if queue.jobs.is_empty() {
                    let Ok(v) = jobs.recv() else { break };
                    Some(v)
                } else {
                    None
                };
                let Some((k, path, bytes, w, h)) = queue.next(first.into_iter().chain(jobs.try_iter())) else {
                    continue;
                };
                let decoded = match bytes {
                    Some(s) => inline_image(&s),
                    None => image::open(path).ok(),
                };
                let img = decoded.map(|im| prepare(&k, im, w, h));
                if done.send((k, img)).is_err() {
                    break;
                }
            }
        });
        Self {
            #[cfg(target_arch = "wasm32")]
            web: art_web::Loader::new(jobs, done),
            root,
            sheets,
            film: None,
            started: None,
            cache: HashMap::new(),
            last_poll: 0.,
            waiting: HashSet::new(),
            failed: HashSet::new(),
            #[cfg(target_arch = "wasm32")]
            retry: HashMap::new(),
            priority: String::new(),
            tx,
            rx,
        }
    }
    pub fn transition(&mut self, old: &V, new: &V, lib: &V) {
        self.started = None;
        if old["images"] == new["images"] && old["imageRefs"] == new["imageRefs"] {
            return;
        }
        let mut next = Self::new(lib, self.root.clone());
        next.cache = std::mem::take(&mut self.cache);
        next.cache.retain(|k, _| {
            k.strip_prefix("img")
                .and_then(|id| id.parse::<usize>().ok())
                .is_none_or(|i| {
                    old["images"][i] == new["images"][i]
                        && old["imageRefs"][i] == new["imageRefs"][i]
                })
        });
        *self = next;
    }
    pub fn failed(&self, k: &str) -> bool {
        self.failed.contains(k)
    }
    pub fn poll(&mut self, ctx: &Context, time: f64, stage: &tv::Stage) {
        // A long native dialog or suspended window must not evict the last visible frame.
        let previous = std::mem::replace(&mut self.last_poll, time);
        if self.cache.len() > 46 {
            self.cache.retain(|_, (tex, used)| {
                *used >= previous || time - *used < 3. || stage.holds(tex.id())
            });
        }
        #[cfg(target_arch = "wasm32")]
        self.web.pump(ctx);
        let mut pixels = 0;
        while let Ok((k, v)) = self.rx.try_recv() {
            #[cfg(target_arch = "wasm32")]
            {
                self.web.in_flight -= 1;
                ctx.request_repaint();
            }
            self.waiting.remove(&k);
            if let Some(im) = v {
                #[cfg(target_arch = "wasm32")]
                self.retry.remove(&k);
                self.failed.remove(&k);
                pixels += im.pixels.len();
                self.cache.insert(
                    k.clone(),
                    (ctx.load_texture(k, im, TextureOptions::LINEAR), time),
                );
                if pixels >= 4194304 {
                    break;
                }
            } else {
                #[cfg(target_arch = "wasm32")]
                if self.sheets.contains_key(&k) {
                    let state = self.retry.entry(k.clone()).or_default();
                    let delay = match state.1 {0 => 1, 1 => 4, _ => 60};
                    state.0 = time + delay as f64;
                    state.1 = state.1.saturating_add(1);
                    ctx.request_repaint_after(std::time::Duration::from_secs(delay));
                }
                self.failed.insert(k);
            }
        }
    }
    pub fn prioritize_map(&self, cells: &V) {
        let keys = arr(cells)
            .iter()
            .map(|c| st(&c["ref"]))
            .filter(|k| self.waiting.contains(*k))
            .map(str::to_owned)
            .collect::<std::collections::HashSet<_>>();
        if !keys.is_empty() {
            let _ = self.tx.send(Request::Visible(keys.into_iter().collect()));
        }
    }
    pub fn prioritize(&mut self, k: &str) {
        if self.priority != k {
            self.priority = k.into();
            let _ = self.tx.send(Request::Focus(k.into()));
        }
    }
    pub fn clip_time(&self, k: &str, t: f64) -> f64 {
        let Some(a) = self.sheets.get(k) else {
            return t;
        };
        t.min((ix(&a[7]).max(1) as f64 - 0.5) / a[2].as_f64().unwrap_or(24.).max(1.))
    }
    pub fn action_start(&self, trigger: f64) -> Option<f64> {
        self.started
            .filter(|(id, _)| *id == trigger)
            .map(|(_, start)| start)
    }
    pub fn once(
        &mut self,
        p: &Painter,
        doc: &V,
        effect: &(String, f64),
        speed: f64,
        now: f64,
    ) -> Option<(TextureId, Rect)> {
        let (k, trigger) = effect;
        let a = self.sheets.get(k)?;
        let duration = num(&a[7]) as f64 / a[2].as_f64().unwrap_or(24.).max(1.);
        let start = self.action_start(*trigger);
        let age = (now - start.unwrap_or(now)) * speed;
        if age >= duration {
            return None;
        }
        let frame = self.frame(p, doc, k, age, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)))?;
        if start.is_none() {
            self.started = Some((*trigger, now))
        }
        Some(frame)
    }
    pub fn held(&mut self, p: &Painter, d: &V, k: &str, rect: Rect, t: f64) {
        if t < 18. / 32. || k.is_empty() {
            return;
        }
        let frame = ((t * 32.) as usize).min(31);
        let cy = [
            0.17, 0.33, 0.41, 0.43, 0.43, 0.33, 0.32, 0.32, 0.34, 0.35, 0.36, 0.34, 0.34, 0.34,
        ][frame - 18];
        let c = rect.min + vec2(rect.width() * 0.51, cy * rect.height());
        let p = p.with_clip_rect(p.clip_rect().intersect(rect));
        let r = rect.height() * 0.34;
        for (f, color) in [
            (1.12, Color32::from_white_alpha(65)),
            (1., Color32::from_rgb(255, 231, 156)),
            (0.93, Color32::from_rgb(39, 43, 54)),
        ] {
            p.circle_filled(c, r * f, color);
        }
        let scale = if frame == 18 {
            0.65
        } else if frame < 22 {
            1.1
        } else {
            1.
        };
        self.show(
            &p,
            d,
            k,
            Rect::from_center_size(
                c,
                if k.starts_with("ActivePropsSkill") {
                    vec2(1.34, 2.) * r * scale
                } else {
                    Vec2::splat(r * 1.45 * scale)
                },
            ),
            t,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        );
    }
    pub fn show(&mut self, p: &Painter, doc: &V, k: &str, r: Rect, time: f64, crop: Rect) -> bool {
        let Some((id, uv)) = self.frame(p, doc, k, time, crop) else {
            return false;
        };
        p.add(Shape::from(
            epaint::RectShape::filled(r, 6, Color32::WHITE).with_texture(id, uv),
        ));
        true
    }
    pub fn frame(
        &mut self,
        p: &Painter,
        doc: &V,
        k: &str,
        time: f64,
        crop: Rect,
    ) -> Option<(TextureId, Rect)> {
        if k == "OpeningTerminal" {
            let now=p.ctx().input(|i|i.time);
            let (tex,used)=self.cache.entry(k.to_owned()).or_insert_with(||{
                // 基础模式下这份图是空占位：不能 unwrap，回退成 1×1 像素。
                let tile=image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/opening-terminal.png")))
                    .map(|img| img.to_rgba8())
                    .unwrap_or_else(|_| image::RgbaImage::from_pixel(1, 1, image::Rgba([20, 30, 40, 255])));
                let img=ColorImage::from_rgba_unmultiplied([tile.width() as usize,tile.height() as usize],tile.as_raw());
                (p.ctx().load_texture(k,img,TextureOptions::LINEAR),now)
            });
            *used=now;return Some((tex.id(),crop));
        }
        if k == "BoardCoinFrames" {
            let now = p.ctx().input(|i| i.time);
            if !self.cache.contains_key(k) {
                // Five successive views supplied in the board reference, minus CRT bezels.
                let src = image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/board-coin-reference.png"))).ok()?.to_rgba8();
                let mut strip = image::RgbaImage::new(790, 118);
                for (j, x) in [80, 277, 473, 668, 862].into_iter().enumerate() {
                    let tile = image::imageops::crop_imm(&src, x, 55, 158, 118);
                    image::imageops::replace(&mut strip, &*tile, j as i64 * 158, 0);
                }
                let img = ColorImage::from_rgba_unmultiplied([790,118],strip.as_raw());
                let tex = p.ctx().load_texture(k,img,TextureOptions::LINEAR);
                self.cache.insert(k.to_owned(),(tex,now));
            }
            let (tex, used) = self.cache.get_mut(k)?;
            *used = now;
            let j = [0,1,2,3,4,3,2,1][(time * 8.) as usize % 8] as f32;
            return Some((tex.id(),Rect::from_min_max(pos2(j*0.2+0.001,0.),pos2((j+1.)*0.2-0.001,1.))));
        }
        let idx = k.strip_prefix("img").and_then(|s| s.parse::<usize>().ok());
        let meta = idx
            .filter(|_| k != st(&doc["player"]["ref"]))
            .and_then(|i| self.sheets.get(st(&doc["imageRefs"][i])))
            .or_else(|| self.sheets.get(k));
        if meta.is_none() && idx.is_none() {
            return None;
        }
        let now = p.ctx().input(|i| i.time);
        let Some((tex, used)) = self.cache.get_mut(k) else {
            // Retry only while the asset is needed. A network outage must not poison this session.
            #[cfg(target_arch = "wasm32")]
            if let Some(&(due, _)) = self.retry.get(k) {
                if now >= due {
                    self.failed.remove(k);
                } else {
                    p.ctx().request_repaint_after(std::time::Duration::from_secs_f64(due-now));
                }
            }
            if !self.failed.contains(k) && self.waiting.insert(k.to_string()) {
                #[cfg(target_arch = "wasm32")]
                p.ctx().request_repaint();
                let path = meta.map(|a| self.root.join(st(&a[1]))).unwrap_or_default();
                let data = idx.and_then(|i| doc["images"][i].as_str().map(str::to_owned));
                let lim = if k.starts_with("Prophecy_") {
                    4096
                } else if meta.is_some_and(|v| num(&v[7]) > 1) {
                    2048
                } else {
                    1024
                };
                let _ = self
                    .tx
                    .send(Request::Load((k.to_string(), path, data, lim, lim)));
            }
            return None;
        };
        *used = now;
        let mut uv = crop;
        if let Some(a) = meta {
            let n = num(&a[7]).max(1);
            let f = (time.max(0.) * a[2].as_f64().unwrap_or(24.)) as i64 % n;
            let cols = num(&a[4]).max(1);
            let w = num(&a[5]) as f32 / num(&a[8]).max(1) as f32;
            let h = num(&a[6]) as f32 / num(&a[9]).max(1) as f32;
            uv = Rect::from_min_size(
                pos2(
                    num(&a[11]) as f32 / num(&a[8]).max(1) as f32
                        + (f % cols) as f32 * w
                        + crop.left() * w,
                    num(&a[12]) as f32 / num(&a[9]).max(1) as f32
                        + (f / cols) as f32 * h
                        + crop.top() * h,
                ),
                vec2(w * crop.width(), h * crop.height()),
            );
        }
        Some((tex.id(), uv))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_textures_survive_long_pause() {
        let ctx = Context::default();
        let stage = tv::Stage::new(&ctx);
        let mut art = Art::new(&V::Null, PathBuf::new());
        art.last_poll = 1.;
        for i in 0..48 {
            let tex = ctx.load_texture(
                i.to_string(),
                ColorImage::new([1, 1], Color32::WHITE),
                TextureOptions::LINEAR,
            );
            art.cache
                .insert(i.to_string(), (tex, if i == 0 { 0. } else { 1. }));
        }
        art.poll(&ctx, 15., &stage);
        assert_eq!(art.cache.len(), 47);
        assert!(!art.cache.contains_key("0"));
        art.transition(&json!({}), &json!({"images":["new"]}), &V::Null);
        assert_eq!(art.cache.len(), 47);
    }
}
