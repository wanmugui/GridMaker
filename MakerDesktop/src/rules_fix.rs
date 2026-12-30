use super::*;

// Only the untouched recording stub is eligible; keep editor changes on reload.
fn stub(a: &V) -> bool {
    a["hint"] == "录像未选，回应待核对" && a["yes"] == 0 && a["no"] == 0
        && a["do"] == json!([]) && a["branch"] == json!([]) && a["result"] == ""
        && a["when"] == json!([{"key":"d12","op":"eq","n":1}])
}

pub(super) fn apply(doc: &mut V) {
    if doc["w"] != 46 || doc["title"] != "预言之下 · 正篇" { return; }
    let Some(cells) = doc["cells"].as_array_mut() else { return };
    for i in [410usize,582,632,674,779,871,915,963,1008,1009,1310,1324,1402,1492,1596] {
        let Some(pages) = cells.get_mut(i).and_then(|c|c.get_mut("pages17")).and_then(V::as_array_mut) else { continue };
        let len = pages.len();
        for p in pages {
            let id = p["id"].as_u64().unwrap_or_default();
            let growth = p["name"] == "成长";
            let battle = p["name"] == "战斗";
            let Some(opts) = p.get_mut("options").and_then(V::as_array_mut) else { continue };
            let mut local = false;
            for a in opts.iter_mut().filter(|a|stub(a)) {
                if growth {
                    // Skip only the recorded exercise effect pages; retain friendship and quest continuations.
                    let (key,n,target) = match (i,id) {
                        (410,7)=>("d39",13,0), (582,10)=>("d29",13,0), (632,15)=>("d19",12,17),
                        (674,11)=>("d28",13,0), (779,11)=>("d26",12,0), (915,15)=>("d34",8,17),
                        (1008,9)=>("d42",13,0), (1324,7)=>("d46",13,0), (1492,5)=>("d71",12,0),
                        _=>continue,
                    };
                    if target > len { continue; }
                    let Some((name,hint)) = a["label"].as_str().and_then(|s|s.strip_suffix('）')).and_then(|s|s.split_once('（')) else { continue };
                    let (str_delta,agi,int,dodge,risk,hp) = match (name,hint) {
                        ("练习：翻越障碍","+1 力量，+1 敏捷，50%：-10 生命")=>(1,1,0,0,50,10),
                        ("练习：翻越障碍","+1 力量，+1 敏捷，50%：-2 生命")=>(1,1,0,0,50,2),
                        ("练习：翻越障碍","+1 力量，+1 敏捷，50%：-8 生命")=>(1,1,0,0,50,8),
                        ("练习：睡觉","+2 智力，25%：-5 生命")=>(0,0,2,0,25,5),
                        ("扭魔术","+3 力量")=>(3,0,0,0,0,0),
                        ("练习：后空翻","+1% 闪避率")=>(0,0,0,1,0,0),
                        ("练习：俯卧撑","-1 力量，+1 敏捷，+1 智力")=>(-1,1,1,0,0,0),
                        ("练习：跳绳","+1 敏捷")=>(0,1,0,0,0,0),
                        ("扭魔术"|"练习：砸核桃","-2 敏捷，+3 力量")=>(3,-2,0,0,0,0),
                        _=>continue,
                    };
                    let mut effects = vec![];
                    // Same integer rounding and cap as the agility change on cell 871, page 10.
                    if agi != 0 {
                        effects.extend([
                            json!({"key":"d7","op":"sub","source":"d2","divisor":2,"n":0}),
                            json!({"key":"d10","op":"sub","source":"d2","divisor":5,"n":0}),
                            json!({"key":"d2","op":"add","n":agi}),
                            json!({"key":"d7","op":"add","source":"d2","divisor":2,"n":0,"ceiling":60,"ceilingBonusKey":"d529"}),
                            json!({"key":"d10","op":"add","source":"d2","divisor":5,"n":0})]);
                    }
                    for (k,v) in [("d1",str_delta),("attack",str_delta),("d6",str_delta),("d3",int),("d9",int),("d8",4*int)] {
                        if v != 0 { effects.push(json!({"key":k,"op":"add","n":v})); }
                    }
                    if dodge > 0 { effects.push(json!({"key":"d7","op":"add","n":1,"ceiling":60,"ceilingBonusKey":"d529"})); }
                    effects.push(json!({"key":key,"op":"set","n":n}));
                    let (name,hint) = (json!(name),json!(hint));
                    a["label"]=name; a["hint"]=hint;
                    a["when"]=if agi < 0 {json!([{"key":"d2","op":"ge","n":2}])} else if str_delta < 0 {json!([{"key":"d1","op":"ge","n":1}])} else { json!([]) };
                    a["do"]=V::Array(effects); a["yes"]=json!(target);
                    if risk > 0 { a["riskPercent"]=json!(risk); a["riskHp"]=json!(hp); }
                    a["inferredFrom"]=json!("推断：选项数值与同类成长结算 871/10、779/12、674/13");
                } else if battle {
                    // First encounter stats differ from the post-escape fights (d17 initially 26).
                    let (atk,hp,target,changes) = match (i,id,a["label"].as_str().unwrap_or_default()) {
                        (582,1,"攻击")=>(6,26,7,json!([{"key":"d17","op":"set","n":0},{"key":"d29","op":"set","n":7}])),
                        (871,14,"攻击（造成17伤害）")=>(21,92,4,json!([{"key":"d40","op":"set","n":1},{"key":"d109","op":"set","n":0},{"key":"d110","op":"set","n":7}])),
                        (1596,1|3|4,"攻击（造成29伤害）")=>(33,279,12,json!([{"key":"d66","op":"set","n":4},{"key":"d169","op":"set","n":0}])),
                        (963|1009|1310|1402,1,"攻击")=>{
                            let (atk,hp)=match i {963=>(65,253),1402=>(61,294),_=>(57,301)};
                            local=true;
                            (atk,hp,0,json!([{"key":"self","op":"set","n":1},{"key":"d164","op":"add","n":1}]))
                        },
                        _=>continue,
                    };
                    if target > len { continue; }
                    a["label"]=json!("攻击"); a["type"]=json!("战斗"); a["hint"]=json!("造成{attack}伤害");
                    a["enemy"]=json!({"id":format!("prophet-{i}"),"hp":hp,"attack":atk,"rounds":true});
                    a["when"]=json!([]); a["do"]=changes; a["yes"]=json!(target);
                    a["inferredFrom"]=json!("推断：接敌页数值、初始生命与同格战胜路线");
                }
            }
            if local {
                if let Some(when)=p["when"].as_array_mut() { when.push(json!({"key":"self","op":"eq","n":0})); }
            }
        }
    }
    for (i,hp,stage,win) in [(582usize,"d17","d29",7usize),(871,"d109","d110",4)] {
        let Some(pages)=cells.get_mut(i).and_then(|c|c.get_mut("pages17")).and_then(V::as_array_mut) else {continue};
        if pages.len()!=13+(i==871) as usize || pages[win-1]["when"]!=json!([{"key":stage,"op":"eq","n":7}]) {continue;}
        let turns:&[(usize,usize,usize,usize)]=if i==582 {&[(2,2,2,3),(4,4,4,5),(6,7,4,5)]} else {&[(1,1,1,2),(3,7,3,15)]};
        // Migrate only intact recorded attack sequences, never a partial loop.
        if !turns.iter().all(|&(id,old,_,_)| {
            let p=&pages[id-1]; let o=&p["options"][0];
            p["id"]==id && p["name"]=="战斗" && o["label"]=="攻击" && o["type"]=="战斗"
                && o["yes"]==id+1 && o["no"]==0 && o["branch"]==json!([]) && o["otherwise"]==""
                && o["do"]==json!([{"key":hp,"op":"sub","source":"attack","n":0},{"key":stage,"op":"set","n":old}])
        }) {continue;}
        for &(id,_,counter,target) in turns {
            let o=&mut pages[id-1]["options"][0];
            o["do"][0]["floor"]=json!(0);
            // Clamp positive remaining HP to one, then map 0/1 to victory/counter.
            o["do"][1]=json!({"key":stage,"op":"set","source":hp,"n":0,"ceiling":1});
            o["do"].as_array_mut().unwrap().push(json!({"key":stage,"op":"set","source":stage,"factor":counter as i64-7,"n":7}));
            o["branch"]=json!([{"key":hp,"op":"eq","n":0}]);
            o["otherwise"]=o["result"].clone(); o["yes"]=json!(win); o["no"]=json!(target);
            o["inferredFrom"]=json!("逃跑后按剩余生命判胜，未击败时继续反击");
        }
        if i==871 {
            pages.push(json!({"id":15,"name":"战斗","trigger":"touch","when":[{"key":"d110","op":"eq","n":3}],
                "text":"精英以骸反击！受到24伤害。","inferredFrom":"推断：第3页敌人攻击24，保留第2页首次闪避",
                "options":[{"label":"继续","when":[],"branch":[],"yes":3,"no":0,"do":[{"key":"hp","op":"sub","n":24},{"key":"d110","op":"set","n":2}]}]}));
        }
    }
}

#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn recorded_rules() {
    let mut raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
    let d=&mut raw["document"];
    let before=d.clone(); apply(d);
    let mut counts=[0;3];
    for (i,c) in d["cells"].as_array().unwrap().iter().enumerate() {
        for (j,p) in c["pages17"].as_array().into_iter().flatten().enumerate() {
            for (k,a) in p["options"].as_array().into_iter().flatten().enumerate() {
                let old=&before["cells"][i]["pages17"][j]["options"][k];
                if a==old { continue; }
                if (i==582 && [1,3,5].contains(&j) || i==871 && [0,2].contains(&j)) && k==0 {
                    assert_eq!(a["do"][0]["floor"],0); continue;
                }
                if (i,j,k)==(871,14,0) {assert_eq!(a["yes"],3);continue;}
                assert!(stub(old) && a["inferredFrom"].is_string() && !stub(a));
                assert!(!a["do"].as_array().unwrap().is_empty());
                if p["name"]=="成长" { counts[0]+=1; if a["riskHp"].is_number(){counts[2]+=1;} }
                else { assert_eq!(a["enemy"]["rounds"],true); counts[1]+=1; }
            }
        }
    }
    assert_eq!(counts,[12,9,4]);
    assert_eq!(d["cells"][632]["pages17"][14]["options"][1]["yes"],17);
    assert_eq!(d["cells"][582]["pages17"][0]["options"][0]["enemy"]["hp"],26);
    let once=d.clone(); apply(d); assert!(*d==once);
}

#[cfg(all(test,not(target_arch="wasm32")))]
mod combat {
    use super::*;
    fn start(i:usize, attack:i64, hp:i64)->crate::Play {
        let mut raw:V=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
        apply(&mut raw["document"]);
        let mut r=crate::Play::new(&raw["document"]).unwrap();
        r.pos=i;
        for (k,v) in [("attack",attack),("hp",hp),("max",500),("defense",0)] {r.stats.insert(k.into(),v);}
        r.interact(true);
        r
    }
    fn pick(r:&mut crate::Play,i:usize){
        let o=r.prompt.as_ref().unwrap()["options"][i].clone();
        assert!(o.is_object() && r.enabled(&o),"{o}");
        r.choose(&o,1.0);
    }
    #[cfg(local_pack)]
#[test]
    fn death_and_growth(){
        let mut r=start(582,10,1);
        pick(&mut r,0);
        assert!(r.ended && r.get("hp")==0 && r.get("d29")==0);
        let mut r=start(582,26,100);
        pick(&mut r,0);
        assert_eq!((r.get("d29"),r.get("hp")),(7,100));
        for _ in 0..3 {pick(&mut r,0);}
        let strength=r.get("d1");
        pick(&mut r,1);
        assert_eq!((r.get("d1"),r.get("attack"),r.get("d29")),(strength+3,29,13));
        r.interact(true);
        assert_eq!(r.prompt.unwrap()["id"],13);
    }
    #[cfg(local_pack)]
#[test]
    fn escape_fast_win(){
        for (i,key,stage,page) in [(582,"d17","d29",7),(871,"d109","d110",4)] {
            let mut r=start(i,100,100);
            pick(&mut r,1);
            r.interact(true);
            pick(&mut r,0);
            assert_eq!((r.get(key),r.get(stage)),(0,7));
            r.interact(true);
            assert_eq!(r.prompt.unwrap()["id"],page);
        }
    }
    #[cfg(local_pack)]
#[test]
    fn escape_slow_win(){
        for (i,n,key,stage) in [(582,4,"d17","d29"),(871,10,"d109","d110")] {
            let mut r=start(i,10,500);
            pick(&mut r,1);
            r.interact(true);
            for turn in 1..=n {
                pick(&mut r,0);
                if turn<n {assert_ne!(r.get(stage),7);pick(&mut r,0);}
            }
            assert_eq!((r.get(key),r.get(stage)),(0,7));
        }
    }
}
