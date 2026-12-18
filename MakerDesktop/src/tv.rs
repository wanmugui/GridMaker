use super::*;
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
            light: !std::env::args().any(|a| a == "--flat"),
            heights: Default::default(),
            model,
            shell,
            texture,
            start: None,
            closing: None,
            result: None,
            frozen: vec![],
        }
    }
    pub fn active(&self) -> bool {
        self.start.is_some()
    }
    pub fn reset(&mut self) {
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
        let (o, focus) = if let Some((o, mut cell, clip, t)) = result.clone() {
            if !clip.is_empty() {
                if let Some(frame) = art.frame(
                    &ctx.layer_painter(LayerId::background()),
                    &r.d,
                    &clip,
                    time - t,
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
            let Some(cell) = self.cells.iter().find(|c| c.i == r.pos).copied() else {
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
            view.min + vec2(w * 0.278, w * 0.285),
            vec2(w * 0.383, w * 0.342),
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
                let cells = if result.is_some() {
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
                let accent = if arr(&o["options"])
                    .iter()
                    .any(|a| a["type"] == "战斗" || a["label"] == "迎战")
                {
                    Color32::from_rgb(255, 113, 75)
                } else {
                    GOLD
                };
                let side = Rect::from_min_max(
                    area.min + vec2(w * 0.525, w * 0.042),
                    area.max - vec2(w * 0.028, w * 0.032),
                );
                ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                    ui.set_opacity(((phase - 0.85) / 0.15).clamp(0., 1.));
                    ui.spacing_mut().item_spacing.y = 10.;
                    ScrollArea::vertical()
                        .id_salt(("tv", st(&o["name"]), result.is_some()))
                        .max_height(side.height())
                        .show(ui, |ui| {
                            Frame::new()
                                .fill(Color32::from_rgb(18, 21, 27))
                                .stroke(Stroke::new(2_f32, Color32::from_rgb(78, 82, 89)))
                                .corner_radius(18.)
                                .inner_margin(20.)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let name = st(&o["name"]);
                                    ui.label(
                                        RichText::new(if name.is_empty() {
                                            "事件"
                                        } else {
                                            name
                                        })
                                        .size(23.)
                                        .strong()
                                        .color(accent),
                                    );
                                    ui.separator();
                                    let text = if result.is_some() {
                                        r.note.as_str()
                                    } else {
                                        st(&o["text"])
                                    };
                                    ui.label(
                                        RichText::new(if text.is_empty() {
                                            "请选择行动。"
                                        } else {
                                            text
                                        })
                                        .size(20.)
                                        .color(Color32::WHITE),
                                    );
                                    ui.add_space(12.);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(
                                            MINT,
                                            format!("体力  {} / {}", r.get("hp"), r.get("max")),
                                        );
                                        ui.colored_label(GOLD, format!("金币  {}", r.get("money")));
                                    });
                                });
                            if result.is_some() {
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 52.],
                                        Button::new(RichText::new("继续     Enter").size(18.))
                                            .corner_radius(22.),
                                    )
                                    .clicked()
                                    || ctx.input(|i| i.key_pressed(Key::Enter))
                                {
                                    leave = true
                                }
                                return;
                            }
                            for (j, a) in arr(&o["options"]).iter().enumerate() {
                                let enabled = r.enabled(a);
                                let mut label = st(&a["label"]).to_string();
                                if label.is_empty() {
                                    label = "继续".into()
                                }
                                for (k, t) in [("hp", "体力"), ("coins", "金币")] {
                                    let n = num(&a[k]);
                                    if n != 0 {
                                        label += &format!("    {t} {n:+}")
                                    }
                                }
                                if let Some(b) = a["enemy"].as_object() {
                                    label += &format!(
                                        "   敌方体力 {} / 攻 {} / 防 {}",
                                        num(&b["hp"]),
                                        b.get("attack").map(num).unwrap_or(0),
                                        b.get("defense").map(num).unwrap_or(0)
                                    )
                                }
                                if !enabled {
                                    label += "    条件不足"
                                }
                                let color = if a["enemy"].is_object()
                                    || a["type"] == "战斗"
                                    || a["label"] == "迎战"
                                {
                                    accent
                                } else {
                                    Color32::WHITE
                                };
                                let b = Button::new(
                                    RichText::new(format!("  {}    {label}", j + 1))
                                        .size(18.)
                                        .color(color),
                                )
                                .wrap()
                                .min_size(vec2(ui.available_width(), 54.))
                                .corner_radius(25.)
                                .fill(Color32::from_rgb(12, 15, 20))
                                .stroke(Stroke::new(1.5_f32, Color32::from_rgb(89, 99, 112)));
                                let res = ui.add_enabled(enabled, b);
                                if res.hovered() {
                                    ui.painter().rect_stroke(
                                        res.rect,
                                        25.,
                                        Stroke::new(2_f32, GOLD),
                                        StrokeKind::Inside,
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
                            if ui.button("返回地图    Esc").clicked() {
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
                && (!st(&a["clip"]).is_empty() || !st(&a["result"]).is_empty() || r.ended)
            {
                self.frozen = self.cells.clone();
                self.result = Some((o, focus, st(&a["clip"]).into(), time));
            } else if r.prompt.is_none() {
                self.frozen = self.cells.clone();
                self.result = Some((o, focus, String::new(), time));
                self.closing = Some(time);
            }
        }
    }
}
