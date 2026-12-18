//! File pocket (« Poche »): what the Start button swallowed, kept until it is dragged back out, all files at once.
//! Only paths are held (`kv.file_pocket`): the files stay where they are and are never moved, changed or deleted.

use crate::storage::db::Db;
use crate::storage::shelf::{self, ShelfItem};
use crate::win32::{app_search, clipboard, file_drag};

const KEY: &str = "file_pocket";
/// Far more than anyone drops at once: a drop is never cut short without a word.
const MAX: usize = 5000;

/// What the pocket holds, files that are gone left out.
pub fn list(db: &Db) -> Vec<ShelfItem> {
    shelf::items(shelf::stored(db, KEY))
}

fn existing(db: &Db) -> Vec<String> {
    list(db).into_iter().map(|i| i.path).collect()
}

fn save(db: &Db, all: &[String]) -> Result<Vec<ShelfItem>, String> {
    db.kv_set(KEY, &serde_json::to_string(all).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(list(db))
}

/// Files dropped on the Start button: existing local paths only.
pub fn add(db: &Db, added: Vec<String>) -> Result<Vec<ShelfItem>, String> {
    let ok = added.into_iter().filter(|p| app_search::is_local_path(p) && std::path::Path::new(p).exists()).collect();
    // Gone files leave for good here: the pocket is temporary.
    save(db, &shelf::merged(existing(db), ok, MAX))
}

/// Empties the pocket; the files stay where they are.
pub fn clear(db: &Db) -> Result<Vec<ShelfItem>, String> {
    save(db, &[])
}

/// The files handed over leave; one swallowed meanwhile stays.
fn without(all: Vec<String>, gone: &[String]) -> Vec<String> {
    all.into_iter().filter(|p| !gone.contains(p)).collect()
}

/// Drags every file out in one go, as copies. Blocking until the button is let go. Dropped somewhere, they leave the
/// pocket when `empty`; let go over nothing (or Escape), they all stay.
pub fn drag_out(db: &Db, empty: bool, ui_thread: u32) -> Result<Vec<ShelfItem>, String> {
    let all = existing(db);
    if all.is_empty() {
        return clear(db);
    }
    if file_drag::copy_out_all(&all, ui_thread)? && empty {
        return save(db, &without(existing(db), &all));
    }
    Ok(list(db))
}

/// Every file on the clipboard, to paste anywhere (Ctrl+V).
pub fn copy(db: &Db) -> Result<(), String> {
    let all = existing(db);
    if all.is_empty() { Err("nothing to copy".into()) } else { clipboard::copy_files(&all) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pocket_keeps_paths_apart_from_the_shelf_and_never_touches_the_files() {
        let dir = std::env::temp_dir().join(format!("lucent-pocket-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n).to_string_lossy().into_owned();
        for n in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(p(n), n).unwrap();
        }
        let db = Db::open_file(&dir.join("t.db")).unwrap();
        assert_eq!(add(&db, vec![p("a.txt"), p("nope.txt")]).unwrap().len(), 1, "a missing file is not swallowed");
        assert_eq!(add(&db, vec![p("a.txt"), p("b.txt")]).unwrap().len(), 2, "no file twice");
        assert!(shelf::list(&db).is_empty());
        // One more swallowed while the first two are dragged out: it stays.
        let out = existing(&db);
        add(&db, vec![p("c.txt")]).unwrap();
        assert_eq!(without(existing(&db), &out), [p("c.txt")]);
        std::fs::remove_file(p("b.txt")).unwrap();
        assert_eq!(list(&db).len(), 2, "a deleted file is not offered");
        // A whole folder of pictures at once: all of them, not the shelf's 64.
        let many: Vec<String> = (0..150).map(|i| p(&format!("{i}.png"))).collect();
        many.iter().for_each(|f| std::fs::write(f, "x").unwrap());
        assert_eq!(add(&db, many).unwrap().len(), 152);
        assert!(clear(&db).unwrap().is_empty());
        assert!(copy(&db).is_err());
        assert!(std::path::Path::new(&p("a.txt")).exists());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
