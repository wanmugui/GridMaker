use super::*;
#[derive(Default)]
pub struct Preview {
    names: Vec<(usize, String)>,
    query: String,
    location: Option<(usize, usize, String)>,
    index: Option<usize>,
    frame: f64,
    last: f64,
    paused: bool,
    ready: bool,
}
impl Preview {
    pub fn new(lib: &V) -> Self {
        let mut seen = std::collections::HashSet::new();
        let names = arr(&lib["sheets"])
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let name = st(&a[0]);
                seen.insert(name).then(|| (i, name.to_lowercase()))
            })
            .collect();
        Self {
            names,
            ..Default::default()
        }
    }
    fn select(&mut self, index: Option<usize>) {
        self.index = index;
        self.frame = 0.;
        self.paused = false;
        self.ready = false;
    }
    pub fn apply(&mut self, c: &mut V, key: &str) {
        if c["t"] == "talk" {
            c["talkArt"] = V::Null;
        }
        c["ref"] = json!(key);
        self.location = None;
        if c["pages17"][0].is_object() {
            c["pages17"][0]["ref"] = json!(key)
        }
        if c["event16"].is_object() {
            c["event16"]["ref"] = json!(key)
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lib: &V,
        art: &mut art::Art,
        c: &mut V,
        z: usize,
        i: usize,
    ) {
        if self.names.is_empty() {
            return;
        }
        let sheets = arr(&lib["sheets"]);
        let bound = st(&c["ref"]);
        let default = tile(lib, st(&c["t"]));
        let location = (
            z,
            i,
            if bound.is_empty() {
                st(&default["art"])
            } else {
                bound
            }
            .to_owned(),
        );
        if self.location.as_ref() != Some(&location) {
            self.query.clear();
            self.select(
                self.names
                    .iter()
                    .find(|(id, _)| sheets[*id][0] == location.2)
                    .map(|a| a.0),
            );
            self.location = Some(location);
        }
        ui.separator();
        title(ui, "动画预览");
        let t = ui.input(|i| i.time);
        let (box_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 145.), Sense::hover());
        ui.painter().rect_filled(box_rect, 6., BG);
        if let Some(id) = self.index {
            let a = &sheets[id];
            let name = st(&a[0]);
            let frames = ix(&a[7]).max(1);
            let fps = a[2].as_f64().unwrap_or(24.).max(1.);
            if !self.paused && self.ready {
                self.frame = (self.frame + (t - self.last).clamp(0., 0.2) * fps) % frames as f64
            }
            let scale = ((box_rect.width() - 12.) / ix(&a[5]).max(1) as f32)
                .min(133. / ix(&a[6]).max(1) as f32);
            let dest = Rect::from_center_size(
                box_rect.center(),
                vec2(ix(&a[5]) as f32, ix(&a[6]) as f32) * scale,
            );
            if ui.is_rect_visible(box_rect) {
                art.prioritize(name);
                self.ready = art.show(
                    ui.painter(),
                    &V::Null,
                    name,
                    dest,
                    (self.frame.floor() + 0.01) / fps,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                );
                if !self.ready {
                    ui.painter().text(
                        box_rect.center(),
                        Align2::CENTER_CENTER,
                        if art.failed(name) {
                            if cfg!(target_arch = "wasm32") { "读取失败，等待重试" } else { "图集读取失败" }
                        } else {
                            "加载中…"
                        },
                        FontId::proportional(14.),
                        DIM,
                    );
                }
            }
            ui.add(Label::new(RichText::new(name).color(MINT)).truncate())
                .on_hover_text(st(&a[1]));
            ui.horizontal(|ui| {
                if ui
                    .button(if self.paused { "播放" } else { "暂停" })
                    .clicked()
                {
                    self.paused = !self.paused
                }
                if ui.button("重播").clicked() {
                    self.frame = 0.;
                    self.paused = false;
                }
                let mut frame = self.frame.floor() as usize + 1;
                ui.spacing_mut().slider_width = (ui.available_width() - 84.).clamp(45., 150.);
                if ui
                    .add(Slider::new(&mut frame, 1..=frames).show_value(false))
                    .changed()
                {
                    self.frame = (frame - 1) as f64;
                    self.paused = true
                }
                muted(ui, format!("{frame} / {frames}"));
            });
            ui.horizontal(|ui| {
                let applied = c["ref"] == name;
                if ui
                    .add_enabled(
                        !applied && self.ready,
                        Button::new(if applied {
                            "已应用"
                        } else {
                            "应用到当前格"
                        }),
                    )
                    .clicked()
                {
                    self.apply(c, name)
                }
                muted(ui, format!("{fps:.0} FPS · {:.2} 秒", frames as f64 / fps));
            });
        } else {
            ui.painter().text(
                box_rect.center(),
                Align2::CENTER_CENTER,
                "单击下方图集预览",
                FontId::proportional(14.),
                DIM,
            );
        }
        self.last = t;
        ui.add(
            TextEdit::singleline(&mut self.query)
                .hint_text("搜索本地动画")
                .desired_width(f32::INFINITY),
        );
        let q = self.query.trim().to_lowercase();
        let ids: Vec<_> = self
            .names
            .iter()
            .filter(|(_, k)| k.contains(&q))
            .map(|a| a.0)
            .collect();
        if ids.is_empty() {
            muted(ui, "没有匹配的动画");
            return;
        }
        let mut reveal = false;
        ScrollArea::vertical()
            .id_salt(("sheet-list", q))
            .max_height(245.)
            .show_rows(ui, 29., ids.len(), |ui, range| {
                for n in range {
                    let id = ids[n];
                    let a = &sheets[id];
                    let res = ui
                        .add_sized(
                            [ui.available_width(), 29.],
                            Button::new(format!("{}  ·  {} 帧", st(&a[0]), ix(&a[7])))
                                .selected(self.index == Some(id))
                                .truncate(),
                        )
                        .on_hover_text(format!("{}\n单击预览，双击应用", st(&a[0])));
                    if res.double_clicked() {
                        self.apply(c, st(&a[0]))
                    } else if res.clicked() {
                        self.select(Some(id));
                        reveal = true;
                    }
                }
            });
        if reveal && !ui.clip_rect().contains_rect(box_rect) {
            ui.scroll_to_rect(box_rect, Some(Align::TOP));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_is_separate_from_binding() {
        let lib = json!({"sheets":[["X"],["X"],["Y"]]});
        let mut p = Preview::new(&lib);
        assert_eq!(p.names.len(), 2);
        assert_eq!(p.names[0].0, 0);
        let mut c = json!({"ref":"X","pages17":[{},{"ref":"Z"}],"event16":{}});
        p.select(Some(2));
        assert_eq!(c["ref"], "X");
        p.apply(&mut c, "Y");
        assert_eq!(c["ref"], "Y");
        assert_eq!(c["pages17"][0]["ref"], "Y");
        assert_eq!(c["pages17"][1]["ref"], "Z");
        assert_eq!(c["event16"]["ref"], "Y");
    }
}
