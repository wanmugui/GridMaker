use super::*;
use std::collections::BTreeSet;
type Cells = BTreeSet<usize>;
enum Drag {
    Box(usize, Cells),
    Move(usize),
    Paint(usize),
}
#[derive(Default)]
pub struct Canvas {
    pub pan: Vec2,
    follow_player: bool,
    editor_view: Option<(Vec2, f32)>,
    cells: Cells,
    drag: Option<Drag>,
    scene: Option<(usize, usize, usize, bool)>,
}
fn bounds(a: usize, b: usize, w: usize) -> Cells {
    let (x, y) = (a % w, a / w);
    let (xx, yy) = (b % w, b / w);
    (y.min(yy)..=y.max(yy))
        .flat_map(|r| (x.min(xx)..=x.max(xx)).map(move |col| r * w + col))
        .collect()
}
fn line(a: usize, b: usize, w: usize) -> Vec<usize> {
    let (x, y) = ((a % w) as f32, (a / w) as f32);
    let (dx, dy) = ((b % w) as f32 - x, (b / w) as f32 - y);
    let n = dx.abs().max(dy.abs()) as usize;
    (1..=n)
        .map(|j| {
            let t = j as f32 / n as f32;
            (x + t * dx).round() as usize + w * (y + t * dy).round() as usize
        })
        .collect()
}
fn shifted(i: usize, a: usize, b: usize, w: usize, h: usize) -> Option<usize> {
    let x = (i % w + b % w).checked_sub(a % w)?;
    let y = (i / w + b / w).checked_sub(a / w)?;
    (x < w && y < h).then_some(y * w + x)
}
fn destinations(
    d: &V,
    z: usize,
    src: &Cells,
    a: usize,
    b: usize,
) -> Result<Vec<usize>, &'static str> {
    let w = ix(&d["w"]);
    let h = ix(&d["h"]);
    src.iter()
        .map(|&i| {
            let j = shifted(i, a, b, w, h).ok_or("选区超出地图边界")?;
            let c = &layer(d, z)[j];
            if !src.contains(&j)
                && (!matches!(st(&c["t"]), "floor" | "blank" | "wall")
                    || c["route17"].is_object()
                    || c["box"] == true
                    || !st(&c["ref"]).is_empty()
                    || !st(&c["bg"]).is_empty()
                    || c["img"].is_number()
                    || c["event16"].is_object()
                    || c["pages17"].is_array()
                    || !st(&c["name"]).is_empty()
                    || !st(&c["text"]).is_empty())
            {
                return Err("目标已有内容，请移到空格或普通通路");
            }
            Ok(j)
        })
        .collect()
}
fn relocate(d: &mut V, z: usize, src: &Cells, a: usize, b: usize) -> Result<Cells, &'static str> {
    let dest = destinations(d, z, src, a, b)?;
    if a == b {
        return Ok(src.clone());
    }
    let w = ix(&d["w"]);
    let h = ix(&d["h"]);
    let mut next = d.clone();
    let l = layer_mut(&mut next, z);
    for &i in src {
        l[i] = json!({"t":"blank"});
    }
    for (&i, &j) in src.iter().zip(&dest) {
        l[j] = layer(d, z)[i].clone();
    }
    for k in 0..maps(d) {
        for c in list(layer_mut(&mut next, k)) {
            let r = &c["route17"];
            if !r["z"].is_u64() || ix(&r["z"]) != z || ix(&r["x"]) >= w || ix(&r["y"]) >= h {
                continue;
            }
            let j = ix(&r["y"]) * w + ix(&r["x"]);
            if src.contains(&j) {
                let to = shifted(j, a, b, w, h).unwrap();
                c["route17"]["x"] = json!(to % w);
                c["route17"]["y"] = json!(to / w);
            } else if dest.contains(&j) {
                return Err("目标是另一条连接的落点，请先移除连接");
            }
        }
    }
    *d = next;
    Ok(dest.into_iter().collect())
}
fn cell_at(pos: Pos2, base: Pos2, step: Vec2, w: usize, h: usize) -> Option<usize> {
    let q = (pos - base) / step;
    (q.x >= 0. && q.y >= 0. && q.x < w as f32 && q.y < h as f32)
        .then(|| q.y as usize * w + q.x as usize)
}
impl Maker {
    pub fn clear_selection(&mut self) {
        self.canvas_state.cells.clear();
        self.canvas_state.drag = None;
    }
    pub fn select_all(&mut self) {
        self.tool = Tool::Pick;
        self.canvas_state.cells = (0..ix(&self.d["w"]) * ix(&self.d["h"])).collect()
    }
    fn batch(&mut self, erase: bool) {
        let cells = self.canvas_state.cells.clone();
        if cells.is_empty() {
            return;
        }
        let n = cells.len();
        if !erase
            && self.tool == Tool::Tile
            && matches!(self.paint.as_str(), "start" | "fall" | "board102070101")
            && n > 1
        {
            self.note = "出发点和坠落点请单独放置".into();
            return;
        }
        let old = self.sel;
        for &i in &cells {
            if erase {
                self.sel = i;
                self.unlink();
                layer_mut(&mut self.d, self.z)[i] = json!({"t":"blank"});
            } else {
                self.paint_at(i)
            }
        }
        self.sel = old;
        self.tool = Tool::Pick;
        self.page = 0;
        self.note = format!(
            "已{} {n} 格，可用 Ctrl+Z 撤销",
            if erase { "擦除" } else { "填充" }
        );
    }
    pub fn canvas_bar(&mut self, ui: &mut Ui) {
        let (z, d) = self
            .run
            .as_ref()
            .map(|r| (r.z, &r.d))
            .unwrap_or((self.z, &self.d));
        let scene = (z, ix(&d["w"]), ix(&d["h"]), self.run.is_some());
        if self.canvas_state.scene != Some(scene) {
            let s = &mut self.canvas_state;
            if scene.3 {
                // A standalone game has no preceding editor frame.
                if !s.scene.is_some_and(|prev| prev.3) {
                    s.follow_player = d["quest"]["follow"] == true;
                    if s.scene.is_some() {
                        s.editor_view = Some((s.pan, self.zoom));
                    }
                }
                self.zoom = 1.;
                s.pan = Vec2::ZERO;
            } else if let Some(prev) = s.scene {
                s.pan = Vec2::ZERO;
                if prev.3 {
                    if let Some((pan, zoom)) = s.editor_view.take() {
                        s.pan = pan;
                        self.zoom = zoom;
                    }
                }
            }
            self.canvas_state.scene = Some(scene);
            self.clear_selection()
        }
        if self.run.is_some() {
            return;
        }
        if launch_args().any(|a| a == "--smoke-selection")
            && launch_args().any(|a| a == "--smoke")
        {
            self.canvas_state.cells = bounds(scene.1 + 2, scene.1 * 2 + 4, scene.1);
        }
        let keys = !ui.ctx().wants_keyboard_input()
            && !self.level_picker
            && !self.guide.open
            && !self.audio.open
            && !self.avatar_open
            && self.size.is_none();
        if keys && ui.input(|i| i.modifiers.command && i.key_pressed(Key::A)) {
            self.select_all()
        }
        ui.horizontal(|ui| {
            ui.set_min_height(32.);
            let n = self.canvas_state.cells.len();
            if n > 0 {
                ui.colored_label(MINT, format!("选中 {n} 格"));
                if ui
                    .add_enabled(self.tool != Tool::Pick, Button::new("填充选区"))
                    .on_disabled_hover_text("先选择左侧画笔或背景")
                    .clicked()
                {
                    self.batch(false)
                }
                if ui.button("擦除选区").clicked()
                    || (keys && ui.input(|i| i.key_pressed(Key::Delete)))
                {
                    self.batch(true)
                }
                if ui.button("取消选择").clicked() {
                    self.clear_selection()
                }
                if ui.available_width() > 165. {
                    muted(ui, "拖动选区移动 · Shift 框选");
                }
            } else {
                ui.add(
                    Label::new(
                        RichText::new("左键框选 · Ctrl 多选 · 右键 / 中键拖动 · 滚轮缩放")
                            .color(DIM),
                    )
                    .truncate(),
                );
            }
        });
    }
    pub fn canvas(&mut self, ui: &mut Ui) {
        self.canvas_bar(ui);
        let (d, z, sel) = self
            .run
            .as_ref()
            .map(|r| (&r.d, r.z, r.pos))
            .unwrap_or((&self.d, self.z, self.sel));
        let (w, h) = (ix(&d["w"]), ix(&d["h"]));
        if !self.solo() {
        ui.horizontal(|ui| {
            title(ui, &map_name(d, z));
            muted(
                ui,
                format!("{} × {}   /   X {}   Y {}", w, h, sel % w + 1, sel / w + 1),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.run.is_some() {
                    let follow = &mut self.canvas_state.follow_player;
                    if ui.selectable_label(*follow, "跟随玩家").clicked() {
                        *follow = !*follow;
                        self.zoom = 1.;
                        self.canvas_state.pan = Vec2::ZERO;
                    }
                }
                if ui.button(if self.run.is_some() {"全盘"} else {"适应"}).clicked() {
                    self.canvas_state.follow_player=false;
                    self.zoom = 1.;
                    self.canvas_state.pan = Vec2::ZERO
                }
                ui.spacing_mut().slider_width = 100.;
                ui.add(Slider::new(&mut self.zoom, 0.45..=2.5).show_value(false));
            });
        });
        } // !self.solo()
        let size = ui.available_size().max(Vec2::splat(1.));
        let (full, res) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let editing = self.run.is_none();
        let locked = !editing && self.solo();
        let s = &mut self.canvas_state;
        let pt = ui.input(|i| i.pointer.interact_pos());
        let center = full.center();
        let panning = !locked && (res.dragged_by(PointerButton::Secondary) || res.dragged_by(PointerButton::Middle));
        if panning {
            s.pan += res.drag_delta();
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if !locked && res.hovered() && s.drag.is_none() && !panning {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if let Some(pos) = pt.filter(|_| wheel.abs() > 0.01) {
                let prev = self.zoom;
                self.zoom = (prev * (wheel * 0.0035).exp()).clamp(0.45, 2.5);
                let anchor = pos - center;
                s.pan = anchor - (anchor - s.pan) * (self.zoom / prev);
            }
        }
        if locked {
            // 成品模式固定镜头：不缩放、不平移，始终跟随玩家。
            s.pan = Vec2::ZERO;
            self.zoom = 1.;
        }
        // Fit the authored footprint, independent of current fog and player position.
        let follow = self.run.as_ref().filter(|_| s.follow_player);
        let mut low=vec2(w as f32,h as f32);
        let mut high=Vec2::ZERO;
        if !editing && follow.is_none() {
            for (i,c) in arr(layer(d,z)).iter().enumerate() {
                if matches!(st(&c["t"]), "" | "blank") { continue; }
                let at=vec2((i%w) as f32,(i/w) as f32);
                low=low.min(at);
                high=high.max(at+Vec2::splat(1.));
            }
        }
        if high==Vec2::ZERO { low=Vec2::ZERO; high=vec2(w as f32,h as f32); }
        let span=high-low;
        let unit = if follow.is_some() {
            (size.x / 9.3).min(size.y / 5.4)
        } else {
            ((size.x-26.)/span.x).min((size.y-24.)/span.y/0.9).clamp(1.,174.)
        } * self.zoom;
        let step = vec2(unit, unit * 0.9);
        let extent = step * vec2(w as f32, h as f32);
        let limit = (size + extent) * 0.5 - step.min(size) * 0.65;
        s.pan = s.pan.clamp(-limit, limit);
        let anchor = if let Some(r) = follow {
            let target = vec2((r.pos % w) as f32 + 0.5, (r.pos / w) as f32 + 0.5);
            let ctx = ui.ctx();
            vec2(
                ctx.animate_value_with_time(ui.id().with("follow-x"), target.x, 0.16),
                ctx.animate_value_with_time(ui.id().with("follow-y"), target.y, 0.16),
            ) * step
        } else {
            (low+high)*0.5*step
        };
        let base = center + s.pan - anchor;
        let at = |q| cell_at(q, base, step, w, h);
        let current = pt.filter(|&q| full.contains(q)).and_then(at);
        let (ctrl, shift, origin, down) = ui.input(|i| {
            (
                i.modifiers.command,
                i.modifiers.shift,
                i.pointer.press_origin(),
                i.pointer.primary_down(),
            )
        });
        let mut paint = vec![];
        let mut moved = None;
        let mut select = None;
        let mut preview = None;
        if editing && !panning {
            if res.drag_started_by(PointerButton::Primary) {
                if let Some(a) = origin.and_then(at) {
                    s.drag = Some(if ctrl || shift || self.tool == Tool::Pick {
                        if !ctrl && !shift && s.cells.contains(&a) {
                            Drag::Move(a)
                        } else {
                            Drag::Box(a, if ctrl { s.cells.clone() } else { Cells::new() })
                        }
                    } else {
                        s.cells.clear();
                        paint.push(a);
                        Drag::Paint(a)
                    });
                }
            }
            if let Some(drag) = &mut s.drag {
                match drag {
                    Drag::Box(a, prior) => {
                        if let Some(b) =
                            pt.and_then(|p| at(p.clamp(base, base + extent - Vec2::splat(0.1))))
                        {
                            s.cells = prior.union(&bounds(*a, b, w)).copied().collect();
                            select = Some(b);
                        }
                    }
                    Drag::Move(a) => {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        if let Some(b) = current {
                            preview = Some((*a, b));
                            if res.drag_stopped_by(PointerButton::Primary) {
                                moved = preview
                            }
                        }
                    }
                    Drag::Paint(last) => {
                        if let Some(b) = current {
                            paint.extend(line(*last, b, w));
                            *last = b;
                        }
                    }
                }
            }
            if res.secondary_clicked() {
                self.tool = Tool::Pick;
            }
            if res.clicked() || res.double_clicked() || res.secondary_clicked() {
                if let Some(i) = current {
                    if ctrl {
                        if !s.cells.remove(&i) {
                            s.cells.insert(i);
                            select = Some(i)
                        } else {
                            select = s.cells.first().copied()
                        }
                    } else if shift {
                        s.cells = bounds(sel, i, w);
                        select = Some(i)
                    } else if self.tool == Tool::Pick || res.double_clicked() {
                        s.cells = Cells::from([i]);
                        select = Some(i)
                    } else {
                        s.cells.clear();
                        paint.push(i)
                    }
                } else {
                    s.cells.clear()
                }
            }
        }
        if !down || panning {
            s.drag = None
        }
        self.draw_map(ui, full, base, step, unit, &res);
        if !editing {
            if res.clicked() && !self.tv.active() {
                if let Some(i) = current {
                    self.run
                        .as_mut()
                        .unwrap()
                        .step(i, ui.input(|i| i.time), &self.lib)
                }
            }
            return;
        }
        let p = ui.painter_at(full);
        let outline = |i: usize, color: Color32| {
            let rect =
                Rect::from_min_size(base + step * vec2((i % w) as f32, (i / w) as f32), step)
                    .shrink(1.);
            p.rect_filled(rect, 5., color.gamma_multiply(0.15));
            p.rect_stroke(rect, 5., Stroke::new(2_f32, color), StrokeKind::Inside);
        };
        let s = &self.canvas_state;
        for &i in &s.cells {
            outline(i, MINT)
        }
        if let Some((a, b)) = preview {
            match destinations(&self.d, self.z, &s.cells, a, b) {
                Ok(v) => {
                    for i in v {
                        outline(i, GOLD)
                    }
                }
                Err(_) => outline(b, Color32::LIGHT_RED),
            }
        }
        if let Some((a, b)) = moved {
            match relocate(&mut self.d, self.z, &self.canvas_state.cells, a, b) {
                Ok(cells) => {
                    self.canvas_state.cells = cells;
                    select = Some(b);
                    self.note = format!("已移动 {} 格", self.canvas_state.cells.len())
                }
                Err(msg) => self.note = msg.into(),
            }
        }
        if let Some(i) = select {
            self.tool = Tool::Pick;
            if self.sel != i {
                self.tab = 0;
            }
            self.paint_at(i);
            if res.double_clicked() {
                self.tab = 1
            }
        }
        for i in paint {
            self.paint_at(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlap_and_links() {
        let lib = load_library();
        let mut d=scenes::build(&lib,&json!({"maps":[{"rows":["#####","S...E","#####"]},{"rows":["#####","#...#","#####"]}],"links":[{"from":[1,2,2],"to":[2,2,2]}]})).unwrap();
        layer_mut(&mut d, 0)[7]["name"] = json!("保留");
        let cells = Cells::from([6, 7]);
        let src = d.clone();
        assert!(relocate(&mut d, 0, &cells, 6, 8).is_err());
        assert!(relocate(&mut d, 0, &cells, 7, 5).is_err());
        assert_eq!(d, src);
        assert_eq!(
            relocate(&mut d, 0, &cells, 6, 7).unwrap(),
            Cells::from([7, 8])
        );
        assert_eq!(layer(&d, 0)[6]["t"], "blank");
        assert_eq!(layer(&d, 0)[8]["name"], "保留");
        assert_eq!(layer(&d, 1)[6]["route17"]["x"], 2);
        scenes::check(&lib, &d).unwrap();
    }
    fn frame(ctx: &Context, m: &mut Maker, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| m.canvas(ui));
        });
    }
    #[cfg(local_pack)]
#[test]
    fn direct_play_matches_editor_camera() {
        for follow in [true, false] {
            for editor in [true, false] {
                let ctx = Context::default();
                let mut m = Maker::new(&ctx, None).unwrap();
                m.journey_start(0).unwrap();
                if editor {
                    let run = m.run.take();
                    frame(&ctx, &mut m, vec![]);
                    m.run = run;
                }
                m.run.as_mut().unwrap().d["quest"]["follow"] = follow.into();
                frame(&ctx, &mut m, vec![]);
                assert_eq!(m.canvas_state.follow_player, follow, "editor={editor}");
                assert_eq!(m.zoom, 1.);
                assert_eq!(m.canvas_state.pan, Vec2::ZERO);
            }
        }
    }
    fn drag(ctx: &Context, m: &mut Maker, a: Pos2, b: Pos2, button: PointerButton) {
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::default(),
        };
        frame(ctx, m, vec![Event::PointerMoved(a), click(a, true)]);
        frame(ctx, m, vec![Event::PointerMoved(a.lerp(b, 0.4))]);
        frame(ctx, m, vec![Event::PointerMoved(b)]);
        frame(ctx, m, vec![click(b, false)]);
    }
    #[cfg(local_pack)]
#[test]
    fn mouse_gestures() {
        let ctx = Context::default();
        let mut m = Maker::new(&ctx, None).unwrap();
        m.d = resized(&m.lib["maps"][1], &m.lib, 9, 5, true);
        m.z = 0;
        m.sel = 0;
        frame(&ctx, &mut m, vec![]);
        let orig = m.d.clone();
        m.tool = Tool::Tile;
        m.paint = "coin".into();
        for btn in [PointerButton::Secondary, PointerButton::Middle] {
            drag(&ctx, &mut m, pos2(200., 300.), pos2(300., 350.), btn);
            assert_eq!(m.canvas_state.pan, vec2(100., 50.));
            assert_eq!(m.d, orig);
            assert!(m.tool == Tool::Tile);
            m.canvas_state.pan = Vec2::ZERO;
        }
        m.tool = Tool::Pick;
        drag(
            &ctx,
            &mut m,
            pos2(180., 380.),
            pos2(390., 475.),
            PointerButton::Primary,
        );
        assert_eq!(m.canvas_state.cells, Cells::from([19, 20, 21, 28, 29, 30]));
        m.tool = Tool::Tile;
        m.batch(false);
        assert!(m
            .canvas_state
            .cells
            .iter()
            .all(|&i| layer(&m.d, 0)[i]["t"] == "coin"));
        drag(
            &ctx,
            &mut m,
            pos2(180., 380.),
            pos2(290., 380.),
            PointerButton::Primary,
        );
        assert_eq!(m.canvas_state.cells, Cells::from([20, 21, 22, 29, 30, 31]));
        assert_eq!(layer(&m.d, 0)[19]["t"], "blank");
        m.batch(true);
        assert!(m
            .canvas_state
            .cells
            .iter()
            .all(|&i| layer(&m.d, 0)[i]["t"] == "blank"));
        let before = m.d.clone();
        let mods = Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        let point = pos2(180., 380.);
        for pressed in [true, false] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                    modifiers: mods,
                    events: vec![
                        Event::PointerMoved(point),
                        Event::PointerButton {
                            pos: point,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: mods,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| m.canvas(ui));
                },
            );
        }
        assert!(m.canvas_state.cells.contains(&19));
        assert_eq!(m.canvas_state.cells.len(), 7);
        m.select_all();
        let mut text = String::from("abc");
        for events in [
            vec![],
            vec![Event::Key {
                key: Key::Delete,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
        ] {
            let _ = ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ui.text_edit_singleline(&mut text).request_focus();
                        m.canvas(ui);
                    });
                },
            );
        }
        assert_eq!(before, m.d);
        m.clear_selection();
        frame(&ctx, &mut m, vec![]);
        frame(
            &ctx,
            &mut m,
            vec![
                Event::PointerMoved(pos2(250., 350.)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., 40.),
                    modifiers: Modifiers::default(),
                },
            ],
        );
        assert!(m.zoom > 1. && m.canvas_state.pan.x > 0.);
        assert_eq!(before, m.d);
    }
}
