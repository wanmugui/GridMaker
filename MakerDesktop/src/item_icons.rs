fn item_indices() -> impl Iterator<Item = usize> {
    (1..=26).chain(32..=49)
}
fn item_icon_name(n: usize) -> String {
    format!("ActivePropsSkill{n:02}")
}
fn item_icon(v: &V) -> usize {
    let n = ix(&v["quickIcon"]);
    if item_indices().any(|x| x == n) {
        return n;
    }
    let name = st(&v["name"]);
    if play::timed(v) || name.contains("爆破") || name.contains("炸弹") {
        5
    } else if name.contains("矿镐") || name.contains("钻头") {
        17
    } else if num(&v["heal"]) > 0 {
        12
    } else if num(&v["energy"]) > 0 {
        3
    } else if v["kind"] == "gear" {
        33
    } else {
        20
    }
}

fn pickup_row<'a>(d: &'a V, id: &str) -> Option<&'a V> {
    arr(&d["mk17"]["db"])
        .iter()
        .find(|r| !id.is_empty() && r["kind"] == "item" && r["id"] == id)
}
fn pickup_key(c: &V, row: &V) -> String {
    match st(&c["ref"]) {
        "" | "EventIconQuestion" => item_icon_name(item_icon(row)),
        custom => custom.into(),
    }
}
