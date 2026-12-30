use super::*;

#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn instant_loot() {
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let (d,_)=read_project(raw).unwrap();
    let mut count=0;
    for (z,i,key) in [(0usize,915usize,"d37"),(0,1448,"d562"),(1,527,"d269")] {
        let pages=&layer(&d,z)[i]["pages17"];
        for p in arr(pages) {
            let a=&p["options"][0];
            if a["inferredFrom"]!="同章偷窃概率推断" {continue}
            count+=1;
            for success in [false,true] {
                let mut r=Play::new(&d).unwrap();r.z=z;r.pos=i;r.prompt=Some(p.clone());r.stats.insert(key.into(),0);
                r.seed=(0u64..1000).find(|s|((s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)>>32)%100<15)==success).unwrap();
                assert!(r.enabled(a));r.choose(a,1.);
                assert_eq!(r.get(key),success as i64,"{i} {key}");
                assert_eq!(r.enabled(a),!success);
                if success && i==915 {
                    let saved=r.snapshot(&d);
                    let reload=Play::restore(&d,&saved).unwrap();
                    assert_eq!(reload.get(key),1);assert!(!reload.enabled(a));
                }
            }
        }
    }
    assert_eq!(count,5);
}

#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn legacy_snapshot() {
    let raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let old=&raw["document"];let (d,_)=read_project(raw.clone()).unwrap();
    let mut r=Play::new(old).unwrap();r.stats.insert("money".into(),123);
    r.pos=395;r.prompt=Some(old["cells"][395]["pages17"][4].clone());
    let mut saved=r.snapshot(old);
    let loaded=Play::restore(&d,&saved).unwrap();
    assert_eq!(loaded.get("money"),123);assert_eq!(loaded.pos,349);
    assert!(loaded.d["quest"]["endings"]==d["quest"]["endings"]);
    assert_eq!(loaded.prompt.unwrap()["options"][1]["yes"],27);
    assert_eq!(loaded.d["cells"][349]["pages17"][4]["options"][1]["yes"],27);
    saved["project"]["title"]=json!("other");assert!(Play::restore(&d,&saved).is_err());
}

// Only exact, empty recording stubs. Never replace edited gates, actions or jumps.
pub(super) fn apply(doc:&mut V) {
    if doc["title"]!="预言之下 · 正篇" || doc["w"]!=46 {return}
    let mut pipe=false;
    let free=arr(&doc["mk17"]["db"]).iter().all(|v|v["id"]!="d562");
    for (map,index,ids,atk,hp) in [
        (0,376,&[1,4][..],400,11000),(0,542,&[2,6],100,100),
        (0,632,&[4,7,9,11],8,0),(0,912,&[3,7],3,10),(0,915,&[3],1,1),
        (0,1171,&[3,10],30,200),(0,1240,&[3,9],300,100),
        (0,1448,&[3,10,11],10,300),(1,527,&[1],400,11000),
        (1,889,&[1],500,2000),(1,891,&[1],140,187)] {
        let cells=if map==0 {doc.get_mut("cells")} else {doc.pointer_mut("/others/0")};
        let Some(pages)=cells.and_then(|c|c.get_mut(index as usize)).and_then(|c|c.get_mut("pages17")).and_then(V::as_array_mut) else {continue};
        if !pages.iter().enumerate().all(|(i,p)|p["id"]==i+1){continue}
        for &id in ids {
            let Some(page)=pages.get(id-1) else {continue};
            let text=page["text"].as_str().unwrap_or_default();
            if index!=632 && !(text.contains(&format!("生命：{hp}")) && (text.contains(&format!("攻击：{atk}")) || text.contains(&format!("攻击力：{atk}")))) {continue}
            let Some(opts)=page["options"].as_array() else {continue};
            for j in 0..opts.len() {
                let a=&pages[id-1]["options"][j];
                if a["hint"]!="录像未选，回应待核对" || a["when"]!=json!([{"key":"d12","op":"eq","n":1}]) || a["yes"]!=0 || a["no"]!=0 || a["branch"]!=json!([]) || a["do"]!=json!([]) || a["result"]!="" || !a["enemy"].is_null() || !a["chancePercent"].is_null(){continue}
                let mut o=a.clone();
                o["when"]=json!([]); o["hint"]=json!("");
                o["inferredFrom"]=json!(format!("推断：地图{map}格{index}页{id}面板"));
                match a["label"].as_str().unwrap_or_default() {
                    "战斗" if index==542 || index==1448 => {
                        let (src,target)=if index==542 {(8,16)} else {(11,12)};
                        if pages.len()<target || !pages[src-1]["options"].as_array().is_some_and(|v|v.iter().any(|b|b["label"]=="战斗" && b["yes"]==target && b["when"]==json!([]) && b["do"]==json!([]))) {continue}
                        o["yes"]=json!(target);o["inferredFrom"]=json!(format!("推断：同格第{src}页战斗"));
                    },
                    "战斗" if hp>0 => {
                        o["enemy"]=json!({"attack":atk,"hp":hp});
                        o["result"]=json!("战斗已结束。");
                    },
                    "逃跑（成功率：80%）" if index==632 && id!=4 => {
                        o["chancePercent"]=json!(80);o["no"]=json!(id);
                    },
                    "偷窃" => {
                        let (key,body)=match index {
                            527=>(105,"「被侵蚀的人类」\n持有：真正的「圣剑」"),
                            915=>(117,"「布里丹」\n持有：好鞋"),
                            1448=>(115,"「逢怒」\n持有：「弯了的铁管」"),_=>continue};
                        let src=format!("AutoEvent102070{key}_16");
                        let next=pages.len()+1;
                        o["yes"]=json!(next);o["inferredFrom"]=json!(src);
                        let item=match index {915=>"d37",527=>"d269",_ if free=>{pipe=true;"d562"},_=>continue};
                        // Borrow the recorded 15% theft roll. Grant only on the success page.
                        pages.push(json!({"id":next,"name":"偷窃","trigger":"jump","when":[],"text":body,"inferredFrom":src,"footer":"偷窃是违法的！空洞不是法外之地","options":[{"label":"偷窃","when":[{"key":item,"op":"eq","n":0}],"do":[],"branch":[],"chancePercent":15,"otherwise":"偷窃失败","inferredFrom":"同章偷窃概率推断","yes":next+1,"no":id},{"label":"返回","when":[],"do":[],"branch":[],"yes":id,"no":0}]}));
                        pages.push(json!({"id":next+1,"name":"偷窃","trigger":"jump","when":[],"text":"偷窃成功！","inferredFrom":src,"options":[{"label":"继续","when":[],"branch":[],"do":[],"yes":id,"no":0}]}));
                    },
                    "帮助「愤怒」，与「有恒」开战" if index==632 && id==4 => {
                        let next=pages.len()+1;
                        o["yes"]=json!(next);o["inferredFrom"]=json!("AutoEvent102070161_22");
                        // Mirrored encounter, not a recorded stat line. Never run 有恒's friendship rewards.
                        for (key,body) in [(22,"「你选错了，这超出了我的容忍范围」"),(23,"「诸位，我的忍耐耗尽了」"),(24,"「有恒」离开了，也许再也见不到她了。"),(25,"「哈哈哈哈打得好！就该这么教训那个装模作样的家伙！」"),(26,"「这次算我欠你的，下次你有需求，记得叫我！哈哈！」")] {
                            let n=pages.len()+1;
                            let mut action=json!({"label":"继续","when":[],"branch":[],"do":[],"yes":if key==26 {0}else{n+1},"no":0});
                            if key==22 {action["label"]=json!("战斗");action["enemy"]=json!({"attack":8,"hp":32});action["inferredFrom"]=json!("推断：同场愤怒攻击8，生命按四次攻击估算");}
                            pages.push(json!({"id":n,"name":if key<=24 {"有恒"} else {"愤怒"},"trigger":"jump","when":[],"text":body,"inferredFrom":format!("AutoEvent102070161_{key}"),"options":[action]}));
                        }
                    },_=>continue
                }
                pages[id-1]["options"][j]=o;
            }
        }
    }
    if pipe { if let Some(db)=doc["mk17"]["db"].as_array_mut(){db.push(json!({"id":"d562","init":0,"name":"弯了的铁管","kind":"item","ref":"","inferredFrom":"AutoEvent102070115_16"}));} }
    // Grass action exits: preserve the d147 gate, timestamp and end action. No invented dialogue.
    for (i,id,time) in [(1495,14,2358),(1496,3,2368)] {
        if let Some(p)=doc.pointer_mut(&format!("/cells/{i}/pages17/{}",id-1)) {
            if p["id"]==id && p["sourceTime"]==time && p["name"]=="草地" && p["text"]=="" && p["trigger"]=="action" && p["when"]==json!([{"key":"d147","op":"lt","n":20}]) && p["options"][0]["yes"]==0 {
                p["text"]=p["name"].clone();p["inferredFrom"]=json!("推断：空正文沿用本页地形名");
            }
        }
    }
}

#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn story_routes() {
    let mut raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let d=&mut raw["document"];let old=d.clone();apply(d);
    let mut counts=[0;4];
    for path in ["/cells","/others/0"] {
        for (i,c) in old.pointer(path).unwrap().as_array().unwrap().iter().enumerate(){
            let pages=&d.pointer(path).unwrap()[i]["pages17"];
            for (k,p) in c["pages17"].as_array().into_iter().flatten().enumerate(){
                assert_eq!(p["when"],pages[k]["when"]);
                for (j,a) in p["options"].as_array().unwrap().iter().enumerate(){
                    let b=&pages[k]["options"][j];if a==b{continue}
                    assert_eq!(a["hint"],"录像未选，回应待核对");assert_eq!(b["when"],json!([]));assert!(b["inferredFrom"].is_string());
                    let n=b["yes"].as_u64().unwrap() as usize;
                    if n!=0 {assert_eq!(pages[n-1]["id"],n)}
                    counts[match b["label"].as_str().unwrap(){"战斗"=>{assert!(n!=0 || b["enemy"]["hp"].as_u64().unwrap()>0);0},"偷窃"=>{assert_eq!(pages[n-1]["options"][1]["yes"],k+1);1},"逃跑（成功率：80%）"=>{assert_eq!(b["chancePercent"],80);assert_eq!(b["no"],k+1);2},"帮助「愤怒」，与「有恒」开战"=>3,_=>panic!()}]+=1;
                }
            }
        }
    }
    assert_eq!(counts,[13,5,3,1]);
    for (i,k) in [(1495,13),(1496,2)]{assert_eq!(d["cells"][i]["pages17"][k]["text"],"草地");}
    let once=d.clone();apply(d);assert!(once==*d);
}
