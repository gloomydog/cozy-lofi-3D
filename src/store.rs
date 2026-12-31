//! 自分で作った部屋の保存 (~/.local/share/cozy-room/my-rooms.json)
use crate::{cast::CAST, items::Layout};
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct Saved { pub id: String, pub name: String, pub layout: Layout }
pub struct Store { path: Option<PathBuf>, pub rooms: Vec<Saved>, /** それぞれのキャラが今いる部屋 */ using: [String; 2] }
impl Store {
    pub fn place() -> Option<PathBuf> { let d = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?; Some(d.join("cozy-room/my-rooms.json")) }
    pub fn open(path: Option<PathBuf>) -> Store {
        let mut s = Store { path, rooms: vec![], using: CAST.each_ref().map(|c| c.key.to_string()) };
        let Some(text) = s.path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { // 読めないものは、上書きせずに取っておく
            let p = s.path.as_ref().unwrap(); eprintln!("could not read {}, keeping it as my-rooms.broken.json", p.display()); std::fs::rename(p, p.with_file_name("my-rooms.broken.json")).ok(); return s };
        for r in v["rooms"].as_array().into_iter().flatten() { if let (Some(id), Some(name), Some(layout)) = (r["id"].as_str(), r["name"].as_str(), Layout::parse(&r["items"])) { s.rooms.push(Saved { id: id.into(), name: name.into(), layout }); } }
        for (u, c) in s.using.iter_mut().zip(&CAST) { if let Some(id) = v["using"][c.key].as_str() { *u = id.into(); } } s
    }
    fn write(&self) -> bool {
        let Some(p) = &self.path else { return true };
        let v = json!({ "using": { CAST[0].key: self.using[0], CAST[1].key: self.using[1] }, "rooms": self.rooms.iter().map(|r| json!({ "id": r.id, "name": r.name, "items": r.layout.save() })).collect::<Vec<_>>() });
        let t = p.with_extension("tmp"); let ok = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&t, serde_json::to_string_pretty(&v).unwrap())).and_then(|_| std::fs::rename(&t, p)); if let Err(e) = &ok { eprintln!("could not save {}: {e}", p.display()); } ok.is_ok()
    }
    pub fn mine(&self, id: &str) -> bool { self.rooms.iter().any(|r| r.id == id) }
    fn exists(&self, id: &str) -> bool { CAST.iter().any(|c| c.key == id) || self.mine(id) }
    pub fn name(&self, id: &str) -> String { self.rooms.iter().find(|r| r.id == id).map(|r| r.name.clone()).or_else(|| CAST.iter().find(|c| c.key == id).map(|c| format!("{}'s Room", c.name))).unwrap_or_default() }
    pub fn layout(&self, id: &str) -> Layout { self.rooms.iter().find(|r| r.id == id).map_or_else(|| Layout::builtin(id), |r| r.layout.clone()) }
    /// キャラ i が今いる部屋
    pub fn using(&self, i: usize) -> &str { if self.exists(&self.using[i]) { &self.using[i] } else { CAST[i].key } }
    pub fn set_using(&mut self, i: usize, id: &str) { if self.using[i] != id { self.using[i] = id.into(); self.write(); } }
    /// 新しく登録する。付けた番号を返す。書き込めなければ None
    pub fn add(&mut self, l: &Layout) -> Option<String> {
        let n = (1..).find(|n| !self.mine(&format!("my-{n}"))).unwrap(); let id = format!("my-{n}"); let name = (n..).map(|n| format!("My Room {n}")).find(|m| self.rooms.iter().all(|r| r.name != *m)).unwrap();
        self.rooms.push(Saved { id: id.clone(), name, layout: l.clone() }); if self.write() { Some(id) } else { self.rooms.pop(); None }
    }
    pub fn update(&mut self, id: &str, l: &Layout) -> bool { if let Some(r) = self.rooms.iter_mut().find(|r| r.id == id) { r.layout = l.clone(); } self.write() }
    pub fn rename(&mut self, id: &str, name: &str) { if let Some(r) = self.rooms.iter_mut().find(|r| r.id == id) { r.name = name.into(); } self.write(); }
    pub fn remove(&mut self, id: &str) { self.rooms.retain(|r| r.id != id); self.write(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_my_rooms() {
        let dir = std::env::temp_dir().join(format!("cozy-room-test-{}", std::process::id())); let p = dir.join("x/my-rooms.json");
        let mut s = Store::open(Some(p.clone())); let mut l = Layout::builtin("fish"); l.0[0].colors[0] = Some([1, 2, 3]); let id = s.add(&l).unwrap(); s.rename(&id, "Blue \"nest\""); s.set_using(0, &id);
        let mut t = Store::open(Some(p.clone())); assert_eq!((t.using(0), t.using(1)), (id.as_str(), "fish")); assert_eq!(t.name(&id), "Blue \"nest\""); assert_eq!(t.layout(&id).save(), l.save());
        t.remove(&id); assert_eq!(Store::open(Some(p.clone())).using(0), "claude");
        std::fs::write(&p, "{broken").unwrap(); assert!(Store::open(Some(p.clone())).rooms.is_empty()); assert_eq!(std::fs::read_to_string(p.with_file_name("my-rooms.broken.json")).unwrap(), "{broken");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
