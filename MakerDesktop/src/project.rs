use super::*;

const FORMAT: &str = "GridMaker.Project";
fn extension(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case(ext))
}
fn destination(mut p: PathBuf, ext: &str) -> PathBuf {
    if !extension(&p, ext) {
        p.as_mut_os_string().push(".");
        p.as_mut_os_string().push(ext);
    }
    p
}
fn write_project(doc: &V, view: &V, p: &Path) -> Result<(), String> {
    if !extension(p, "gridmaker") {
        return Err("工程请保存为 .gridmaker 文件".into());
    }
    validate(doc)?;
    write_json(
        &json!({"format":FORMAT,"version":1,"document":doc,"editor":view}),
        p,
    )
}
pub(crate) fn upgrade_snapshot_source(doc: &V) -> Result<V, String> {
    if doc["title"] != "预言之下 · 正篇" || doc["w"] != 46 {return Err("快照工程不一致".into())}
    read_project(json!({"format":FORMAT,"version":1,"document":doc,"editor":{}})).map(|pair|pair.0)
}
#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn opening_blast() {
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let old=&raw["document"];
    let (d,_)=read_project(raw.clone()).unwrap();let lib=load_library();let mut r=Play::new(&d).unwrap();
    let mut previous=Play::new(old).unwrap();previous.pos=486;layer_mut(&mut previous.d,0)[486]=json!({"t":"floor"});
    let restored=Play::restore(&d,&previous.snapshot(old)).unwrap();
    assert_eq!(restored.pos,440);assert_eq!(layer(&restored.d,0)[440]["t"],"floor");assert_eq!(layer(&restored.d,0)[442]["ref"],"EventIconBrick2");
    let c=layer(&d,0); assert_eq!(c[439]["name"],"补给箱");assert_eq!(c[443]["t"],"coin");
    for i in [485,486,488,489] {assert_eq!(c[i]["t"],"wall");assert!(c[i]["breakable"].is_null());}
    for i in [393,394,438,485,486,536,582,674] {assert_eq!(c[i]["t"],"wall");}
    for i in [585,628,677] {assert_eq!(c[i]["ref"],"EventIcon_Battle_MinorEnemy");}
    assert_eq!(r.pos,343);r.pos=349;r.step(395,0.,&lib);assert_eq!(r.pos,395);r.stats.insert("ch71".into(),1);r.step(441,0.,&lib);assert_eq!(r.pos,441);r.stats.insert("d31".into(),1);
    for i in [440,442] {r.step(i,0.,&lib);assert_eq!(r.pos,441);assert!(r.prompt.is_none());}
    let item=arr(&d["mk17"]["db"]).iter().find(|a|a["id"]=="d31").unwrap();r.use_item(item);
    assert_eq!(r.get("d31"),0);
    for i in [487,533,532] {r.step(i,1.,&lib);assert_eq!(r.pos,i);}
    for i in [440,442] {assert_eq!(layer(&r.d,0)[i]["t"],"floor");}
    for i in [485,486,488,489] {assert_eq!(layer(&r.d,0)[i]["t"],"wall");}
}
#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn loaded_campaign_replay(){
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let (d,_)=read_project(raw).unwrap();
    let (keys,source)=campaign_keys(4176);
    let route=keys.join(",");
    let lib=load_library();
    let mut demo=crate::toolbar::decode_level(&lib,include_str!(concat!(env!("OUT_DIR"), "/prophecy.scene.json"))).unwrap();
    upgrade_campaign(&mut demo);
    assert_eq!(demo["cells"][349]["name"],"预言家");
    let end=Play::replay(&demo,&lib,&route,keys.len()).unwrap();
    assert!(end.ended && end.z==2 && end.note.contains("十四位朋友"),"{}",end.note);
    eprintln!("完整回放 {} 动作：{}",keys.len(),end.note);
    let p=Play::replay(&d,&load_library(),&route,keys.len()).unwrap_or_else(|e|{let n=e.split_whitespace().nth(1).and_then(|v|v.parse::<usize>().ok()).unwrap_or(1);panic!("{} 原步骤 {}",e,source[n-1])});
    assert!(p.ended && p.z==2 && p.get("hp")>0 && p.note.contains("十四位朋友"),"{}",p.note);
}
pub(crate) fn campaign_keys(step:usize)->(Vec<String>,Vec<usize>){
    let mut keys=Vec::new(); let mut source=Vec::new();
    for (i,k) in include_str!(concat!(env!("OUT_DIR"), "/prophecy.route.txt")).trim().split(',').take(step).enumerate(){
        let seq=match i+1 {37=>"DD",45=>"UUR",46=>"RDD",73|205=>"RRRU",75=>"DLLL",179=>"RRRD",195=>"ULLL",221=>"DLLL",802=>"UU",804=>"DD",809=>"UU",835=>"RD",_=>{keys.push(k.to_owned());source.push(i+1);continue}};
        for ch in seq.chars(){keys.push(ch.to_string());source.push(i+1);}
    }
    (keys,source)
}
pub(crate) fn opening_index(i:usize)->usize {
    match i {582=>585,585=>582,674=>677,677=>674,536=>539,539=>536,720=>723,723=>720,
        _ if (5..=8).contains(&(i/46)) && (18..=31).contains(&(i%46))=>i-46,_=>i}
}
fn align_opening(d:&mut V){
    if d["title"]!="预言之下 · 正篇" || d["w"]!=46 || d["level"]!=0 {return}
    let c=&mut d["cells"];
    if c[395]["name"]!="预言家" || c[439]["name"]!="补给箱" || c[582]["name"]!="北侧以骸" || c[674]["name"]!="南侧以骸" || !(18..=31).all(|x|c[184usize+x]["t"]=="blank") {return}
    let a=c.as_array_mut().unwrap();
    for y in 5usize..=8 {for x in 18usize..=31 {let i=y*46+x;a[i-46]=a[i].clone();}}
    for x in 18usize..=31 {a[368+x]=a[438].clone();}
    a[395]=a[487].clone();a[397]=a[443].clone();
    for i in [536,582,674,720] {a.swap(i,opening_index(i));}
    a[674]=a[583].clone();a[720]=a[583].clone();
    a[536]=a[583].clone();
}
fn opening_walls(d:&mut V) {
    if d["title"]!="预言之下 · 正篇" || d["w"]!=46 || d["level"]!=0 {return}
    let c=&mut d["cells"];
    if c[625]["ref"]!="EventIconStory01_VendingMachine" || c[441]["t"]!="gate" || c[485]["name"]!="补给箱" || c[489]["t"]!="coin" || c[443]["t"]!="coin" {return}
    if ![439usize,440,442].iter().all(|&i| c[i]["t"]=="wall" && c[i]["ref"]=="EventIconBrick0_1" && c[i]["breakable"].is_null() && arr(&c[i]["pages17"]).is_empty()) {return}
    if ![486usize,488].iter().all(|&i|c[i]["breakable"]["item"]=="d31" && c[i]["ref"]=="EventIconBrick") {return}
    let cells=c.as_array_mut().unwrap();
    cells.swap(439,485);cells.swap(440,486);cells.swap(442,488);
    cells[489]=cells[488].clone();
    for i in [440,442] {cells[i]["ref"]=json!("EventIconBrick2");}
}
fn read_project(raw: V) -> Result<(V, V), String> {
    if raw["format"] != FORMAT || raw["version"] != 1 || !raw["editor"].is_object() {
        return Err("工程格式或版本不受支持".into());
    }
    validate(&raw["document"])?;
    let mut raw = raw;
    upgrade_campaign(&mut raw["document"]);
    validate(&raw["document"])?;
    Ok((raw["document"].take(), raw["editor"].take()))
}
pub(crate) fn upgrade_campaign(d:&mut V){
    opening_walls(d);
    infer_prophet(d);
    rules_fix::apply(d);
    story_fix::apply(d);
    rescue(d);
    align_opening(d);
}
#[path="story_fix.rs"]
mod story_fix;
#[path="rescue.rs"]
mod rescue_routes;
fn rescue(d:&mut V) {
    if d["title"]!="预言之下 · 正篇" {return}
    let Some(p)=d.pointer_mut("/others/0/702/pages17") else {return};
    if p[17]["name"]!="呼叫救援" || p[21]["text"]!="「选好了吗？」" {return}
    for (j,name) in ["美德阵营","罪恶阵营"].into_iter().enumerate(){
        let Some(a)=p.pointer_mut(&format!("/17/options/{j}")) else {continue};
        if a["label"]==name && a["hint"]=="你有7个朋友 · 这条分支未录制" && a["when"]==json!([{"key":"d12","op":"eq","n":1}]) && a["do"]==json!([]) && a["yes"]==0 && a["no"]==0 && a["branch"]==json!([]) {
            a["when"]=json!([{"key":"friends","op":"ge","n":7}]);
            a["hint"]=json!("至少7位朋友"); a["yes"]=json!(22);
            a["do"]=json!([{"key":"d522","op":"set","n":j+1},{"key":"d521","op":"set","n":22}]);
            a["inferredFrom"]=json!("推断：第18页人数提示、第20页阵营变量及第22页共同问答");
        }
    }
    rescue_routes::apply(d);
}
#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn integrated_routes(){
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let (d,_)=read_project(raw.clone()).unwrap();let mut n=0;
    for path in ["/cells","/others/0","/others/1"] {
        for (i,c) in arr(raw["document"].pointer(path).unwrap()).iter().enumerate(){
            let chest=path=="/cells" && i==485;
            let pages=&d.pointer(path).unwrap()[if chest {439}else if path=="/cells" {opening_index(i)}else{i}]["pages17"];
            if chest {assert_eq!(pages,&c["pages17"]);}
            for (k,p) in arr(&c["pages17"]).iter().enumerate(){
                assert!(!st(&pages[k]["text"]).is_empty());
                for (j,a) in arr(&p["options"]).iter().enumerate(){
                    if !st(&a["hint"]).contains("未录制") && !st(&a["hint"]).contains("录像未选"){continue}
                    let b=&pages[k]["options"][j];assert_ne!(a["when"],b["when"],"{path}:{i}:{k}:{j}");n+=1;
                    if i==702 {assert_eq!(b["when"][0]["n"],7);assert_eq!(b["do"][0]["n"],j+1);assert_eq!(b["yes"],22);}
                }
            }
        }
    }
    assert_eq!(n,49);
    let (again,_)=read_project(json!({"format":FORMAT,"version":1,"document":d,"editor":{}})).unwrap(); assert!(again==d);
}
#[path="rules_fix.rs"]
mod rules_fix;

// AutoEvent102070126: inferred links, original recording IDs unchanged.
fn infer_prophet(doc: &mut V) {
    let index = ix(&doc["w"]) * 8 + 27;
    let Some(p) = doc.get_mut("cells").and_then(|c| c.get_mut(index)).and_then(|c| c.get_mut("pages17")).and_then(V::as_array_mut) else { return };
    if p.len()!=26 || p[5]["ref"]!="EventIcon_RPG_Prophet" || !p.iter().enumerate().all(|(i,v)|ix(&v["id"])==i+1) {return}
    let routes = [(5,1,"你是干什么的？",27),(8,0,"我们要怎么逃出去？",29),(8,2,"你的预言能力是从哪来的",30),(11,1,"谁会消灭最强的以骸？",12)];
    for (id,j,label,_) in routes {
        let a=&p[id-1]["options"][j];
        if a["label"]!=label || a["hint"]!="录像未选，回应待核对" || ix(&a["yes"])!=id || a["when"]!=json!([{"key":"d12","op":"eq","n":1}]) {return}
    }
    for (id,j,_,target) in routes {
        let a=&mut p[id-1]["options"][j];
        a["when"]=json!([]); a["hint"]=json!(""); a["yes"]=json!(target);
        a["inferredFrom"]=json!("AutoEvent102070126");
    }
    for (key,text,next) in [
        (23,"「我就是那名『预言家』，是的，我猜你也是听网络上的传言来这里找我的。」",28),
        (24,"但我只能预言空洞内的东西，让你失望了。",8),
        (19,"「根据预言，你就是拯救我们的英雄！」\n「预言说救世主有很多化身，其中一个化身就是系着『01』围巾的邦布…」",9),
        (41,"「可能是被以太…空洞侵蚀…成为某种异化后被规训和凝视的例外状态或先验的想象集合呃…或者是妈妈生下来就这样呃呃呃呃。」",31),
        (42,"「那不重要，重要的是按照预言，你会消灭最强大的以骸，并带领我们逃离这里。」",10)] {
        let mut page=p[5].clone(); page.as_object_mut().unwrap().remove("sourceTime");
        page["id"]=json!(p.len()+1); page["text"]=json!(text); page["options"][0]["yes"]=json!(next);
        page["inferredFrom"]=json!(format!("AutoEvent102070126_{key}")); p.push(page);
    }
}

#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn prophet_routes() {
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let (mut d,_)=read_project(raw).unwrap(); validate(&d).unwrap(); infer_prophet(&mut d);
    let p=&d["cells"][7*ix(&d["w"])+27]["pages17"]; assert_eq!(arr(p).len(),31);
    for (id,j,path) in [(5,1,&[27,28,8][..]),(8,0,&[29,9,10,11][..]),(8,2,&[30,31,10,11][..]),(11,1,&[12,13,14,15][..])] {
        let mut a=&p[id-1usize]["options"][j as usize];
        for &n in path { assert_eq!(ix(&a["yes"]),n); assert_eq!(a["when"],json!([])); a=&p[n-1]["options"][0]; }
    }
}
fn export(lib: &V, doc: &V, p: &Path) -> Result<usize, String> {
    if !extension(p, "json") {
        return Err("只能导出为 JSON 关卡".into());
    }
    validate(doc)?;
    let warnings = scenes::check(lib, doc)?;
    save_file(doc, p)?;
    Ok(warnings.len())
}
impl Maker {
    pub(super) fn view_state(&self) -> V {
        json!({"map":self.z,"cell":self.sel,"tab":self.tab,"page":self.page,"zoom":self.zoom,"pan":[self.canvas_state.pan.x,self.canvas_state.pan.y],
 "brush":self.paint,"background":self.bg,"span":self.span,"target":self.target,"pair":self.pair,"portal":self.portal,"fall":self.fall,
 "lighting":self.tv.light,"tileSearch":self.query,"backgroundSearch":self.filter})
    }
    fn restore_view(&mut self, v: &V) {
        self.z = ix(&v["map"]).min(maps(&self.d) - 1);
        self.sel = ix(&v["cell"]).min(ix(&self.d["w"]) * ix(&self.d["h"]) - 1);
        self.tab = ix(&v["tab"]).min(4);
        self.page = ix(&v["page"]).min(
            arr(&layer(&self.d, self.z)[self.sel]["pages17"])
                .len()
                .saturating_sub(1),
        );
        self.canvas_state.pan = vec2(
            v["pan"][0].as_f64().unwrap_or(0.) as f32,
            v["pan"][1].as_f64().unwrap_or(0.) as f32,
        );
        self.zoom = v["zoom"].as_f64().unwrap_or(1.).clamp(0.45, 2.5) as f32;
        self.target = ix(&v["target"]).min(maps(&self.d) - 1);
        self.bg = st(&v["background"]).into();
        self.paint = st(&v["brush"]).into();
        self.span = v["span"] == true;
        self.pair = v["pair"] != false;
        self.portal = v["portal"] == true;
        self.fall = v["fall"] == true;
        self.tv.light = v["lighting"] != false;
        self.query = st(&v["tileSearch"]).into();
        self.filter = st(&v["backgroundSearch"]).into();
    }
    pub(super) fn open_project(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_directory(
                self.file
                    .as_deref()
                    .and_then(Path::parent)
                    .unwrap_or(&self.root),
            )
            .add_filter("GridMaker 工程", &["gridmaker"])
            .pick_file()
        {
            if self.confirm() {
                self.open(p)
            }
        }
    }
    pub(super) fn open(&mut self, p: PathBuf) {
        let data = match fs::read_to_string(&p) {
            Ok(s) => s,
            Err(e) => {
                self.note = e.to_string();
                return;
            }
        };
        if extension(&p, "gridmaker") {
            match serde_json::from_str(data.trim_start_matches('\u{feff}'))
                .map_err(|e| e.to_string())
                .and_then(read_project)
            {
                Ok((doc, view)) => {
                    self.replace(doc, Some(p));
                    self.restore_view(&view);
                }
                Err(e) => self.note = format!("打开工程失败 · {e}"),
            }
        } else {
            match toolbar::decode_level(&self.lib, &data) {
                Ok(d) => {
                    self.replace(d, None);
                    self.note = "关卡已导入，保存工程时将创建独立文件".into()
                }
                Err(e) => self.note = e,
            }
        }
    }
    fn choose_destination(&self, project: bool) -> Option<PathBuf> {
        let (ext, label) = if project {
            ("gridmaker", "GridMaker 工程")
        } else {
            ("json", "关卡 JSON")
        };
        let stem = self
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(|v| v.to_str())
            .unwrap_or(if project { "新工程" } else { "关卡" });
        let path = rfd::FileDialog::new()
            .set_directory(
                self.file
                    .as_deref()
                    .and_then(Path::parent)
                    .unwrap_or(&self.root),
            )
            .add_filter(label, &[ext])
            .set_file_name(format!("{stem}.{ext}"))
            .save_file()?;
        let dest = destination(path.clone(), ext);
        if path != dest
            && dest.exists()
            && rfd::MessageDialog::new()
                .set_title("覆盖文件？")
                .set_description(dest.display().to_string())
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                != rfd::MessageDialogResult::Yes
        {
            return None;
        }
        Some(dest)
    }
    pub(super) fn save(&mut self, other: bool) {
        let path =
            if other { None } else { self.file.clone() }.or_else(|| self.choose_destination(true));
        if let Some(p) = path {
            match write_project(&self.d, &self.view_state(), &p) {
                Ok(()) => {
                    #[cfg(target_arch="wasm32")]
                    if other || self.file.is_none() {
                        self.note = "已请求下载副本，未写入在线工程".into();
                        return;
                    }
                    self.note = format!("工程已保存 · {}", p.display());
                    self.file = Some(p);
                    self.saved = self.d.clone()
                }
                Err(e) => self.note = format!("保存失败 · {e}"),
            }
        }
    }
    pub(super) fn export_level(&mut self) {
        if let Some(p) = self.choose_destination(false) {
            self.note = match export(&self.lib, &self.d, &p) {
                Ok(n) => format!(
                    "已导出关卡 · {} · {n} 条提示 · 工程保存状态不变",
                    p.display()
                ),
                Err(e) => format!("导出失败 · {e}。可先保存工程草稿"),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_and_export_are_independent() {
        let lib = load_library();
        let mut d = lib["maps"][0].clone();
        d["extra"] = json!({"custom":17});
        let view = json!({"map":1,"cell":7,"zoom":1.7});
        let dir = std::env::temp_dir().join(format!("gm-project-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.gridmaker");
        let level = dir.join("demo.json");
        write_project(&d, &view, &file).unwrap();
        let original = fs::read(&file).unwrap();
        assert_eq!(
            read_project(serde_json::from_slice(&original).unwrap()).unwrap(),
            (d.clone(), view.clone())
        );
        d["title"] = json!("Edited");
        export(&lib, &d, &level).unwrap();
        assert_eq!(load_file(&level).unwrap(), d);
        assert!(export(&lib, &d, &file).is_err());
        assert!(write_project(&d, &view, &level).is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
        for c in list(layer_mut(&mut d, 0)) {
            if c["t"] == "start" {
                c["t"] = json!("floor")
            }
        }
        write_project(&d, &view, &file).unwrap();
        assert!(export(&lib, &d, &level).is_err());
        assert!(read_project(json!({"format":FORMAT,"version":2})).is_err());
        fs::remove_file(file).unwrap();
        fs::remove_file(level).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

#[test]
#[ignore]
fn debug_door_step_805(){
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.21e.gridmaker")).unwrap()).unwrap();
    let (d,_)=read_project(raw).unwrap();
    let (keys,source)=campaign_keys(4176);
    let lib=load_library();
    let route=keys.join(",");
    match Play::replay(&d,&lib,&route,keys.len()){
        Ok(p)=>eprintln!("OK {}",p.note),
        Err(e)=>{
            let n=e.split_whitespace().nth(1).and_then(|v|v.parse::<usize>().ok()).unwrap_or(1);
            eprintln!("ERR {} at key#{} srcStep {} key={:?}",e,n,source.get(n.saturating_sub(1)).copied().unwrap_or(0),keys.get(n.saturating_sub(1)));
            let prefix=keys[..n.saturating_sub(1)].join(",");
            let p=Play::replay(&d,&lib,&prefix,n.saturating_sub(1)).unwrap();
            let w=ix(&d["w"]) as isize;
            let pos=p.pos as isize;
            eprintln!("pos z={} ({},{}) steps={} note={:?}",p.z,pos%(w)+1,pos/w+1,p.get("steps"),p.note);
            for j in [pos-w,pos+w,pos-1,pos+1]{
                if j>=0 && (j as usize)<arr(layer(&d,p.z)).len(){
                    let c=&layer(&d,p.z)[j as usize];
                    eprintln!("  nb ({},{}) t={} name={} gateNeed={}", j%w+1, j/w+1, c["t"], c["name"], c["gateNeed"]);
                }
            }
        }
    }
}

#[test]
#[ignore]
fn debug_gate_interaction(){
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.21e.gridmaker")).unwrap()).unwrap();
    let (d,_)=read_project(raw).unwrap();
    let lib=load_library();
    let w=ix(&d["w"]);
    let idx=|x:usize,y:usize|(y-1)*w+x-1;
    let mut p=Play::new(&d).unwrap();
    // 直接把玩家放到力量门左侧草地
    p.pos=idx(37,11);
    p.stats.insert("d1".into(),30);
    // 撞门
    p.step(idx(38,11),0.0,&lib);
    eprintln!("after bump prompt={:?}",p.prompt.as_ref().map(|v|v["text"].clone()));
    eprintln!("options={:?}",p.prompt.as_ref().map(|v|arr(&v["options"]).iter().map(|o|(st(&o["label"]),st(&o["type"]))).collect::<Vec<_>>()));
    // 选“继续” (index0)
    let o=p.prompt.clone().unwrap()["options"][0].clone();
    p.choose(&o,0.0);
    eprintln!("after continue prompt={:?}",p.prompt.as_ref().map(|v|v["text"].clone()));
    eprintln!("options={:?}",p.prompt.as_ref().map(|v|arr(&v["options"]).iter().map(|o|(st(&o["label"]),st(&o["type"]))).collect::<Vec<_>>()));
    // 选“开锁”
    if let Some(pr)=p.prompt.clone(){
        for (i,o) in arr(&pr["options"]).iter().enumerate(){
            eprintln!("opt {i} {} enabled={}",st(&o["label"]),p.enabled(o));
        }
        let opt=arr(&pr["options"]).iter().find(|o|st(&o["label"])=="开锁").cloned();
        if let Some(o)=opt{p.choose(&o,0.0);}
    }
    eprintln!("d106={} prompt={:?}",p.get("d106"),p.prompt.as_ref().map(|v|v["text"].clone()));
    // 再撞一次门，应该能过去
    let before=p.pos;
    p.step(idx(38,11),1.0,&lib);
    eprintln!("moved? before={} after={} note={}",before,p.pos,p.note);
}
