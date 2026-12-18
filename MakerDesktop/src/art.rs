use super::*;
use base64::Engine;
use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
pub struct Art {
    started: Option<(f64, f64)>,
    root: PathBuf,
    sheets: HashMap<String, V>,
    cache: HashMap<String, (TextureHandle, f64)>,
    waiting: HashSet<String>,
    tx: Sender<(String, PathBuf, Option<String>, u32, u32)>,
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
        let (tx, jobs) = mpsc::channel::<(String, PathBuf, Option<String>, u32, u32)>();
        let (done, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (k, path, bytes, w, h) in jobs {
                let decoded = if let Some(s) = bytes {
                    s.split_once(',')
                        .and_then(|(_, b)| base64::engine::general_purpose::STANDARD.decode(b).ok())
                        .and_then(|a| image::load_from_memory(&a).ok())
                } else {
                    image::open(path).ok()
                };
                let img = decoded.map(|im| {
                    let im = if im.width() > w || im.height() > h {
                        im.resize(w, h, image::imageops::FilterType::Triangle)
                    } else {
                        im
                    };
                    let r = im.to_rgba8();
                    ColorImage::from_rgba_unmultiplied(
                        [r.width() as _, r.height() as _],
                        r.as_raw(),
                    )
                });
                if done.send((k, img)).is_err() {
                    break;
                }
            }
        });
        Self {
            root,
            sheets,
            started: None,
            cache: HashMap::new(),
            waiting: HashSet::new(),
            tx,
            rx,
        }
    }
    pub fn poll(&mut self, ctx: &Context, time: f64) {
        while let Ok((k, v)) = self.rx.try_recv() {
            if let Some(im) = v {
                self.waiting.remove(&k);
                self.cache.insert(
                    k.clone(),
                    (ctx.load_texture(k, im, TextureOptions::LINEAR), time),
                );
            }
        }
        if self.cache.len() > 46 {
            self.cache.retain(|_, (_, t)| time - *t < 3.);
        }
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
            Rect::from_center_size(c, Vec2::splat(r * 1.45 * scale)),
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
            if self.waiting.insert(k.to_string()) {
                let path = meta.map(|a| self.root.join(st(&a[1]))).unwrap_or_default();
                let data = idx.and_then(|i| doc["images"][i].as_str().map(str::to_owned));
                let lim = if meta.is_some_and(|v| num(&v[7]) > 1) {
                    2048
                } else {
                    1024
                };
                let _ = self.tx.send((k.to_string(), path, data, lim, lim));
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
