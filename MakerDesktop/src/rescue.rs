use super::*;

pub(super) fn apply(d:&mut V){
 let path="/others/0/702/pages17";
 let Some(p)=d.pointer(path) else{return};
 let q=&d["quest"];
 if q["endings"][0]["when"]!=json!([{"key":"d522","op":"eq","n":3}]) || arr(p).len()!=143 || p[55]["options"][0]["yes"]!=57 || p[26]["text"]!="无人应答。" || d["w"]!=46 || d["others"][1][762]["t"]!="floor" || d["others"][1][763]["t"]!="exit" || arr(&q["endings"]).len()!=1 || q["endings"][0]["id"]!="together" || !["friends","prophecy","farewell"].iter().all(|id|arr(&q["goals"]).iter().any(|g|g["id"]==*id)) || !(0..2).all(|i|p[17]["options"][i]["inferredFrom"]=="推断：第18页人数提示、第20页阵营变量及第22页共同问答"){return}
 // Preserve every original requirement on the recorded route only.
 let q=&mut d["quest"];
 let mut extra=vec![];
 for g in q["goals"].as_array_mut().unwrap(){
 if matches!(st(&g["id"]),"friends"|"prophecy"|"farewell"){
 extra.extend_from_slice(arr(&g["when"]));g["optional"]=json!(true);
 }
 }
 let endings=q["endings"].as_array_mut().unwrap();endings[0]["when"].as_array_mut().unwrap().extend(extra);
 for (i,(id,name)) in [("virtue","美德阵营"),("sin","罪恶阵营")].into_iter().enumerate(){
 endings.push(json!({"id":id,"name":format!("与{name}离开"),"inferredFrom":"推断：第66页","when":[{"key":"d522","op":"eq","n":i+1},{"key":"friends","op":"ge","n":7},{"key":"d521","op":"eq","n":145}]}));
 }
 let p=d.pointer_mut(path).unwrap().as_array_mut().unwrap();
 let source="推断：第18、20、66页；单阵营支援、结局与出口衔接未录制";
 for page in &mut p[25..55]{
 if page["options"][2]["yes"]==27 && page["options"][2]["label"]=="呼叫救援" {
 let o=&mut page["options"][2];o["branch"]=json!([{"key":"d522","op":"eq","n":3}]);o["no"]=json!(144);o["inferredFrom"]=json!(source);
 }
 }
 let win=&mut p[55]["options"][0];win["branch"]=json!([{"key":"d522","op":"eq","n":3}]);win["no"]=json!(145);win["inferredFrom"]=json!(source);
 let aid=json!({"id":144,"name":"呼叫救援","trigger":"jump","when":[],"text":"你听到了回应。朋友们在等你打赢这一战。","inferredFrom":source,"options":[{"label":"继续","when":[],"branch":[],"yes":28,"no":0,"do":[{"key":"d521","op":"set","n":28}]}]});
 let mut end=json!({"id":145,"name":"告别","trigger":"jump","when":[],"text":"出口就在眼前。","inferredFrom":source,"options":[]});
 for (i,(id,name)) in [("virtue","美德阵营"),("sin","罪恶阵营")].into_iter().enumerate(){
 let _=id;let when=json!([{"key":"d522","op":"eq","n":i+1}]);
 end["options"].as_array_mut().unwrap().push(json!({"label":format!("与{name}离开"),"when":when,"branch":[],"yes":0,"no":0,"do":[{"key":"d521","op":"set","n":145}],"transfer":{"map":3,"page":0,"x":27,"y":17}}));
 }
 p.push(aid);p.push(end);
}
#[cfg(all(test,not(target_arch="wasm32")))]
#[cfg(local_pack)]
#[test]
fn rescue_play(){
 let raw=serde_json::from_slice(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../预言之下-正篇.gridmaker")).unwrap()).unwrap();
 let (d,_)=read_project(raw).unwrap();
 let lib=load_library();
 for (n,j,ending,call) in [(6,0,"",false),(7,0,"virtue",true),(7,1,"sin",false),(13,1,"sin",true),(14,2,"together",true),(14,1,"sin",true),(14,0,"virtue",false)] {
 let mut r=Play::new(&d).unwrap();r.z=1;r.pos=702;r.prompt=Some(d["others"][0][702]["pages17"][17].clone());
 for (k,v) in [("friends",n),("d5",1),("d15",1),("d269",1),("d523",1),("d6",100),("attack",1000),("hp",1000),("d528",0)] {r.stats.insert(k.into(),v);}
 let opts=&r.prompt.as_ref().unwrap()["options"];
 for i in 0..3 {assert_eq!(r.enabled(&opts[i]),n>=if i==2{14}else{7});}
 if n<7 {continue}
 let mut seen=vec![];
 for _ in 0..150 {
 let p=r.prompt.as_ref().unwrap();let id=ix(&p["id"]);seen.push(id);
 let i=match id {18|145=>j,26 if call=>2,102=>3,_=>0};
 let o=p["options"][i].clone();assert!(r.enabled(&o),"{id} {ending}");r.choose(&o,1.);
 if r.z==2 {break}
 assert!(!r.ended,"{id}");
 }
 assert_eq!(r.get("d522"),j as i64+1);assert!(seen.contains(&56));assert_eq!(seen.contains(&58),j==2,"{ending}: {seen:?}");assert_eq!(seen.contains(&27),j==2 && call);assert_eq!(seen.contains(&144),j!=2 && call);assert_eq!(seen.contains(&143),j==2);
 assert_eq!(r.z,2);if j==2 {r.pos=762;r.stats.insert("d542".into(),16);}r.step(763,2.,&lib);assert!(r.ended,"{}",r.note);assert_eq!(r.ending,ending);
 }
}
