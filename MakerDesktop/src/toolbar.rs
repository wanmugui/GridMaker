use super::*;

enum Level {
    Builtin(usize),
    Signal,
    DropDemo,
    Quarry,
    Prophecy,
    Checkpoint(usize),
    Local(PathBuf),
    Browse,
}

fn action(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let response = ui.add_enabled(
        enabled,
        Button::new(label).frame(false).min_size(vec2(0., 30.)),
    );
    response.on_hover_text(shortcut).clicked()
}
#[cfg(test)]
pub(super) const JOURNEY_STOPS: [(usize, &str); 10] = [
    (31, "02 · 售货机"),
    (36, "02 · 首次战斗"),
    (77, "03 · 阵营抉择"),
    (101, "04–06 · 草地与休息区"),
    (158, "07–10 · 圣剑与迷途者"),
    (214, "11–14 · 交涉与强化"),
    (261, "15–18 · 机关与地下通道"),
    (321, "19–23 · 地下人造人"),
    (364, "24–27 · 预言尽头"),
    (387, "终战 · 预言家"),
];
impl Maker {
    pub(super) fn journey_start(&mut self, step: usize) -> Result<(), String> {
        let mut d = decode_level(&self.lib, include_str!(concat!(env!("OUT_DIR"), "/prophecy.scene.json")))?;
        crate::project::upgrade_campaign(&mut d);
        let (keys,_) = crate::project::campaign_keys(step);
        let p = Play::replay(&d, &self.lib, &keys.join(","), keys.len())?;
        self.replace(d, None);
        self.z = p.z;
        self.sel = p.pos;
        self.audio.stop();
        self.tv.reset();
        self.tv.clear_heights();
        self.hud = Default::default();
        self.run = Some(p);
        self.note = "示范路线已载入，F5 返回编辑".into();
        Ok(())
    }
    pub fn toolbar(&mut self, ui: &mut Ui) {
        // 独立游戏模式：只给重新开始和冷光开关，不显示编辑器按钮。
        if self.game {
            ui.horizontal(|ui| {
                if ui.button("重新开始 F5").clicked() {
                    self.play()
                }
                ui.checkbox(&mut self.tv.light, "冷光质感");
                if let Some(r) = &self.run {
                    if r.ended {
                        ui.colored_label(GOLD, format!("{} · {}　F5 重新开始", r.ending, r.note));
                    }
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if ui.available_width() < 1200. {
                6.
            } else {
                12.
            };
            ui.spacing_mut().button_padding = vec2(8., 5.);
            ui.label(RichText::new("GridMaker").strong().size(18.).color(MINT));
            ui.separator();
            if self.run.is_none() {
                if action(ui, "新建工程", "Ctrl+N", true) {
                    self.size = Some((9, 5, true))
                }
                if action(ui, "打开工程", "Ctrl+O", true) {
                    self.open_project()
                }
                if action(ui, "打开关卡", "导入关卡或示例 · Ctrl+Shift+O", true) {
                    self.level_picker = true
                }
                if action(ui, "保存工程", "Ctrl+S", true) {
                    self.save(false)
                }
                if action(ui, "另存为", "Ctrl+Shift+S", true) {
                    self.save(true)
                }
                if action(ui, "导出关卡", "Ctrl+E · 输出 JSON，不保存工程", true) {
                    self.export_level()
                }
                #[cfg(not(target_arch = "wasm32"))]
                if action(ui, "打包游戏", "调本地 pack.py 打成独立可玩 ZIP", true) {
                    self.note =
                        standalone::pack(&self.d).unwrap_or_else(|e| format!("打包失败：{e}"));
                }
                ui.separator();
                if action(ui, "撤销", "Ctrl+Z", !self.undo.is_empty()) {
                    self.history(false)
                }
                if action(ui, "重做", "Ctrl+Y", !self.redo.is_empty()) {
                    self.history(true)
                }
                ui.separator();
                ui.scope(|ui| {
                    ui.visuals_mut().button_frame = false;
                    ui.menu_button("项目设置 ▼", |ui| {
                        ui.set_min_width(154.);
                        if ui.button("主角形象…").clicked() {
                            self.avatar_open = true;
                            self.avatar_msg.clear();
                            ui.close_menu()
                        }
                        if ui.button("声音设置…").clicked() {
                            self.audio.begin(&self.d);
                            ui.close_menu()
                        }
                    });
                });
                if action(ui, "事件手册", "查看格子、事件和动画", true) {
                    self.guide.open = true
                }
                #[cfg(target_arch="wasm32")]
                if action(ui,"打包游戏","下载当前关卡，交给本地打包器生成离线游戏",true){
                    self.note=match crate::browser::write_json(&self.d,std::path::Path::new("打包关卡.json")){
                        Ok(())=>"已导出，请将打包关卡.json 交给本地 pack.py".into(),Err(e)=>e,
                    };
                }
                if action(ui, "检查关卡", "检查地图、连接和事件配置", true) {
                    self.note = match scenes::check(&self.lib, &self.d) {
                        Ok(w) if w.is_empty() => "关卡检查通过".into(),
                        Ok(w) => format!("{} 条提示 · {}", w.len(), w[0]),
                        Err(e) => e,
                    }
                }
            } else {
                if action(ui, "重新试玩", "从出发点重新开始", true) {
                    self.run = None;
                    self.play()
                }
                ui.checkbox(&mut self.tv.light, "冷光质感");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if btn(
                    ui,
                    if self.run.is_none() {
                        "▶  试玩  F5"
                    } else {
                        "返回编辑  F5"
                    },
                    true,
                ) {
                    self.play()
                }
                if self.d != self.saved {
                    ui.colored_label(GOLD, "未保存");
                }
                let label = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or(st(&self.d["title"]));
                ui.add(Label::new(label).truncate()).on_hover_text(
                    self.file
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "尚未保存为工程".into()),
                );
            });
        });
    }

    pub fn open_level_dialog(&mut self, ctx: &Context) {
        let mut choice = None;
        let mut cancel = false;
        let modal = Modal::new(Id::new("level-picker")).show(ctx, |ui| {
            ui.set_width(580.);
            ui.horizontal(|ui| {
                ui.heading("打开关卡");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "浏览本地文件…", true) {
                        choice = Some(Level::Browse)
                    }
                });
            });
            let search = ui.add(
                TextEdit::singleline(&mut self.level_query)
                    .desired_width(f32::INFINITY)
                    .hint_text("搜索关卡名称或玩法"),
            );
            if self.focus_search {
                search.request_focus();
                self.focus_search = false
            }
            let query = self.level_query.trim().to_lowercase();
            let mut levels = Vec::new();
            if cfg!(local_pack) {
                levels.push((
                    "预言之下",
                    "预言之下 · 正篇",
                    "开场至道别 · 录像 02:01:10",
                    Level::Prophecy,
                ));
                for (step, title) in [
                    (6, "00:14　Fairy 介入"),
                    (10, "00:19　初次询问"),
                    (25, "00:55　分配点数"),
                    (31, "01:17　七种罪恶与美德"),
                    (41, "01:37　自动售货机"),
                    (47, "01:54　以骸偷袭"),
                    (50, "02:00　再次接敌"),
                    (63, "02:24　战后成长"),
                    (73, "02:51　北侧以骸"),
                    (86, "03:12　愤怒与有恒"),
                    (87, "03:17　向愤怒宣战"),
                    (97, "03:33　练习后空翻"),
                    (99, "03:40　有恒"),
                    (116, "04:00　嫉妒"),
                    (142, "04:35　导师课程"),
                    (148, "04:50　东侧以骸"),
                    (158, "05:06　看电影"),
                    (179, "05:30　南侧以骸"),
                    (189, "05:43　殴打石头"),
                    (198, "06:00　砸开售货机"),
                    (205, "06:13　再战北侧以骸"),
                    (218, "06:40　物资箱"),
                    (240, "06:55　东侧物资箱"),
                    (248, "07:11　旅店"),
                    (254, "07:27　布里丹"),
                    (260, "07:43　向布里丹宣战"),
                    (266, "07:55　尝试逃跑"),
                    (284, "08:21　喝水"),
                    (311, "08:49　再访嫉妒"),
                    (323, "09:05　北部以骸"),
                    (365, "09:40　精英以骸"),
                    (370, "09:56　下行以骸"),
                    (398, "10:39　恕道的炸弹"),
                    (407, "10:51　传说装备提示"),
                    (434, "11:20　阵心北卫"),
                    (453, "11:43　取剑"),
                    (462, "12:02　西卫"),
                    (476, "12:31　南卫"),
                    (521, "13:22　再次询价"),
                    (541, "13:37　东卫"),
                    (557, "14:06　付费通路"),
                    (597, "14:51　伏尔甘的清单"),
                    (604, "15:07　第二台售货机"),
                    (632, "15:44　哼哼"),
                    (639, "16:05　乐施"),
                    (644, "16:21　游荡以骸"),
                    (662, "16:55　预言留言"),
                    (672, "17:11　西区旅店"),
                    (676, "17:19　再遇愤怒"),
                    (689, "17:47　传送门守卫"),
                    (723, "18:25　传送门另一端"),
                    (748, "18:49　纯洁"),
                    (758, "19:15　返回旅店"),
                    (765, "19:44　追加课程"),
                    (769, "19:59　邦布插件赠礼"),
                    (802, "20:37　放置交叉爆破"),
                    (805, "20:42　引爆前一步"),
                    (831, "20:53　补给箱"),
                    (858, "22:09　再次学习"),
                    (910, "22:48　回访铁匠"),
                    (924, "23:11　东南爆破"),
                    (932, "23:22　小圆盾"),
                    (973, "24:14　回访小狗"),
                    (991, "25:04　西南物资箱"),
                    (1044, "26:36　精英连击"),
                    (1060, "27:11　闪避反击"),
                    (1117, "28:30　成长与大餐"),
                    (1169, "29:41　发现贪婪"),
                    (1176, "29:57　偷窃"),
                    (1185, "30:20　成为朋友"),
                    (1199, "30:48　忍耐的炸弹"),
                    (1212, "31:02　砸开售货机"),
                    (1247, "31:38　回访纯洁"),
                    (1266, "32:04　597 齿轮硬币"),
                    (1277, "34:01　导师第二次赠礼"),
                    (1296, "34:23　力量试炼"),
                    (1312, "34:49　精英以骸"),
                    (1328, "35:24　超级以骸"),
                    (1359, "36:16　南部精英"),
                    (1424, "38:06　再战愤怒"),
                    (1437, "38:36　成长与交友"),
                    (1448, "39:05　西区精英"),
                    (1476, "39:47　猛兽大门"),
                    (1488, "40:25　开锁取钱"),
                    (1524, "40:46　忍耐讲价"),
                    (1536, "41:04　最后报价"),
                    (1571, "41:35　再访嫉妒"),
                    (1592, "42:57　学习智力"),
                    (1633, "43:26　乐施"),
                    (1641, "43:49　行动率成长"),
                    (1692, "45:00　炸开西区"),
                    (1710, "45:27　进阶导师"),
                    (1738, "46:24　克己的委托"),
                    (1742, "46:30　防爆盾"),
                    (1788, "47:25　游荡以骸"),
                    (1900, "50:24　暴击前"),
                    (1966, "52:09　纯洁的请求"),
                    (1977, "52:34　超级以骸"),
                    (1995, "53:00　第三次赠礼"),
                    (2017, "53:43　再战嫉妒"),
                    (2042, "54:42　圣剑"),
                    (2075, "55:11　炸开宝库"),
                    (2122, "56:40　清理进度"),
                    (2126, "56:55　超级以骸"),
                    (2137, "57:24　进阶训练"),
                    (2168, "58:19　再次遭遇"),
                    (2203, "59:56　交付委托"),
                    (2207, "01:00:00　战术拳套"),
                    (2231, "01:00:15　哼哼"),
                    (2269, "01:01:17　伏尔甘"),
                    (2278, "01:01:34　圣盾"),
                    (2320, "01:02:08　北区"),
                    (2357, "01:03:18　进阶导师"),
                    (2395, "01:04:13　热望"),
                    (2422, "01:05:00　炸弹机"),
                    (2471, "01:05:46　极强以骸"),
                    (2489, "01:06:16　试举圣甲"),
                    (2507, "01:07:00　随机强化"),
                    (2531, "01:07:44　敏捷不足"),
                    (2557, "01:08:15　攻击强化"),
                    (2572, "01:08:44　狂妄"),
                    (2617, "01:10:40　铁剑"),
                    (2630, "01:11:04　热望之战"),
                    (2668, "01:11:45　撤回挑战"),
                    (2688, "01:12:20　再生以骸"),
                    (2698, "01:12:38　极强以骸"),
                    (2716, "01:13:30　旅店休息"),
                    (2723, "01:13:47　利爪以骸"),
                    (2733, "01:14:00　谦逊"),
                    (2740, "01:14:15　圣甲"),
                    (2789, "01:15:38　监狱大门"),
                    (2822, "01:17:54　父亲的挂饰"),
                    (2833, "01:18:19　被侵蚀的人类"),
                    (2843, "01:18:45　真正的圣剑"),
                    (2871, "01:19:18　第十五次拔剑"),
                    (2890, "01:19:48　挑战狂妄"),
                    (2906, "01:20:46　暗面"),
                    (2940, "01:22:04　旅店救援"),
                    (3067, "01:26:34　暗面探索"),
                    (3174, "01:29:22　暗面连战"),
                    (3266, "01:32:04　导师"),
                    (3292, "01:33:06　审判官"),
                    (3304, "01:33:59　新来的"),
                    (3315, "01:36:12　重访导师"),
                    (3397, "01:38:33　冥想后"),
                    (3415, "01:39:00　力量 84"),
                    (3458, "01:40:40　闪避反击"),
                    (3479, "01:41:25　再访新来的"),
                    (3487, "01:41:37　石头"),
                    (3581, "01:43:51　敏捷 80"),
                    (3600, "01:44:16　基础导师"),
                    (3741, "01:47:36　暗面北区"),
                    (3897, "01:51:15　最后一课前"),
                    (3949, "01:53:02　审判官赠石"),
                    (3956, "01:53:15　被侵蚀的人类"),
                    (3972, "01:53:51　呼叫阵营"),
                    (3980, "01:54:07　最初的英雄"),
                    (3985, "01:54:39　再战英雄"),
                    (4018, "01:55:45　预言家"),
                    (4028, "01:56:05　倒下"),
                    (4037, "01:56:22　有恒与愤怒"),
                    (4058, "01:57:06　最后一课"),
                    (4084, "01:58:06　交剑"),
                    (4092, "01:58:35　致命一击"),
                    (4101, "01:59:03　道别广场"),
                    (4105, "01:59:09　忍耐"),
                    (4166, "02:01:10　录像结束 · 可前往右上出口"),
                ] {
                    levels.push((
                        "预言之下",
                        title,
                        "从录像对应事件开始试玩",
                        Level::Checkpoint(step),
                    ));
                }
            }
            for item in arr(&self.atlas_levels) {
                let file = st(&item["file"]);
                if file.ends_with(".scene.json") && !file.contains(['/', char::from(92), ':']) {
                    let path = self.root.join("事件参考/棋盘实战").join(file);
                    if path.is_file() {
                        levels.push((
                            "棋盘实战",
                            st(&item["title"]),
                            st(&item["objective"]),
                            Level::Local(path),
                        ))
                    }
                }
            }
            if cfg!(local_pack) {
                for (filename, name, desc) in [
                    ("信号接力.grid.json", "信号接力", "多地图、角色关系与结局"),
                    (
                        "事件巡检.scene.json",
                        "预言之下 · 事件巡检",
                        "69 组事件的测试布局",
                    ),
                ] {
                    let path = self.root.join("Audit/预言之下-验收").join(filename);
                    if path.is_file() {
                        levels.push(("任务测试", name, desc, Level::Local(path)))
                    }
                }
            }
            if cfg!(local_pack) {
                levels.push((
                    "基础关卡",
                    "采石场的密道",
                    "消耗爆破包破墙，使用矿镐挖出金币",
                    Level::Quarry,
                ));
                levels.push((
                    "基础关卡",
                    "断桥下的检修层",
                    "墙体与单向坠落 · 向右走到下层出口",
                    Level::DropDemo,
                ));
            }
            levels.push(("基础关卡", "山口的信号", "领航员与双结局", Level::Signal));
            for (i, map) in arr(&self.lib["maps"]).iter().enumerate() {
                if i != 1 {
                    levels.push(("基础关卡", st(&map["title"]), "", Level::Builtin(i)))
                }
            }
            ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() * 0.58).min(495.))
                .id_salt(&query)
                .show(ui, |ui| {
                    let mut section = "";
                    for (group, name, desc, id) in levels {
                        if !format!("{group} {name} {desc}")
                            .to_lowercase()
                            .contains(&query)
                        {
                            continue;
                        }
                        if group != section {
                            section = group;
                            ui.add_space(5.);
                            ui.colored_label(MINT, group);
                        }
                        let size = vec2(
                            ui.available_width(),
                            if desc.is_empty() { 34. } else { 53. },
                        );
                        let (rect, res) = ui.allocate_exact_size(size, Sense::click());
                        ui.painter().rect_filled(
                            rect,
                            5.,
                            if res.hovered() {
                                Color32::from_rgb(46, 68, 80)
                            } else {
                                BG
                            },
                        );
                        let left = rect.left_top() + vec2(12., 8.);
                        ui.painter().text(
                            left,
                            Align2::LEFT_TOP,
                            name,
                            FontId::proportional(15.),
                            Color32::WHITE,
                        );
                        if !desc.is_empty() {
                            ui.painter().text(
                                left + vec2(0., 21.),
                                Align2::LEFT_TOP,
                                desc,
                                FontId::proportional(12.),
                                DIM,
                            );
                        }
                        if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            choice = Some(id)
                        }
                    }
                    if section.is_empty() {
                        ui.label("没有匹配的关卡。可清空搜索或浏览本地文件。");
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                muted(ui, "内置关卡以副本打开，保存时可选择文件位置。");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    cancel = ui.button("取消").clicked()
                });
            });
        });
        if cancel || modal.should_close() {
            self.level_picker = false
        }
        if let Some(level) = choice {
            if !self.confirm() {
                return;
            }
            match level {
                Level::Browse => {
                    let Some(path) = rfd::FileDialog::new()
                        .set_directory(&self.root)
                        .add_filter("关卡文件", &["json"])
                        .pick_file()
                    else {
                        return;
                    };
                    self.open(path)
                }
                Level::Local(path) => {
                    match fs::read_to_string(path)
                        .map_err(|e| e.to_string())
                        .and_then(|data| decode_level(&self.lib, &data))
                    {
                        Ok(d) => self.replace(d, None),
                        Err(e) => self.note = e,
                    }
                }
                Level::Builtin(i) => self.replace(self.lib["maps"][i].clone(), None),
                Level::Checkpoint(step) => {
                    if let Err(e) = self.journey_start(step) {
                        self.note = e
                    }
                }
                Level::Prophecy => {
                    match decode_level(&self.lib, include_str!(concat!(env!("OUT_DIR"), "/prophecy.scene.json"))) {
                        Ok(mut d) => {crate::project::upgrade_campaign(&mut d); self.replace(d, None)},
                        Err(e) => self.note = e,
                    }
                }
                Level::Quarry => {
                    match decode_level(&self.lib, include_str!(concat!(env!("OUT_DIR"), "/quarry.scene.json"))) {
                        Ok(d) => {
                            self.replace(d, None);
                            self.sel = 9;
                        }
                        Err(e) => self.note = e,
                    }
                }
                Level::DropDemo => {
                    match decode_level(&self.lib, include_str!(concat!(env!("OUT_DIR"), "/fall.scene.json"))) {
                        Ok(d) => self.replace(d, None),
                        Err(e) => self.note = e,
                    }
                }
                Level::Signal => match decode_level(&self.lib, include_str!("../example.json")) {
                    Ok(d) => self.replace(d, None),
                    Err(e) => self.note = e,
                },
            }
            self.level_picker = false;
        }
        if !self.level_picker {
            self.level_query.clear();
            self.focus_search = true
        }
    }
}
pub(super) fn decode_level(lib: &V, data: &str) -> Result<V, String> {
    let doc: V =
        serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    if doc["maps"].is_array() {
        scenes::build(lib, &doc)
    } else {
        validate(&doc)?;
        Ok(doc)
    }
}
