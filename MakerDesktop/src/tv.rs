use super::*;
fn dialog_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("dialogue".into()))
}

fn lettering(
    p: &Painter,
    text: &str,
    size: f32,
    width: f32,
    base: Color32,
    palette: &V,
) -> std::sync::Arc<Galley> {
    let mut job = eframe::egui::text::LayoutJob::default();
    job.wrap.max_width = width.max(12.);
    let mut rest = text;
    let mut append = |s: &str, color| {
        job.append(
            s,
            0.,
            TextFormat {
                font_id: dialog_font(size),
                color,
                italics: false,
                line_height: Some(size * 1.37),
                ..Default::default()
            },
        );
    };
    while !rest.is_empty() {
        let next = palette
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
            .filter(|(k, _)| !k.is_empty())
            .filter_map(|(k, v)| Some((rest.find(k)?, k, st(v))))
            .min_by_key(|(i, k, _)| (*i, std::cmp::Reverse(k.len())));
        let Some((i, k, style)) = next else {
            append(rest, base);
            break;
        };
        if i > 0 {
            append(&rest[..i], base);
        }
        let color = match style {
            "red" => Color32::from_rgb(255, 69, 59),
            "green" => Color32::from_rgb(117, 227, 61),
            "gold" => GOLD,
            _ => base,
        };
        append(k, color);
        rest = &rest[i + k.len()..];
    }
    p.layout_job(job)
}

fn ink(p: &Painter, pos: Pos2, g: std::sync::Arc<Galley>, color: Option<Color32>) {
    let unit = 1. / p.ctx().pixels_per_point();
    if color.is_none() {
        p.galley_with_override_text_color(
            pos + vec2(unit, unit * 2.),
            g.clone(),
            Color32::from_black_alpha(178),
        );
    }
    if let Some(c) = color {
        p.galley_with_override_text_color(pos, g, c)
    } else {
        p.galley(pos, g, Color32::WHITE)
    }
}

fn option_style(a: &V) -> (&'static str, Color32) {
    let text = format!("{}{}", st(&a["type"]), st(&a["label"]));
    let has = |s: &str| text.contains(s);
    let gold = Color32::from_rgb(255, 210, 24);
    let blue = Color32::from_rgb(78, 140, 255);
    if has("遣返") {
        ("IconEventRoleBG02", Color32::from_rgb(244, 55, 43))
    } else if has("离开") || has("返回") || has("放弃") {
        ("IconEventExitBG", Color32::WHITE)
    } else if has("战斗") || has("迎战") || has("攻击") || a["enemy"].is_object() {
        ("IconEventBattleBG", Color32::from_rgb(251, 61, 36))
    } else if has("交易") || has("偷窃") || has("购买") || has("偷取") || num(&a["coins"]) < 0
    {
        ("IconEventCoinBG", gold)
    } else if has("交友") || has("朋友") {
        ("IconEventBangbooAddBG", MINT)
    } else if has("支援") {
        ("IconEventOpSupplyBG", blue)
    } else if has("清障") || has("升级") || has("强化") {
        ("IconEventDeviceBG", blue)
    } else if num(&a["hp"]) > 0 {
        ("IconEventOpHPRecoverBG", MINT)
    } else {
        ("IconEventInfoBG", MINT)
    }
}
type FrameUV = Option<(TextureId, Rect)>;
#[derive(Clone, Copy)]
pub struct Cell {
    pub rect: Rect,
    pub frame: FrameUV,
    pub i: usize,
    pub lift: f32,
}
pub struct Stage {
    pub cells: Vec<Cell>,
    pub auto_pick: bool,
    result_ready: bool,
    pub light: bool,
    heights: HashMap<(usize, usize), (f32, f32, f64)>,
    model: Vec<[f32; 3]>,
    shell: Mesh,
    texture: TextureHandle,
    start: Option<f64>,
    closing: Option<f64>,
    reading: Option<(String, f64)>,
    result: Option<(V, Cell, String, f64)>,
    frozen: Vec<Cell>,
}
impl Stage {
    pub fn new(ctx: &Context) -> Self {
        let mut model = vec![];
        let mut normals: Vec<[f32; 3]> = vec![];
        let mut shell = Mesh::default();
        for l in include_str!(concat!(env!("OUT_DIR"), "/shell.obj")).lines() {
            let mut words = l.split_whitespace();
            match words.next() {
                Some("v") => model.push(std::array::from_fn(|_| {
                    words.next().unwrap().parse::<f32>().unwrap()
                })),
                Some("vn") => normals.push(std::array::from_fn(|_| {
                    words.next().unwrap().parse::<f32>().unwrap()
                })),
                Some("vt") => {
                    let u = words.next().unwrap().parse().unwrap();
                    let v: f32 = words.next().unwrap().parse().unwrap();
                    shell.vertices.push(epaint::Vertex {
                        pos: Pos2::ZERO,
                        uv: pos2(u, 1. - v),
                        color: Color32::WHITE,
                    })
                }
                Some("f") => {
                    for w in words {
                        shell
                            .indices
                            .push(w.split('/').next().unwrap().parse::<u32>().unwrap() - 1)
                    }
                }
                _ => (),
            }
        }
        let im = image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/shell.png")))
            .map(|img| img.to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::from_pixel(1, 1, image::Rgba([55, 78, 99, 255])));
        if model.is_empty() {
            model.extend([
                [-2.88, 2.49, 1.6],
                [2.88, 2.49, 1.6],
                [2.88, -2.49, 1.6],
                [-2.88, -2.49, 1.6],
            ]);
            for _ in 0..4 {
                shell.vertices.push(epaint::Vertex {
                    pos: Pos2::ZERO,
                    uv: Pos2::ZERO,
                    color: Color32::WHITE,
                });
            }
            shell.indices.extend([0, 1, 2, 0, 2, 3]);
        }
        let texture = ctx.load_texture(
            "television",
            ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im),
            TextureOptions::LINEAR,
        );
        // Bake the cool key light once into the existing OBJ vertices.
        for ((v, [nx, ny, nz]), [_, y, _]) in shell.vertices.iter_mut().zip(normals).zip(&model) {
            let key = (-0.48 * nx + 0.76 * ny + 0.44 * nz).max(0.);
            let value = (0.56 + 0.46 * key + 0.045 * y).clamp(0.38, 1.);
            v.color = Color32::from_rgb(
                (212. * value) as u8,
                (231. * value) as u8,
                (255. * value) as u8,
            );
        }
        shell.texture_id = texture.id();
        let mut faces: Vec<_> = shell
            .indices
            .chunks_exact(3)
            .map(|f| [f[0], f[1], f[2]])
            .collect();
        faces.sort_by_key(|f| {
            f.iter()
                .map(|i| (model[*i as usize][2] * 1000.) as i32)
                .sum::<i32>()
        });
        shell.indices = faces.into_iter().flatten().collect();
        Self {
            cells: vec![],
            auto_pick: false,
            result_ready: false,
            light: !launch_args().any(|a| a == "--flat"),
            heights: Default::default(),
            model,
            shell,
            texture,
            reading: None,
            start: None,
            closing: None,
            result: None,
            frozen: vec![],
        }
    }
    pub fn holds(&self, id: TextureId) -> bool {
        self.frozen
            .iter()
            .chain(self.result.iter().map(|r| &r.1))
            .any(|c| c.frame.is_some_and(|f| f.0 == id))
    }
    pub fn active(&self) -> bool {
        self.start.is_some()
    }
    pub fn reset(&mut self) {
        self.reading = None;
        self.closing = None;
        self.start = None;
        self.result = None;
        self.frozen.clear()
    }
    pub fn clear_heights(&mut self) {
        self.heights.clear()
    }
    pub fn height(&mut self, z: usize, i: usize, target: f32, time: f64) -> f32 {
        let (start, end, at) = self.heights.entry((z, i)).or_insert((target, target, time));
        let u = ((time - *at) / 0.38).clamp(0., 1.) as f32;
        let value = *start + (*end - *start) * u * u * (3. - 2. * u);
        if *end != target {
            *start = value;
            *end = target;
            *at = time;
        }
        value
    }
    pub fn draw(
        &self,
        p: &Painter,
        rect: Rect,
        frame: FrameUV,
        phase: f32,
        offset: Vec2,
        lift: f32,
    ) {
        let brightness = (1. + lift * 1.10).clamp(0.38, 1.);
        let project = |x: f32, y: f32, z: f32| {
            let x = x / 5.803 + offset.x;
            let y = y / 5.803 - offset.y;
            let z = (z - 1.9) / 5.803 + lift;
            let (s, c) = (phase * 0.39).sin_cos();
            let depth = x * s - z * c;
            let factor = 1. / (1. + depth * 0.49).max(0.35);
            rect.center()
                + vec2(
                    (x * c + z * s) * factor,
                    (-y + depth * (0.18 - 0.10 * phase)) * factor,
                ) * rect.width()
        };
        // Reject fully clipped TVs before copying the OBJ or generating the curved screen.
        if phase == 0. {
            if !p.clip_rect().intersects(rect.expand(rect.width() * 0.16)) {
                return;
            }
        } else if offset != Vec2::ZERO {
            let mut bbox = Rect::NOTHING;
            for x in [-2.91, 2.91] {
                for y in [-2.56, 2.56] {
                    for z in [-2., 2.02] {
                        bbox.extend_with(project(x, y, z))
                    }
                }
            }
            if !p.clip_rect().intersects(bbox) {
                return;
            }
        }
        let mut shell = self.shell.clone();
        shell.texture_id = self.texture.id();
        for (v, [x, y, z]) in shell.vertices.iter_mut().zip(&self.model) {
            v.color = if self.light {
                let c = v.color;
                Color32::from_rgb(
                    (c.r() as f32 * brightness) as u8,
                    (c.g() as f32 * brightness) as u8,
                    (c.b() as f32 * brightness) as u8,
                )
            } else {
                Color32::from_gray((255. * brightness) as u8)
            };
            v.pos = project(*x, *y, *z)
        }
        p.add(Shape::mesh(shell));
        let (id, uv) = frame.unwrap_or((TextureId::default(), Rect::ZERO));
        let mut screen = Mesh::with_texture(id);
        let close = phase > 0. && offset == Vec2::ZERO;
        let n = if close {
            20
        } else if phase > 0. {
            10
        } else {
            6
        };
        screen.vertices.reserve(((n + 1) * (n + 1)) as usize);
        screen.indices.reserve((6 * n * n) as usize);
        for j in 0..=n {
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let v = j as f32 / n as f32;
                let x = 2. * u - 1.;
                let y = 2. * v - 1.;
                let bend = x * x * y * y;
                let pos = project(
                    2.64 * x * (1. - 0.048 * bend),
                    0.19 - 2.13 * y * (1. - 0.055 * bend),
                    1.82 + 0.18 * (1. - x * x) * (1. - y * y),
                );
                let color = if frame.is_some() {
                    let shade = if self.light {
                        1. - 0.105 * (x * x + y * y) - 0.065 * y
                    } else {
                        1.
                    };
                    Color32::from_gray(((255. - 30. * bend) * brightness * shade) as u8)
                } else {
                    BG
                };
                screen.vertices.push(epaint::Vertex {
                    pos,
                    uv: uv.min + vec2(u * uv.width(), v * uv.height()),
                    color,
                });
                if i < n && j < n {
                    let a = j * (n + 1) + i;
                    screen
                        .indices
                        .extend([a, a + 1, a + n + 1, a + 1, a + n + 2, a + n + 1]);
                }
            }
        }
        p.add(Shape::mesh(screen));
        if !self.light {
            return;
        }
        // A single untextured mesh for all highlights. No blur buffers or extra render targets.
        let mut m = Mesh::default();
        let strips = if close { 74 } else { 10 };
        m.vertices.reserve_exact(4 * strips);
        m.indices.reserve_exact(6 * strips);
        let gleam = |a: f32| {
            let k = a * brightness;
            Color32::from_rgba_premultiplied((0.51 * k) as u8, (0.77 * k) as u8, k as u8, 0)
        };
        let mut strip = |a: Pos2, b: Pos2, c: Pos2, d: Pos2, ca: Color32, cb: Color32| {
            let i = m.vertices.len() as u32;
            for (pos, color) in [(a, ca), (b, ca), (c, cb), (d, cb)] {
                m.colored_vertex(pos, color)
            }
            m.indices.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
        };
        let pt = |x, y| project(x, y, 1.91);
        let clear = Color32::TRANSPARENT;
        // Cast metal bezel and a thin catchlight on the top bevel.
        strip(
            pt(-2.86, 2.51),
            pt(2.86, 2.51),
            pt(-2.86, -2.50),
            pt(2.86, -2.50),
            gleam(35.),
            gleam(9.),
        );
        strip(
            pt(-2.86, 2.51),
            pt(2.86, 2.51),
            pt(-2.82, 2.39),
            pt(2.82, 2.39),
            gleam(83.),
            clear,
        );
        strip(
            pt(-2.87, 2.46),
            pt(-2.87, -2.45),
            pt(-2.73, 2.38),
            pt(-2.73, -2.39),
            gleam(41.),
            clear,
        );
        strip(
            pt(-2.78, -2.46),
            pt(2.78, -2.46),
            pt(-2.78, -2.05),
            pt(2.78, -2.05),
            Color32::from_black_alpha(94),
            clear,
        );
        // Curved glass reflection anchored to the TV, moving with the camera.
        let glass = |x: f32, y: f32| {
            let bend = x * x * y * y;
            project(
                2.64 * x * (1. - 0.048 * bend),
                0.19 - 2.13 * y * (1. - 0.055 * bend),
                1.82 + 0.18 * (1. - x * x) * (1. - y * y),
            )
        };
        let count = if close { 14 } else { 3 };
        for j in 0..count {
            let a = 2. * j as f32 / count as f32 - 1.;
            let b = 2. * (j + 1) as f32 / count as f32 - 1.;
            let line = |x: f32| -0.9 + 0.15 * (x + 0.14 * phase).powi(2) + 0.054 * x;
            let strength = if frame.is_some() { 34. } else { 72. };
            strip(
                glass(a, -1.),
                glass(b, -1.),
                glass(a, line(a)),
                glass(b, line(b)),
                clear,
                gleam(strength),
            );
            strip(
                glass(a, line(a)),
                glass(b, line(b)),
                glass(a, line(a) + 0.29),
                glass(b, line(b) + 0.29),
                gleam(strength),
                clear,
            );
            if close {
                strip(
                    glass(a, -1.),
                    glass(b, -1.),
                    glass(a, -0.925),
                    glass(b, -0.925),
                    Color32::from_black_alpha(108),
                    clear,
                );
                strip(
                    glass(a, 1.),
                    glass(b, 1.),
                    glass(a, 0.86),
                    glass(b, 0.86),
                    Color32::from_black_alpha(112),
                    clear,
                );
                strip(
                    glass(a, line(a) + 0.007),
                    glass(b, line(b) + 0.007),
                    glass(a, line(a) + 0.026),
                    glass(b, line(b) + 0.026),
                    gleam(16.),
                    clear,
                );
            }
        }
        p.add(Shape::mesh(m));
    }
    pub fn sound_clip(&self, time: f64) -> Option<(&str, f64, f64)> {
        self.result
            .as_ref()
            .filter(|v| self.result_ready && !v.2.is_empty())
            .map(|v| (v.2.as_str(), v.3, time - v.3))
    }
    pub fn show(&mut self, ctx: &Context, r: &mut Play, art: &mut art::Art, time: f64) {
        let result = self.result.clone();
        let live_result = result.is_some() && self.closing.is_none() && r.prompt.is_some() && !r.ended;
        let (o, focus) = if let Some((o, mut cell, clip, t)) = result.clone() {
            if live_result {
                // Preserve the camera pose but sample the current atlas UV, not the click frame.
                if let Some(live) = self.cells.iter().find(|c| c.i == cell.i) {
                    cell.frame = live.frame.or(cell.frame);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
            if !clip.is_empty() {
                art.prioritize(&clip);
                if let Some(frame) = art.frame(
                    &ctx.layer_painter(LayerId::background()),
                    &r.d,
                    &clip,
                    if o["obstacleAt"].is_u64() {
                        art.clip_time(&clip, if self.result_ready { time - t } else { 0. })
                    } else {
                        time - t
                    },
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                ) {
                    if !self.result_ready {
                        self.result_ready = true;
                        if let Some(result) = self.result.as_mut() {
                            result.3 = time;
                        }
                    }
                    cell.frame = Some(frame)
                }
            }
            (o, cell)
        } else if let Some(o) = r.prompt.clone() {
            let Some(cell) = self
                .cells
                .iter()
                .find(|c| c.i == r.obstacle_at().unwrap_or(r.pos))
                .copied()
            else {
                return;
            };
            (o, cell)
        } else {
            self.reset();
            return;
        };
        let age = (time - *self.start.get_or_insert(time)) as f32;
        let phase = if let Some(t) = self.closing {
            let d = ((time - t) / 0.30) as f32;
            if d >= 1. {
                self.reset();
                return;
            }
            1. - d * d * (3. - 2. * d)
        } else {
            1. - (1. - (age / 0.42).clamp(0., 1.)).powi(3)
        };
        let bounds = ctx.screen_rect();
        let w = (bounds.width() * 0.94).min(bounds.height() * 1.83);
        let view = Rect::from_center_size(bounds.center(), vec2(w, w * 0.56));
        let target = Rect::from_center_size(
            view.min + vec2(w * 0.324, w * 0.285),
            vec2(w * 0.552, w * 0.492),
        );
        let rect = Rect::from_min_max(
            focus.rect.min.lerp(target.min, phase),
            focus.rect.max.lerp(target.max, phase),
        );
        let mut picked = None;
        let mut leave = ctx.input(|i| i.key_pressed(Key::Escape));
        Modal::new(Id::new("tv stage"))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((207. * phase) as u8))
            .show(ctx, |ui| {
                let (area, _) = ui.allocate_exact_size(view.size(), Sense::hover());
                let p = ui.painter().with_clip_rect(Rect::from_min_max(
                    bounds.min.lerp(area.min, phase),
                    bounds.max.lerp(area.max, phase),
                ));
                p.rect_filled(
                    area,
                    14.,
                    Color32::from_rgba_unmultiplied(8, 12, 18, (255. * phase) as u8),
                );
                let cells = if result.is_some() && !live_result {
                    &self.frozen
                } else {
                    &self.cells
                };
                let mut order = cells.iter().collect::<Vec<_>>();
                order.sort_by(|a, b| {
                    let key = |c: &Cell| {
                        c.lift
                            - phase * 0.39 * (c.rect.center().x - focus.rect.center().x)
                                / focus.rect.width()
                    };
                    key(a).total_cmp(&key(b))
                });
                for cell in order {
                    if cell.i == focus.i {
                        continue;
                    }
                    let delta = cell.rect.center() - focus.rect.center();
                    let offset = delta.x / (focus.rect.width() + 3.6);
                    let dy = delta.y / (focus.rect.height() + 3.6);
                    if phase > 0.89 && (dy.abs() > 2.1 || offset.abs() > 3.1) {
                        continue;
                    }
                    if offset < -1.1 && phase > 0.6 {
                        continue;
                    }
                    let center = rect.center()
                        + vec2(
                            offset * 3.6 * (1. - phase),
                            dy * (rect.height() + 3.6) * (1. - phase),
                        );
                    let rr = Rect::from_center_size(center, rect.size());
                    self.draw(
                        &p,
                        rr,
                        cell.frame,
                        phase,
                        vec2(offset, dy * 0.895 * phase),
                        cell.lift,
                    );
                }
                p.rect_filled(area, 10., Color32::from_black_alpha((77. * phase) as u8));
                self.draw(
                    &p,
                    rect,
                    focus.frame,
                    phase,
                    Vec2::ZERO,
                    focus.lift + phase * 0.035,
                );
                if phase < 0.85 || self.closing.is_some() {
                    return;
                }
                let options = arr(&o["options"]);
                let single = result.is_some()
                    || options.is_empty()
                    || options.len() == 1
                        && matches!(st(&options[0]["label"]), "继续" | "结束对话");
                let body = if result.is_some() {
                    r.note.as_str()
                } else {
                    st(&o["text"])
                };
                let speed = num(&r.d["quest"]["lettersPerSecond"]);
                let mut shown = body;
                if single && speed > 0 && !body.is_empty() {
                    if !self.reading.as_ref().is_some_and(|v| v.0 == body) {
                        self.reading = Some((body.to_owned(), time));
                    }
                    let elapsed = time - self.reading.as_ref().unwrap().1;
                    let n = (elapsed * speed as f64) as usize;
                    if let Some((i, _)) = body.char_indices().nth(n + 1) {
                        shown = &body[..i];
                    }
                } else {
                    self.reading = None;
                }
                let lines = body
                    .lines()
                    .map(|s| s.chars().count() / 23 + 1)
                    .sum::<usize>()
                    .max(1);
                let unit = (w / 1600.).clamp(0.65, 1.65);
                let height = (if single { 205. } else { 253. + options.len() as f32 * 96. }) * unit
                    + (lines - 1) as f32 * 24. * unit;
                let side = Rect::from_min_max(
                    area.min + vec2(w * if w < 1050. { 0.41 } else { 0.59 }, ((area.height() - height) * 0.42).max(12.)),
                    area.max - vec2(12., 12.),
                );
                ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                    ui.set_opacity(((phase - 0.85) / 0.15).clamp(0., 1.));
                    ui.spacing_mut().item_spacing.y = 9.;
                    ScrollArea::vertical()
                        .id_salt(("dialog", st(&o["id"]), body, result.is_some()))
                        .max_height(side.height())
                        .show(ui, |ui| {
                            let width = ui.available_width();
                            let name = st(&o["name"]);
                            let rim = Color32::from_gray(49);
                            let font = (20. * unit).max(15.);
                            let pad = 35. * unit;
                            let label = Frame::new()
                                .fill(rim)
                                .stroke((2. * unit, Color32::BLACK))
                                .corner_radius(22. * unit)
                                .inner_margin(Margin::symmetric((30. * unit) as i8, (6. * unit) as i8))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(if name.is_empty() {
                                            "事件"
                                        } else {
                                            name
                                        })
                                        .font(dialog_font((19. * unit).max(15.)))
                                        .color(
                                            match st(&o["nameColor"]) {
                                                "red" => Color32::from_rgb(245, 73, 65),
                                                "green" => Color32::from_rgb(131, 228, 55),
                                                _ => Color32::WHITE,
                                            },
                                        ),
                                    );
                                });
                            ui.add_space(-ui.spacing().item_spacing.y - 7. * unit);
                            ui.spacing_mut().item_spacing.y = 17. * unit;
                            let text = if body.is_empty() {
                                if single {
                                    "…"
                                } else {
                                    "请选择行动。"
                                }
                            } else {
                                body
                            };
                            let galley = lettering(
                                ui.painter(),
                                text,
                                font,
                                (width - pad * 2.).max(10.),
                                Color32::WHITE,
                                &o["textColors"],
                            );
                            let (card, response) = ui.allocate_exact_size(
                                vec2(width, (galley.size().y + 112. * unit).max(if single { 165. } else { 216. } * unit)),
                                if single {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            let paint = ui.painter();
                            let tab = label.response.rect;
                            paint.rect(card, 29. * unit, rim, (2. * unit, Color32::BLACK), StrokeKind::Inside);
                            paint.rect_filled(Rect::from_min_max(pos2(card.left()+2.*unit,card.top()-3.*unit),pos2(tab.right()-12.*unit,card.top()+30.*unit)), 0., rim);
                            paint.line_segment([card.left_top()-vec2(-unit,7.*unit),card.left_top()+vec2(unit,31.*unit)],(2.*unit,Color32::BLACK));
                            paint.rect(card.shrink(8.*unit), 22.*unit, Color32::from_gray(23), (2.*unit, Color32::BLACK), StrokeKind::Inside);
                            let inner = card.shrink(11. * unit);
                            let full_uv = Rect::from_min_max(Pos2::ZERO, pos2(1.,1.));
                            if let Some((id,uv)) = art.frame(paint, &V::Null, "HollowEventFrameBg", 0., full_uv) {
                                paint.image(id, inner, uv, Color32::WHITE);
                            }
                            // Inset halftone; keep the outer frame and footer clear.
                            let pitch = (5. * unit).max(4.);
                            let mut mesh = epaint::Mesh::default();
                            for row in 0..(inner.height()/pitch) as usize {
                                let y = inner.top() + (row as f32 + 0.5)*pitch;
                                let fade = (inner.bottom()-y)/inner.height();
                                let pad = if y-inner.top()<14.*unit || inner.bottom()-y<14.*unit {14.*unit} else {2.*unit};
                                let mut x = inner.left()+pad+pitch*(0.5*(row%2) as f32 + 0.5);
                                while x < inner.right()-pad {
                                    mesh.add_colored_rect(Rect::from_center_size(pos2(x,y),Vec2::splat(pitch*0.36)), Color32::from_black_alpha((25.+55.*fade) as u8));
                                    x += pitch;
                                }
                            }
                            paint.add(epaint::Shape::mesh(mesh));
                            let active = if shown != body {
                                lettering(
                                    paint,
                                    shown,
                                    font,
                                    (width - pad * 2.).max(10.),
                                    Color32::WHITE,
                                    &o["textColors"],
                                )
                            } else {
                                galley
                            };
                            ink(paint, card.min + vec2(pad, 27. * unit), active, None);
                            if single {
                                let next = response.clicked()
                                    || ctx.input(|i| {
                                        i.key_pressed(Key::Enter)
                                            || i.key_pressed(Key::Space)
                                            || i.key_pressed(Key::Num1)
                                    });
                                paint.text(
                                    card.right_bottom() - vec2(24., 12.),
                                    Align2::RIGHT_BOTTOM,
                                    "»",
                                    FontId::proportional(28.),
                                    if response.hovered() {
                                        GOLD
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                                response.on_hover_cursor(CursorIcon::PointingHand);
                                if next {
                                    if shown != body {
                                        self.reading = Some((body.to_owned(), time - 3600.));
                                        return;
                                    }
                                    if result.is_some() || options.is_empty() {
                                        leave = true
                                    } else if r.enabled(&options[0]) {
                                        picked = Some(options[0].clone())
                                    }
                                }
                                return;
                            }
                            let foot = Rect::from_min_max(
                                card.left_bottom() + vec2(11., -54.) * unit,
                                card.max - vec2(11., 11.) * unit,
                            );
                            paint.rect_filled(foot, 9., Color32::from_black_alpha(110));
                            let stats = format!(
                                "体力  {} / {}      金币  {}",
                                r.get("hp"),
                                r.get("max"),
                                r.get("money")
                            );
                            let caption = o["footer"]
                                .as_str()
                                .filter(|s| !s.is_empty())
                                .unwrap_or(&stats);
                            let foot_text = lettering(
                                paint,
                                caption,
                                font * 0.92,
                                foot.width() - 26.,
                                GOLD,
                                &V::Null,
                            );
                            ink(
                                paint,
                                foot.left_center() + vec2(15., -foot_text.size().y / 2.),
                                foot_text,
                                None,
                            );
                            for (j, a) in options.iter().enumerate() {
                                let enabled = r.enabled(a);
                                let (icon, tone) = option_style(a);
                                let mut extra = vec![];
                                if !st(&a["hint"]).is_empty() {
                                    extra.push(st(&a["hint"]).to_owned())
                                }
                                for (key, title) in [("hp", "体力"), ("coins", "金币")] {
                                    let n = num(&a[key]);
                                    if n != 0 {
                                        extra.push(format!("{title} {n:+}"))
                                    }
                                }
                                if let Some(b) = a["enemy"].as_object() {
                                    extra.push(format!(
                                        "敌方体力 {}  攻 {}  防 {}",
                                        r.enemy_health(a),
                                        b.get("attack").map(num).unwrap_or(0),
                                        b.get("defense").map(num).unwrap_or(0)
                                    ));
                                }
                                if !enabled && !st(&a["hint"]).starts_with("录像未选") {
                                    extra.push("条件不足".into())
                                }
                                let name = a["label"]
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("继续");
                                let indent = width * 0.135;
                                let avail = (width - indent - 116. * unit).max(24.);
                                let title = lettering(
                                    ui.painter(),
                                    name,
                                    font * 0.91,
                                    avail,
                                    Color32::WHITE,
                                    &o["textColors"],
                                );
                                let sub = lettering(
                                    ui.painter(),
                                    &extra.join("    "),
                                    font * 0.78,
                                    avail,
                                    Color32::from_gray(213),
                                    &o["hintColors"],
                                );
                                let sub_h = if extra.is_empty() {
                                    0.
                                } else {
                                    sub.size().y + 4.
                                };
                                let h = title.size().y + sub_h;
                                let (mut bar, _) = ui.allocate_exact_size(
                                    vec2(width, (h + 18. * unit).max(79. * unit)),
                                    Sense::hover(),
                                );
                                bar.min.x += indent;
                                let res =
                                    ui.interact(bar, ui.id().with(("option", j)), Sense::click());
                                let hot = enabled && res.hovered();
                                let paint = ui.painter();
                                let yellow = Color32::from_rgb(255, 222, 20);
                                let dark = Color32::from_rgb(7, 8, 9);
                                let radius = bar.height() / 2.;
                                paint.rect(bar, radius, rim, (2. * unit, Color32::BLACK), StrokeKind::Inside);
                                paint.rect(bar.shrink(6. * unit), radius - 6. * unit, if hot { yellow } else { dark }, (2. * unit, Color32::BLACK), StrokeKind::Inside);
                                let center = bar.left_center() + vec2(40. * unit, 0.);
                                let tint = if enabled { tone } else { Color32::GRAY };
                                paint.circle_filled(center, 29. * unit, Color32::BLACK);
                                if icon == "IconEventInfoBG" || !hud::sprite(art, paint, icon, center, 50. * unit, tint) {
                                    paint.circle_stroke(center, 23. * unit, (5. * unit, tint));
                                    for (row, len) in [18., 18., 7.].into_iter().enumerate() {
                                        let start = center + vec2(-9., row as f32 * 8. - 9.) * unit;
                                        paint.line_segment([start, start + vec2(len * unit, 0.)], (4. * unit, tint));
                                    }
                                    let badge = center + vec2(10., 11.) * unit;
                                    paint.circle_filled(badge, 8. * unit, Color32::BLACK);
                                    paint.circle_stroke(badge, 6. * unit, (4. * unit, tint));
                                }
                                let pos = bar.left_center() + vec2(79. * unit, -h * 0.5);
                                let fg = if hot {
                                    dark
                                } else if enabled {
                                    Color32::WHITE
                                } else {
                                    Color32::GRAY
                                };
                                ink(
                                    paint,
                                    pos,
                                    title,
                                    if hot || !enabled { Some(fg) } else { None },
                                );
                                if sub_h > 0. {
                                    ink(
                                        paint,
                                        pos + vec2(0., h - sub_h + 4.),
                                        sub,
                                        if hot {
                                            Some(dark)
                                        } else if !enabled {
                                            Some(Color32::GRAY)
                                        } else {
                                            None
                                        },
                                    );
                                }
                                if j < 9 {
                                    paint.text(
                                        bar.right_top() + vec2(-28., 21.) * unit,
                                        Align2::CENTER_CENTER,
                                        (j + 1).to_string(),
                                        dialog_font((14. * unit).max(12.)),
                                        if hot { dark } else { DIM },
                                    );
                                }
                                if enabled
                                    && (res.clicked()
                                        || [
                                            Key::Num1,
                                            Key::Num2,
                                            Key::Num3,
                                            Key::Num4,
                                            Key::Num5,
                                            Key::Num6,
                                            Key::Num7,
                                            Key::Num8,
                                            Key::Num9,
                                        ]
                                        .get(j)
                                        .is_some_and(|k| ctx.input(|i| i.key_pressed(*k))))
                                {
                                    picked = Some(a.clone())
                                }
                            }
                            if ui.link("返回地图    Esc").clicked() {
                                leave = true
                            }
                        });
                });
            });
        if self.closing.is_some() {
            return;
        }
        if leave {
            if result.is_some() && r.prompt.is_some() {
                self.result = None;
                self.frozen.clear();
                return;
            }
            if result.is_none() {
                r.cue("cancel", "");
                r.prompt = None;
                self.frozen = self.cells.clone();
                self.result = Some((o, focus, String::new(), time));
            }
            self.closing = Some(time);
            return;
        }
        if self.auto_pick {
            self.auto_pick = false;
            picked = arr(&o["options"]).first().filter(|v| r.enabled(v)).cloned()
        }
        if let Some(a) = picked {
            self.result_ready = false;
            r.choose(&a, time);
            r.effect = Default::default(); // The modal plays this result itself.
            if a["type"] != "离开"
                && (!st(&a["clip"]).is_empty()
                    || !st(&a["result"]).is_empty()
                    || a["enemy"]["rounds"] == true
                    || r.ended)
            {
                self.frozen = self.cells.clone();
                let mut panel = o;
                if let Some(color) = a["resultDetailColor"].as_str() {
                    panel["textColors"] = json!({});
                    for line in r.note.lines().skip(1).filter(|line| !line.is_empty()) {
                        panel["textColors"][line] = json!(color);
                    }
                }
                if !st(&a["resultTitle"]).is_empty() {
                    panel["name"] = a["resultTitle"].clone();
                }
                self.result = Some((panel, focus, st(&a["clip"]).into(), time));
            } else if r.prompt.is_none() {
                self.frozen = self.cells.clone();
                self.result = Some((o, focus, String::new(), time));
                self.closing = Some(time);
            }
        }
    }
}
