use super::*;
use super::{item_icon as icon, item_icon_name as icon_name, item_indices as indices};

const HOLD: f64 = 0.45;
#[derive(Default)]
pub(super) struct Hud {
    pub open: bool,
    press: Option<(bool, f64)>,
}
impl Hud {
    pub fn busy(&self) -> bool {
        self.open || self.press.is_some()
    }
    fn gesture(&mut self, ui: &Ui, res: &Response, now: f64) -> bool {
        let key=ui.input(|i|i.events.iter().any(|e|matches!(e,Event::Key{key:Key::R,pressed:true,repeat:false,modifiers,..} if modifiers.is_none())));
        let (click, down, released, key_down, key_up, focus) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.key_down(Key::R),
                i.key_released(Key::R),
                i.focused,
            )
        });
        if !focus || self.open || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.press = None;
            return false;
        }
        if self.press.is_none() {
            if click && (res.is_pointer_button_down_on() || res.clicked()) {
                self.press = Some((false, now))
            } else if key && !ui.ctx().wants_keyboard_input() {
                self.press = Some((true, now))
            }
        }
        if let Some((keyboard, start)) = self.press {
            let (held, up) = if keyboard {
                (key_down, key_up)
            } else {
                (down, released)
            };
            if (!keyboard && !res.contains_pointer()) || (!held && !up) {
                self.press = None
            } else if now - start >= HOLD {
                self.press = None;
                self.open = true
            } else if up {
                self.press = None;
                return true;
            }
        }
        false
    }
}
fn inventory(p: &Play) -> impl Iterator<Item = &V> {
    arr(&p.d["mk17"]["db"]).iter().filter(|v| {
        v["currency"] != true
            && matches!(st(&v["kind"]), "item" | "gear")
            && p.get(st(&v["id"])) > 0
    })
}
fn recovery(v: &V) -> bool {
    num(&v["heal"]) > 0 || num(&v["energy"]) > 0
}
fn detail(p: &Play, v: &V) -> String {
    if play::timed(v) {
        return format!("放置 · {} 步 · 十字 {} 格", play::fuse(v), play::radius(v));
    }
    if v["kind"] == "gear" {
        return if p.get(st(&v["id"])) == 2 {
            "已装备 · 点击卸下"
        } else {
            "点击穿戴"
        }
        .into();
    }
    if recovery(v) {
        return [("体力", num(&v["heal"])), ("能量", num(&v["energy"]))]
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| format!("{s} +{n}"))
            .collect::<Vec<_>>()
            .join("   ");
    }
    if arr(layer(&p.d, p.z))
        .iter()
        .any(|c| c["breakable"]["item"] == v["id"])
    {
        "在对应障碍旁使用"
    } else {
        "在对应事件中使用"
    }
    .into()
}
fn activate(p: &mut Play, v: &V, time: f64, lib: &V) {
    if p.prompt.is_some() || p.ended {
        return;
    }
    let id = st(&v["id"]);
    if play::timed(v) || recovery(v) || v["kind"] == "gear" || p.get(id) < 1 {
        p.use_item(v);
        return;
    }
    let w = ix(&p.d["w"]);
    let mut targets = arr(layer(&p.d, p.z)).iter().enumerate().filter(|(i, c)| {
        c["t"] == "wall"
            && c["breakable"]["item"] == id
            && (i % w).abs_diff(p.pos % w) + (i / w).abs_diff(p.pos / w) == 1
    });
    let target = targets.next().map(|(i, _)| i);
    let multiple = targets.next().is_some();
    if multiple {
        p.note = "有多个目标，请点击要操作的障碍".into()
    } else if let Some(i) = target {
        p.step(i, time, lib)
    } else {
        p.note = format!("{} · {}", st(&v["name"]), detail(p, v))
    }
}
fn label(p: &Painter, c: Pos2, s: impl ToString, size: f32, color: Color32) {
    p.text(
        c,
        Align2::CENTER_CENTER,
        s,
        FontId::proportional(size),
        color,
    );
}
fn capsule(p: &Painter, r: Rect, fill: Color32, edge: Color32) {
    p.rect(
        r,
        r.height() / 2.,
        fill,
        Stroke::new(1_f32, edge),
        StrokeKind::Inside,
    );
}
const EDGE: Color32 = Color32::from_rgb(63, 79, 94);
// Keep the numeric readouts aligned even when a theme changes the UI font.
fn digits(p: &Painter, at: Pos2, value: &str, size: f32, width: f32, color: Color32) {
    let face = FontFamily::Name("readout".into());
    let mut font = FontId::new(size, face);
    let g = p.layout_no_wrap(value.to_owned(), font.clone(), color);
    if g.size().x > width {
        font.size *= width / g.size().x;
    }
    p.text(
        at + vec2(0., 1.),
        Align2::CENTER_CENTER,
        value,
        font.clone(),
        Color32::BLACK,
    );
    p.text(at, Align2::CENTER_CENTER, value, font, color);
}
fn bevel(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let radius = r.height().min(r.width()) * 0.5;
    let mut mesh = Mesh::default();
    for j in 0..=24 {
        let t = j as f32 / 24.;
        let x = radius * (1. - (t * 2. - 1.).powi(2)).max(0.).sqrt();
        let y = r.top() + r.height() * t;
        let color = top.lerp_to_gamma(bottom, t);
        mesh.colored_vertex(pos2(r.left() + radius - x, y), color);
        mesh.colored_vertex(pos2(r.right() - radius + x, y), color);
        if j > 0 {
            let k = j * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k, k - 1, k + 1);
        }
    }
    p.add(mesh);
}
fn slant(p: &Painter, r: Rect, skew: f32, fill: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            r.left_top() + vec2(skew, 0.),
            r.right_top(),
            r.right_bottom() - vec2(skew, 0.),
            r.left_bottom(),
        ],
        fill,
        Stroke::NONE,
    ));
}
// Coordinates measured in a 1360 x 76 strip, independent of viewport DPI.
fn attributes(s:&Play)->[(&'static str,&'static str);3] {
    let rows=arr(&s.d["mk17"]["db"]);
    let trio=[("力量","d1"),("敏捷","d2"),("智力","d3")];
    if trio.iter().all(|(name,key)|rows.iter().any(|r|r["id"]==*key && r["name"]==*name)){trio}
    else {[("防御","defense"),("等级","level"),("钥匙","keys")]}
}

fn meter(art: &mut art::Art, ui: &Ui, area: Rect, state: &Play) {
    let w=area.width().min(940.);
    if w<100. {return}
    let h=area.height().min(52.).max(1.);
    let bar=Rect::from_center_size(area.center(),vec2(w,h));
    let p=ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let rgb=Color32::from_rgb;
    let white=rgb(243,246,242);
    let muted=rgb(172,187,190);
    let hp=state.get("hp").max(0);let cap=state.get("max").max(1);
    let ratio=(hp as f32/cap as f32).min(1.);
    let tint=if ratio<=0.25 {rgb(255,97,73)} else {rgb(96,226,177)};
    let small=w<660.;
    let silver=st(&state.d["quest"]["silverKey"]);
    let stats=attributes(state);
    let mut fields=vec![("攻击","attack")];
    if !small {fields.extend(stats);}
    if state.get("points")>0 && w>=820. {fields.push(("可分配","points"));}
    fields.push(("金币","money"));
    if !silver.is_empty() && w>=420. {fields.push(("银币",silver));}
    if state.get("chips")>0 && !small {fields.push(("晶片","chips"));}
    let split=bar.left()+w*if small {0.44}else{0.30};
    let size=(h*0.31).clamp(11.,16.);
    let text=|c:Pos2,s:&str,sz:f32,max:f32,col:Color32| {
        let font=|n| FontId::new(n,FontFamily::Name("dialogue".into()));
        let len=p.layout_no_wrap(s.to_owned(),font(sz),col).size().x.max(1.);
        p.text(c,Align2::CENTER_CENTER,s,font(sz*(max/len).min(1.)),col);
    };
    p.rect(bar,12.,rgb(17,23,27),(1.5,rgb(68,79,83)),StrokeKind::Inside);
    let x=bar.left()+12.;let span=(split-x-12.).max(8.);
    let y=bar.top()+h*0.36;
    text(pos2(x+span*0.12,y),"生命",size*0.89,span*0.24,tint);
    text(pos2(x+span*0.64,y),&format!("{hp} / {cap}"),size,span*0.70,white);
    let rail=Rect::from_min_size(pos2(x,bar.top()+h*0.68),vec2(span,h*0.13));
    p.rect_filled(rail,3.,rgb(52,65,68));
    if hp>0 {p.rect_filled(Rect::from_min_size(rail.min,vec2(span*ratio,rail.height())),3.,tint);}
    let mut detail=format!("生命 {hp}/{cap}");
    for (name,key) in stats {detail.push_str(&format!("  {name} {}",state.get(key)));}
    detail.push_str(&format!("\n可分配点数 {}　能量 {} / {}",state.get("points"),state.get("energy"),state.get("maxEnergy")));
    ui.interact(Rect::from_min_max(bar.min,pos2(split,bar.bottom())),ui.id().with("rpg_hp"),Sense::hover()).on_hover_text(detail);
    let step=(bar.right()-split-4.)/fields.len() as f32;
    for (j,(name,key)) in fields.iter().enumerate(){
        let left=split+j as f32*step;let cx=left+step*0.5;
        p.line_segment([pos2(left,bar.top()+9.),pos2(left,bar.bottom()-9.)],(1.,rgb(52,65,68)));
        let mut n=state.get(key);
        if *name=="银币" {if let Some((z,_,start,gain))=state.silver_burst {
            let dt=ui.input(|i|i.time)-start;
            if z==state.z && (0.0..1.16).contains(&dt){n=n.saturating_sub((gain as f64*(1.-dt/1.16).powi(2)) as i64);}
        }}
        let accent=match *name {"金币"|"可分配"=>rgb(255,206,93),"攻击"=>rgb(255,152,113),_=>muted};
        let coin=matches!(*name,"金币"|"银币") && step>77.;
        let top=bar.top()+h*0.29;
        if coin {sprite(art,&p,if *name=="金币" {"IconFund"} else {"Prophecy_Silver"},pos2(cx-16.,top),16.,Color32::WHITE);}
        text(pos2(cx+if coin {7.}else{0.},top),name,size*0.77,step-6.,accent);
        text(pos2(cx,bar.top()+h*0.685),&n.to_string(),size*1.08,step-7.,white);
        ui.interact(Rect::from_min_size(pos2(left,bar.top()),vec2(step,h)),ui.id().with(("rpg_field",j)),Sense::hover()).on_hover_text(format!("{name} {}",state.get(key)));
    }
}

#[cfg(any())]
fn legacy_meter(art: &mut art::Art, ui: &Ui, area: Rect, state: &Play) {
    let p = ui.painter();
    let width = area.width().min(940.);
    if width < 100. {
        return;
    }
    let sx = width / 1360.;
    let sy = sx.max(0.51);
    let origin = area.center() - vec2(width, 76. * sy) * 0.5;
    let at = |x, y| origin + vec2(x * sx, y * sy);
    let rect = |l, t, r, b| Rect::from_min_max(at(l, t), at(r, b));
    let rgb = Color32::from_rgb;
    let black = rgb(3, 4, 5);
    let tip = |r: Rect, id: &str, text: String| {
        ui.interact(r, ui.id().with(("strip", id)), Sense::hover())
            .on_hover_text(text);
    };
    let outer = rect(0., 0., 1360., 76.);
    capsule(
        p,
        outer.expand(2.).translate(vec2(0., 1.)),
        Color32::BLACK,
        Color32::BLACK,
    );
    bevel(p, outer, rgb(83, 86, 84), rgb(27, 30, 29));
    bevel(p, outer.shrink(2.), rgb(48, 52, 50), rgb(29, 32, 31));
    let slot = rect(12., 12., 481., 64.);
    bevel(p, slot, rgb(9, 12, 12), rgb(37, 40, 38));
    atlas(art, p, STRIP, [2., 443., 531., 132.], slot);
    let energy = state.get("energy");
    let max = state.get("maxEnergy").max(1);
    let fill = energy as f32 / max as f32 * 5.;
    let uv = Rect::from_min_size(pos2(547., 256.) / 1024., vec2(251., 250.) / 1024.);
    if let Some((id, uv)) = art.frame(p, &V::Null, STRIP, 0., uv) {
        for i in 0..5 {
            let c = at(73. + i as f32 * 79., 38.);
            let amount = (fill - i as f32).clamp(0., 1.);
            let r = Rect::from_center_size(
                c,
                Vec2::splat(if i == 0 || amount > 0. {
                    48. * sy
                } else {
                    35. * sy
                }),
            );
            p.image(
                id,
                r,
                uv,
                if i == 0 || amount > 0. {
                    Color32::WHITE
                } else {
                    Color32::from_rgba_unmultiplied(25, 32, 29, 150)
                },
            );
            if amount > 0. {
                let clip = p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_max(
                    pos2(r.left(), r.bottom() - r.height() * amount),
                    r.max,
                )));
                atlas(art, &clip, PACK, [526., 692., 193., 192.], r);
            }
        }
    }
    tip(
        rect(0., 0., 552., 76.),
        "energy",
        format!("能量  {energy} / {max}"),
    );
    // A continuous diagonal spine separates the energy display and three support slots.
    slant(p, rect(441., 0., 919., 76.), 34. * sx, black);
    slant(p, rect(455., 4., 903., 71.), 31. * sx, rgb(60, 64, 62));
    let en = if energy == 0 {
        "00".into()
    } else {
        format!("{energy:02}")
    };
    if energy == 0 {
        for x in [493., 528.] {
            let mut mesh = Mesh::default();
            for i in 0..=36 {
                let angle = i as f32 * std::f32::consts::TAU / 36.;
                let (sin, cos) = angle.sin_cos();
                for (rx, ry) in [(14., 26.), (3., 18.)] {
                    let y = ry * sin;
                    mesh.colored_vertex(at(x + rx * cos - y * 0.43, 38. + y), black);
                }
                if i > 0 {
                    let k = i * 2;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k, k - 1, k + 1);
                }
            }
            p.add(mesh);
        }
    } else {
        digits(p, at(510., 36.), &en, 50. * sy, 77. * sx, rgb(70, 246, 224));
    }
    let hp = state.get("hp");
    let cap = state.get("max").max(1);
    slant(p, rect(550., 23., 900., 74.), 22. * sx, black);
    let life = rect(576., 6., 898., 20.);
    let fraction = (hp as f32 / cap as f32).clamp(0., 1.);
    slant(p, life, 6. * sx, rgb(18, 20, 19));
    if fraction > 0. {
        let clip = p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_size(
            life.min,
            vec2(life.width() * fraction, life.height()),
        )));
        slant(
            &clip,
            life,
            6. * sx,
            if fraction < 0.35 {
                rgb(255, 93, 62)
            } else if hp < cap {
                rgb(74, 176, 156)
            } else {
                rgb(60, 64, 62)
            },
        );
    }
    tip(
        rect(570., 0., 895., 24.),
        "hp",
        format!("体力  {hp} / {cap}"),
    );
    let mut actors = arr(&state.d["quest"]["actors"])
        .iter()
        .filter(|a| state.get(&format!("support:{}", st(&a["id"]))) > 0);
    for j in 0..3 {
        let x = 556. + j as f32 * 108.;
        let r = rect(x, 28., x + 122., 71.);
        slant(p, r, 19. * sx, rgb(34, 37, 36));
        let c = r.center();
        if let Some(key) = state.d["quest"]["partySwitch"].as_str() {
            let away = state.get(key) > 0;
            slant(
                p,
                r.shrink(1.),
                18. * sx,
                if away {
                    rgb(55, 22, 26)
                } else {
                    rgb(29, 62, 67)
                },
            );
            label(
                p,
                c,
                if away {
                    "离队".into()
                } else {
                    format!("代理人 {}", j + 1)
                },
                14. * sy,
                if away { rgb(179, 88, 94) } else { MINT },
            );
        } else if let Some(a) = actors.next() {
            let name = st(&a["name"]);
            label(
                p,
                c,
                name.chars().take(4).collect::<String>(),
                16. * sy,
                MINT,
            );
            tip(r, &format!("support{j}"), format!("已支援 · {name}"));
        } else {
            label(p, c - vec2(0., 5. * sy), "404", 21. * sy, rgb(9, 11, 10));
            label(p, c + vec2(0., 10. * sy), "ERROR", 9. * sy, rgb(10, 12, 11));
            tip(r, &format!("support{j}"), format!("支援位 {} · 空", j + 1));
        }
    }
    for (j, (name, key)) in [("金币", "money"), ("钥匙", "keys"), ("晶片", "chips")]
        .into_iter()
        .enumerate()
    {
        let silver = st(&state.d["quest"]["silverKey"]);
        let (name, key) = if j == 1 && !silver.is_empty() {
            ("银币", silver)
        } else {
            (name, key)
        };
        let x = 917. + j as f32 * 143.;
        let r = rect(x, 19., x + 133., 57.);
        bevel(p, r.expand(1.), black, rgb(66, 70, 67));
        bevel(p, r, rgb(4, 6, 6), rgb(16, 19, 18));
        let c = at(x + 20., 38.);
        let s = 44. * sy;
        match j {
            0 => {
                sprite(art, p, "IconFund", c, s, Color32::WHITE);
            }
            1 if !silver.is_empty() => {
                sprite(art, p, "Prophecy_Silver", c, s * 0.84, Color32::WHITE);
            }
            1 => {
                sprite(
                    art,
                    p,
                    "ChessBoardItemIcon_Key",
                    c,
                    s * 0.94,
                    Color32::WHITE,
                );
            }
            _ => {
                let shape = [
                    (-0.29, -0.33),
                    (-0.06, -0.46),
                    (0.29, -0.38),
                    (0.39, -0.16),
                    (0.29, 0.33),
                    (0.03, 0.46),
                    (-0.33, 0.32),
                    (-0.4, 0.1),
                ]
                .map(|(u, v)| c + vec2(u, v) * s);
                p.add(Shape::convex_polygon(
                    shape.to_vec(),
                    rgb(76, 56, 210),
                    (1.6, black),
                ));
                let top = c + vec2(0.045, -0.17) * s;
                let low = c + vec2(-0.06, 0.36) * s;
                for (points, color) in [
                    (vec![shape[0], shape[1], top], rgb(146, 223, 255)),
                    (vec![shape[1], shape[2], top], rgb(225, 97, 230)),
                    (vec![shape[2], shape[3], top], rgb(144, 72, 248)),
                    (
                        vec![shape[3], shape[4], shape[5], low, top],
                        rgb(54, 34, 180),
                    ),
                    (
                        vec![shape[0], top, low, shape[6], shape[7]],
                        rgb(89, 102, 235),
                    ),
                    (vec![shape[6], low, shape[5]], rgb(158, 120, 255)),
                ] {
                    p.add(Shape::convex_polygon(points, color, Stroke::NONE));
                }
                p.line_segment([top, low], (1., rgb(166, 132, 255)));
            }
        }
        let mut n = state.get(key);
        if j == 1 && !silver.is_empty() {
            if let Some((z,_,start,gain)) = state.silver_burst {
                let elapsed = ui.input(|i| i.time) - start;
                if z == state.z && (0.0..1.16).contains(&elapsed) {
                    n = n.saturating_sub((gain as f64 * (1.-elapsed/1.16).powi(2)) as i64);
                }
            }
        }
        digits(
            p,
            at(x + 82., 38.),
            &n.to_string(),
            24. * sy,
            78. * sx,
            Color32::WHITE,
        );
        tip(r, name, format!("{name} × {n}"));
    }
}

impl Maker {
    pub(super) fn play_view(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        let mut map = area;
        map.min.x += 94.;
        map.max.y -= 76.;
        let overlay = self.solo();
        let field = if overlay { ui.ctx().screen_rect() } else { map };
        let mut child = ui.new_child(UiBuilder::new().max_rect(field));
        child.set_clip_rect(field);
        if overlay { ui.set_clip_rect(field); }
        if self.hud.busy() {
            child.disable()
        }
        self.canvas(&mut child);
        let p = self.run.as_mut().unwrap();
        let time = ui.input(|i| i.time);
        let c = pos2(area.left() + 43., map.bottom() - 76.);
        #[cfg(target_arch = "wasm32")]
        let c = if overlay { pos2(field.left()+94., (field.bottom()-264.).max(field.top()+54.)) } else { c };
        let radius = if overlay { 47. } else { 39. };
        let slot = Rect::from_center_size(c, Vec2::splat(radius*2.));
        let res = ui.interact(slot, ui.id().with("quick"), Sense::click_and_drag());
        let active = !self.tv.active()
            && p.prompt.is_none()
            && !p.ended
            && !self.audio.open
            && !self.avatar_open
            && !self.guide.open;
        if !active {
            self.hud = Default::default()
        }
        let use_now = active && self.hud.gesture(ui, &res, time);

        if p.quick_item.is_empty() {
            let id = inventory(p)
                .find(|v| recovery(v))
                .or_else(|| inventory(p).next())
                .map(|v| st(&v["id"]).to_owned());
            if let Some(id) = id {
                p.quick_item = id;
            }
        }
        let v = arr(&p.d["mk17"]["db"])
            .iter()
            .find(|v| v["id"] == p.quick_item)
            .cloned();
        let paint = ui.painter();
        paint.circle_filled(c, radius, PANEL);
        paint.circle_stroke(
            c,
            radius-2.,
            (
                2.,
                if res.hovered() || self.hud.open {
                    MINT
                } else {
                    EDGE
                },
            ),
        );
        paint.circle_filled(c, 30., BG);
        if let Some((_, start)) = self.hud.press {
            sprite(&mut self.art, paint, "ActivePropsSkillEF03", c, 80., MINT);
            let arc = (0..=48)
                .map(|i| {
                    c + Vec2::angled(
                        std::f32::consts::TAU
                            * (i as f32 / 48. * ((time - start) / HOLD) as f32 - 0.25),
                    ) * 37.
                })
                .collect();
            paint.add(Shape::line(arc, Stroke::new(4_f32, MINT)));
            ui.ctx().request_repaint();
        }
        paint.circle_filled(c - vec2(31., 31.), 11., MINT);
        label(paint, c - vec2(31., 31.), "R", 14., BG);
        if let Some(v) = v {
            let name = st(&v["name"]);
            let n = p.get(st(&v["id"]));
            let gear = v["kind"] == "gear";

            disc(
                &mut self.art,
                paint,
                c,
                70.,
                &v,
                res.hovered() || self.hud.open,
                time,
            );
            let count = if gear && n > 0 {
                if n == 2 { "已装备" } else { "穿戴" }.into()
            } else {
                format!("×{n}")
            };
            let tag = c + vec2(13., 23.);
            capsule(
                paint,
                Rect::from_center_size(tag, vec2(49., 19.)),
                PANEL,
                EDGE,
            );
            label(
                paint,
                tag,
                &count,
                13f32.min(72. / count.len() as f32),
                Color32::WHITE,
            );
            let mut short = name.chars().take(5).collect::<String>();
            if name.chars().count() > 5 {
                short.push('…')
            }
            label(paint, c + vec2(0., 51.), short, 14., Color32::WHITE);
            res.on_hover_text(format!("{name} · {}\n短按使用，长按选择", detail(p, &v)));
            if use_now && n == 0 {
                self.hud.open = true
            } else if use_now {
                activate(p, &v, time, &self.lib)
            }
        } else {
            label(paint, c, "+", 27., DIM);
            label(paint, c + vec2(0., 51.), "空道具槽", 14., DIM);
            if use_now {
                self.hud.open = true
            }
        }
        let total = inventory(p)
            .filter(|v| v["kind"] == "item")
            .fold(0i64, |s, v| s.saturating_add(p.get(st(&v["id"]))));
        label(paint, c + vec2(0., 69.), format!("背包 ×{total}"), 12., DIM);
        meter(
            &mut self.art,
            ui,
            if overlay {
                let wide = field.width() >= 890.;
                let bottom = field.bottom() - if wide { 10. } else if field.width()>540. { 64. } else { 198. };
                let left=if field.width()>540. { 196. } else { 8. };
                let right=field.right()-if wide { 222. } else { 8. };
                Rect::from_min_max(pos2(left, bottom - 48.), pos2(right, bottom))
            } else { Rect::from_min_max(pos2(area.left(), map.bottom() + 10.), area.max) },
            p,
        );
        if self.hud.open {
            let mut choice = None;
            let mut close = false;

            let key = Id::new("quick-picker");
            let offset = vec2(
                area.left() + 4.,
                map.bottom() - ui.ctx().screen_rect().bottom() - 121.,
            );
            let modal = Modal::new(key)
                .area(Modal::default_area(key).anchor(Align2::LEFT_BOTTOM, offset))
                .frame(Frame::NONE)
                .backdrop_color(Color32::from_black_alpha(78))
                .show(ui.ctx(), |ui| {
                    ui.set_width(332.);
                    let (head, resp) = ui.allocate_exact_size(vec2(330., 34.), Sense::click());
                    capsule(ui.painter(), head, Color32::from_rgb(9, 12, 15), EDGE);
                    label(
                        ui.painter(),
                        head.left_center() + vec2(24., 0.),
                        "R",
                        17.,
                        GOLD,
                    );
                    label(
                        ui.painter(),
                        head.left_center() + vec2(84., 0.),
                        "切换道具",
                        16.,
                        Color32::WHITE,
                    );
                    label(
                        ui.painter(),
                        head.right_center() - vec2(53., 0.),
                        "取消   Esc",
                        13.,
                        if resp.hovered() { GOLD } else { DIM },
                    );
                    close = resp.clicked();
                    if inventory(p).next().is_none() {
                        Frame::new()
                            .fill(BG)
                            .inner_margin(14)
                            .corner_radius(16)
                            .show(ui, |ui| {
                                ui.label("背包为空，拾取道具后可在这里切换。");
                            });
                    }
                    ScrollArea::vertical()
                        .max_height((area.height() - 250.).clamp(86., 500.))
                        .show(ui, |ui| {
                            for v in inventory(p) {
                                let id = st(&v["id"]);
                                let (r, res) =
                                    ui.allocate_exact_size(vec2(316., 74.), Sense::click());
                                if res.clicked() {
                                    choice = Some(id.to_owned());
                                }
                                if !ui.is_rect_visible(r) {
                                    continue;
                                }
                                let selected = p.quick_item == id;
                                let hot = res.hovered();
                                let t = ui.ctx().animate_bool_with_time(res.id, hot, 0.12);
                                let r = r.shrink2(vec2(4., 3.)).translate(vec2(6. * t, 0.));
                                let paint = ui.painter();
                                let accent = if selected {
                                    GOLD
                                } else if hot {
                                    MINT
                                } else {
                                    EDGE
                                };
                                capsule(paint, r.expand(2.), Color32::BLACK, accent);
                                capsule(
                                    paint,
                                    r,
                                    if hot {
                                        Color32::from_rgb(29, 53, 54)
                                    } else {
                                        Color32::from_rgb(17, 22, 28)
                                    },
                                    Color32::from_gray(50),
                                );
                                if !hot {
                                    atlas(
                                        &mut self.art,
                                        paint,
                                        STRIP,
                                        [2., 443., 531., 132.],
                                        r.shrink(2.),
                                    );
                                }
                                let a = r.left_center() + vec2(34., 0.);
                                disc(&mut self.art, paint, a, 66., v, selected || hot, time);
                                let x = r.left() + 76.;
                                let y = r.center().y;
                                let clip = paint.with_clip_rect(paint.clip_rect().intersect(
                                    Rect::from_min_max(pos2(x, r.top()), r.max - vec2(69., 0.)),
                                ));
                                clip.text(
                                    pos2(x, y - 12.),
                                    Align2::LEFT_CENTER,
                                    st(&v["name"]),
                                    FontId::proportional(17.),
                                    if selected { GOLD } else { Color32::WHITE },
                                );
                                clip.text(
                                    pos2(x, y + 12.),
                                    Align2::LEFT_CENTER,
                                    detail(p, v),
                                    FontId::proportional(12.),
                                    DIM,
                                );
                                let count = if v["kind"] == "gear" {
                                    "装备".to_string()
                                } else {
                                    format!("×{}", p.get(id))
                                };
                                let tag = r.right_center() - vec2(40., 0.);
                                label(
                                    paint,
                                    tag - vec2(0., 9.),
                                    &count,
                                    16f32.min(88. / count.chars().count() as f32),
                                    Color32::WHITE,
                                );
                                label(
                                    paint,
                                    tag + vec2(0., 11.),
                                    if selected { "当前" } else { "切换" },
                                    12.,
                                    if selected || hot { accent } else { DIM },
                                );
                                res.on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(st(&v["name"]));
                            }
                        });
                });
            if let Some(id) = choice {
                p.quick_item = id;
                close = true
            }
            if close || modal.should_close() {
                self.hud.open = false
            }
        }
    }
}

const PACK: &str = "sactx-1024x1024-DXT5-Hollow_Packer-b04ee380";
const STRIP: &str = "sactx-1024x1024-DXT5-Hollow_Packer-d1f205b5";
pub(super) fn assets() -> impl Iterator<Item = String> {
    indices().map(icon_name).chain(
        [
            PACK,
            STRIP,
            "IconFund",
            "IconEventBangbooAddBG",
            "IconEventBangbooMinusBG",
            "IconEventBattleBG",
            "IconEventCoinBG",
            "IconEventDeviceBG",
            "IconEventExitBG",
            "IconEventGeneralBG",
            "IconEventInfoBG",
            "IconEventOpCardBG",
            "IconEventOpFundBG",
            "IconEventOpHPRecoverBG",
            "IconEventOpSupplyBG",
            "IconEventOpTranquilizerBG",
            "IconEventOpTranquilizerBG02",
            "IconEventResourceBG",
            "IconEventRoleBG",
            "IconEventRoleBG02",
            "HollowEventFrame",
            "HollowEventFrameBg",
            "BloodBg02",
            "BloodBgLine",
            "ChessBoardItemIcon_Key",
            "ActivePropsSkillEF01",
            "ActivePropsSkillEF02",
            "ActivePropsSkillEF03",
        ]
        .map(str::to_string),
    )
}
pub(super) fn sprite(
    art: &mut art::Art,
    p: &Painter,
    key: &str,
    c: Pos2,
    size: f32,
    color: Color32,
) -> bool {
    let size = if key.starts_with("ActivePropsSkill") && !key.contains("EF") {
        vec2(size * 0.67, size)
    } else {
        Vec2::splat(size)
    };
    let crop = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    if let Some((tex, uv)) = art.frame(p, &V::Null, key, 0., crop) {
        p.image(tex, Rect::from_center_size(c, size), uv, color);
        true
    } else {
        false
    }
}
fn atlas(art: &mut art::Art, p: &Painter, key: &str, src: [f32; 4], r: Rect) {
    let [x, y, w, h] = src;
    let uv = Rect::from_min_size(pos2(x / 1024., y / 1024.), vec2(w, h) / 1024.);
    if let Some((tex, uv)) = art.frame(p, &V::Null, key, 0., uv) {
        p.image(tex, r, uv, Color32::WHITE);
    }
}
fn disc(art: &mut art::Art, p: &Painter, c: Pos2, d: f32, v: &V, selected: bool, time: f64) {
    atlas(
        art,
        p,
        PACK,
        [387., 499., 190., 188.],
        Rect::from_center_size(c, Vec2::splat(d)),
    );
    let pulse = (time * 5.).sin() as f32;
    if selected {
        sprite(
            art,
            p,
            "ActivePropsSkillEF02",
            c,
            d * (0.91 + 0.025 * pulse),
            GOLD,
        );
    } else {
        sprite(art, p, "ActivePropsSkillEF01", c, d * 0.9, EDGE);
    }
    if !sprite(art, p, &icon_name(icon(v)), c, d * 0.93, Color32::WHITE) {
        label(p, c, st(&v["name"]).chars().next().unwrap_or('?'), 18., DIM);
    }
}
pub(super) fn icon_editor(ui: &mut Ui, art: &mut art::Art, v: &mut V) {
    let now = ui.input(|i| i.time);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(50.), Sense::hover());
        disc(art, ui.painter(), r.center(), 50., v, false, now);
        ui.label(format!("快捷图标  {:02}", icon(v)));
        if ix(&v["quickIcon"]) != 0 && ui.small_button("自动").clicked() {
            v.as_object_mut().unwrap().remove("quickIcon");
        }
    });
    CollapsingHeader::new("更换图标  ·  44")
        .default_open(launch_args().any(|a| a == "--smoke-icons"))
        .show(ui, |ui| {
            let cols = ((ui.available_width() + 4.) / 52.).floor().max(1.) as usize;
            Grid::new("icons")
                .num_columns(cols)
                .spacing(vec2(4., 4.))
                .show(ui, |ui| {
                    for (i, n) in indices().enumerate() {
                        let (r, res) = ui.allocate_exact_size(Vec2::splat(48.), Sense::click());
                        if ui.is_rect_visible(r) {
                            let selected = icon(v) == n;
                            ui.painter().rect_filled(
                                r,
                                8,
                                if selected {
                                    Color32::from_rgb(96, 72, 34)
                                } else if res.hovered() {
                                    EDGE
                                } else {
                                    BG
                                },
                            );
                            sprite(
                                art,
                                ui.painter(),
                                &icon_name(n),
                                r.center(),
                                53.,
                                Color32::WHITE,
                            );
                            if selected {
                                ui.painter()
                                    .rect_stroke(r, 8, (1., GOLD), StrokeKind::Inside);
                            }
                        }
                        if res.clicked() {
                            v["quickIcon"] = json!(n)
                        }
                        res.on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(icon_name(n));
                        if (i + 1) % cols == 0 {
                            ui.end_row()
                        }
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(local_pack)]
#[test]
    fn gestures() {
        let ctx = Context::default();
        let mut m = Maker::new(&ctx, None).unwrap();
        m.d=scenes::build(&m.lib,&json!({"maps":[{"rows":["#####","S...E","#####"]}],"db":[{"kind":"item","name":"能量饮料","id":"d1","energy":40,"init":5},{"kind":"item","name":"补剂","id":"d2","energy":10,"init":3}]})).unwrap();
        m.play();
        let at = pos2(51., 550.);
        let mouse = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        let key = |pressed| Event::Key {
            key: Key::R,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        let mut frame = |t, events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
                    time: Some(t),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| m.play_view(ui));
                },
            );
            let p = m.run.as_ref().unwrap();
            (p.get("d1"), p.get("energy"), m.hud.open)
        };
        frame(0., vec![Event::PointerMoved(at)]);
        frame(0.1, vec![mouse(true)]);
        assert_eq!(frame(0.2, vec![mouse(false)]), (4, 40, false));
        frame(0.3, vec![key(true)]);
        assert_eq!(frame(0.4, vec![key(false)]), (3, 80, false));
        frame(0.5, vec![mouse(true)]);
        assert_eq!(frame(1., vec![]), (3, 80, true));
        assert_eq!(frame(1.1, vec![mouse(false)]), (3, 80, true));
        frame(
            1.2,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
        );
        assert_eq!(frame(1.3, vec![key(true)]), (3, 80, false));
        assert_eq!(frame(1.8, vec![]), (3, 80, true));
        assert_eq!(frame(1.9, vec![key(false)]), (3, 80, true));
        let second = pos2(100., 466.);
        let click = |pressed| Event::PointerButton {
            pos: second,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        frame(2., vec![Event::PointerMoved(second), click(true)]);
        assert_eq!(frame(2.1, vec![click(false)]), (3, 80, false));
        assert_eq!(m.run.as_ref().unwrap().quick_item, "d2");
        assert_eq!(m.run.as_ref().unwrap().get("d2"), 3);
    }
    #[cfg(local_pack)]
#[test]
    fn items() {
        let l = load_library();
        let mut d = scenes::build(
            &l,
            &serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/quarry.scene.json"))).unwrap(),
        )
        .unwrap();
        let v = json!({"kind":"item","id":"d3","init":2,"name":"饮料","energy":50,"quickIcon":44});
        list(&mut d["mk17"]["db"]).push(v.clone());
        d["quest"]["initial"] = json!({"energy":60,"maxEnergy":80});
        let mut p = Play::new(&d).unwrap();
        p.quick_item = "d3".into();
        assert_eq!(icon(&v), 44);
        p.use_item(&v);
        p.use_item(&v);
        assert_eq!((p.get("energy"), p.get("d3")), (80, 1));
        assert_eq!(Play::restore(&d, &p.snapshot(&d)).unwrap().quick_item, "d3");
        p.rewind().unwrap();
        assert_eq!((p.get("energy"), p.get("d3")), (60, 2));
        activate(&mut p, &d["mk17"]["db"][0], 0., &l);
        assert!(p.prompt.is_some());
        assert_eq!(p.get("d1"), 1);
    }
}
