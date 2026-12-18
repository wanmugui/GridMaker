use super::*;
use base64::Engine;
pub fn key(d: &V) -> &str {
    d["player"]["ref"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or("EventStatePlayerOn")
}
pub fn crop(d: &V, t: f64) -> Rect {
    let a = &d["player"];
    let (x, y) = if key(d).starts_with("img") {
        (ix(&a["cols"]).clamp(1, 64), ix(&a["rows"]).clamp(1, 64))
    } else {
        (1, 1)
    };
    let n = ix(&a["frames"]).clamp(1, x * y);
    let i = (t * ix(&a["fps"]).clamp(1, 60) as f64) as usize % n;
    let size = vec2(1. / x as f32, 1. / y as f32);
    Rect::from_min_size(pos2((i % x) as f32 * size.x, (i / x) as f32 * size.y), size)
}
pub fn import(d: &mut V, data: &[u8], name: &str) -> Result<(), String> {
    let k = embed(d, data, name)?;
    select(d, &k);
    Ok(())
}
pub fn embed(d: &mut V, data: &[u8], name: &str) -> Result<String, String> {
    let fmt = image::guess_format(data).map_err(|_| "图片格式无法识别")?;
    let image = image::load_from_memory_with_format(data, fmt).map_err(|_| "无法解码图片")?;
    let mut buf = std::io::Cursor::new(Vec::new());
    let scaled = if image.width().max(image.height()) > 2048 {
        image.resize(2048, 2048, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    scaled
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|_| "无法保存图片")?;
    let uri = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    );
    let i = if let Some(i) = arr(&d["images"]).iter().position(|a| a == &uri) {
        i
    } else {
        let i = arr(&d["images"]).len().max(arr(&d["imageRefs"]).len());
        list(&mut d["images"]).resize(i, V::Null);
        list(&mut d["images"]).push(json!(uri));
        list(&mut d["imageRefs"]).resize(i, V::Null);
        list(&mut d["imageRefs"]).push(json!(name));
        i
    };
    Ok(format!("img{i}"))
}
fn select(d: &mut V, k: &str) {
    let name = d["player"]["name"].as_str().unwrap_or("玩家").to_owned();
    d["player"] = json!({"ref":k,"name":name,"cols":1,"rows":1,"frames":1,"fps":12});
}
impl Maker {
    pub fn avatar_panel(&mut self, ctx: &Context) {
        if !self.avatar_open {
            return;
        }
        let mut close = false;
        let m = Modal::new(Id::new("avatar")).show(ctx, |ui| {
            ui.set_width(540.);
            ui.horizontal(|ui| {
                title(ui, "主角形象");
                muted(ui, "全工程生效 · 跨地图保留");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "完成", true) {
                        close = true
                    }
                });
            });
            ui.separator();
            let k = key(&self.d).to_owned();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(155., 137.), Sense::hover());
                let t = ui.input(|i| i.time);
                let frame = self
                    .art
                    .frame(ui.painter(), &self.d, &k, t, crop(&self.d, t));
                self.tv.draw(ui.painter(), r, frame, 0., Vec2::ZERO, 0.);
                ui.vertical(|ui| {
                    ui.colored_label(MINT, &k);
                    let mut name = self.d["player"]["name"]
                        .as_str()
                        .unwrap_or("玩家")
                        .to_owned();
                    ui.horizontal(|ui| {
                        ui.label("显示名称");
                        if ui.text_edit_singleline(&mut name).changed() {
                            self.d["player"]["name"] = json!(name)
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("导入自定义图片").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("形象", &["png", "jpg", "jpeg", "webp"])
                                .pick_file()
                            {
                                self.avatar_msg =
                                    match fs::read(&p).map_err(|e| e.to_string()).and_then(|data| {
                                        import(
                                            &mut self.d,
                                            &data,
                                            &p.file_name().unwrap().to_string_lossy(),
                                        )
                                    }) {
                                        Ok(()) => "已嵌入工程，记得保存".into(),
                                        Err(e) => e,
                                    };
                            }
                        }
                        if ui.button("恢复默认").clicked() {
                            select(&mut self.d, "EventStatePlayerOn");
                            self.avatar_msg.clear()
                        }
                    });
                    muted(ui, "PNG、JPG、WebP · 静态图或等距序列图");
                    if !self.avatar_msg.is_empty() {
                        ui.colored_label(GOLD, &self.avatar_msg);
                    }
                });
            });
            if k.starts_with("img") && k == key(&self.d) {
                ui.horizontal_wrapped(|ui| {
                    let p = &mut self.d["player"];
                    for (label, f) in [
                        ("列", "cols"),
                        ("行", "rows"),
                        ("帧数", "frames"),
                        ("帧率", "fps"),
                    ] {
                        let max = match f {
                            "fps" => 60,
                            "frames" => ix(&p["cols"]).clamp(1, 64) * ix(&p["rows"]).clamp(1, 64),
                            _ => 64,
                        };
                        let mut v = ix(&p[f]).clamp(1, max);
                        ui.label(label);
                        if ui.add(DragValue::new(&mut v).range(1..=max)).changed()
                            || ix(&p[f]) > max
                        {
                            p[f] = json!(v)
                        }
                    }
                });
                muted(ui, "从左到右逐行播放。单图保持 1 列、1 行、1 帧。");
            }
            ui.separator();
            ui.horizontal(|ui| {
                for (i, n) in ["角色", "全部图集", "工程图片"].iter().enumerate() {
                    ui.selectable_value(&mut self.avatar_tab, i, *n);
                }
                ui.add(TextEdit::singleline(&mut self.avatar_q).hint_text("筛选名称"));
            });
            let q = self.avatar_q.trim().to_lowercase();
            let mut rows = vec![];
            if self.avatar_tab == 2 {
                for (i, v) in arr(&self.d["images"]).iter().enumerate() {
                    let name = st(&self.d["imageRefs"][i]);
                    if v.is_string() && name.to_lowercase().contains(&q) {
                        rows.push((format!("img{i}"), name.to_string()))
                    }
                }
            } else {
                let mut used = std::collections::HashSet::new();
                for a in arr(&self.lib["sheets"]) {
                    let id = st(&a[0]);
                    let path = st(&a[1]);
                    if self.avatar_tab == 0
                        && !(path.contains("/HollowActor/")
                            || path.contains("/Avatar/")
                            || id.starts_with("EventStatePlayerOn")
                            || id.contains("NPC_"))
                    {
                        continue;
                    }
                    if !id.to_lowercase().contains(&q) || !used.insert(id) {
                        continue;
                    }
                    rows.push((id.to_owned(), format!("{}    ·    {} 帧", id, ix(&a[7]))))
                }
                rows.sort_by_key(|(id, _)| !id.to_lowercase().contains("idle"));
            }
            if rows.is_empty() {
                muted(ui, "暂无匹配图片。可直接导入自定义形象。")
            }
            ScrollArea::vertical()
                .id_salt(("avatar-items", self.avatar_tab, &q))
                .max_height((ctx.screen_rect().height() - 370.).clamp(110., 320.))
                .show_rows(ui, 26., rows.len(), |ui, range| {
                    for j in range {
                        let (id, label) = &rows[j];
                        if ui.selectable_label(id == &k, label).clicked() && id != &k {
                            select(&mut self.d, id);
                            self.avatar_msg.clear()
                        }
                    }
                });
        });
        if close || m.should_close() {
            self.avatar_open = false
        }
    }
}
