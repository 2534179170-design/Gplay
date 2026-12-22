use crate::{bangumi, monitor, store::*};
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Mutex, MutexGuard},
};
use tauri::State;

type Store<'a> = State<'a, Mutex<Db>>;
fn lock<'a>(state: &'a Store<'_>) -> Res<MutexGuard<'a, Db>> {
    state
        .lock()
        .map_err(|_| "游戏库忙，请重启后再试。".to_owned())
}
#[tauri::command]
pub fn library(db: Store) -> Res<Value> {
    let d = lock(&db)?;
    let pending: Vec<_> = d.active.iter().chain(d.jobs.iter()).map(|j| j.id).collect();
    Ok(json!({"games":d.library()?,"tags":d.tags()?,"pending":pending,"warning":d.warning}))
}
#[tauri::command]
pub fn setting(
    db: Store,
    sort: Option<String>,
    theme: Option<String>,
    cover_background: Option<bool>,
) -> Res<Value> {
    let guard = lock(&db)?;
    let file = guard.root.join("Settings.json");
    let mut config = std::fs::read(&file)
        .ok()
        .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if sort.is_some() || theme.is_some() || cover_background.is_some() {
        if let Some(enabled) = cover_background {
            config["coverBackground"] = json!(enabled);
        }
        if let Some(s) = sort {
            config["sort"] = json!(s)
        }
        if let Some(s) = theme {
            if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("请选择有效的背景色。".into());
            }
            config["theme"] = json!(s)
        }
        std::fs::write(file, config.to_string()).map_err(err)?;
    }
    Ok(config)
}
#[tauri::command]
pub async fn cover(db: Store<'_>, file: String) -> Res<String> {
    if !bangumi::safe_cover(&file) {
        return Err("封面暂不可用。".into());
    }
    let path = lock(&db)?.root.join("Covers").join(file);
    let bytes = std::fs::read(path).map_err(err)?;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"RIFF") {
        "webp"
    } else {
        "jpeg"
    };
    Ok(format!(
        "data:image/{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
#[tauri::command]
pub async fn pick(folder: bool) -> Res<Option<String>> {
    let f = rfd::AsyncFileDialog::new();
    let path = if folder {
        f.set_title("选择游戏总目录").pick_folder().await
    } else {
        f.set_title("选择游戏启动程序")
            .add_filter("游戏程序", &["exe"])
            .pick_file()
            .await
    };
    Ok(path.map(|p| p.path().to_string_lossy().into_owned()))
}
#[derive(Serialize)]
pub struct Entry {
    title: String,
    paths: Vec<String>,
    reason: String,
}
fn text(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
pub fn title_for(p: &Path) -> String {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    let mut parent = p.parent();
    while let Some(dir) = parent {
        let t = text(dir);
        if ![
            "bin", "win64", "win32", "x64", "x86", "binaries", "game", "data", "www", "release",
        ]
        .contains(&t.to_lowercase().as_str())
        {
            break;
        }
        parent = dir.parent();
    }
    let name = parent.map(text).unwrap_or_default();
    let name = name.trim();
    if name.is_empty()
        || ["games", "desktop", "downloads", "游戏", "游戏库"]
            .contains(&name.to_lowercase().as_str())
    {
        stem.to_string()
    } else {
        // Strip only packaging labels. Retain edition markers and years.
        let mut clean = name;
        for suffix in [
            "[汉化版]",
            "【汉化版】",
            "[中文版]",
            "【中文版】",
            "[简体中文]",
            "(简体中文)",
            "（简体中文）",
        ] {
            clean = clean.trim_end_matches(suffix).trim_end()
        }
        if clean.is_empty() {
            stem.to_string()
        } else {
            clean.to_owned()
        }
    }
}
fn tool(n: &str) -> bool {
    [
        "unins",
        "uninstall",
        "config",
        "setup",
        "install",
        "patch",
        "update",
        "unitycrashhandler",
        "crashreport",
        "dxsetup",
        "vcredist",
        "vc_redist",
        "redist",
        "settings",
        "卸载",
        "设置",
        "gplay.exe",
    ]
    .iter()
    .any(|prefix| n.starts_with(prefix))
}
pub fn scan_dir(root: &str) -> Vec<Entry> {
    let mut folders: BTreeMap<String, Entry> = BTreeMap::new();
    let mut issues = vec![];
    for item in walkdir::WalkDir::new(root)
        .max_depth(10)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !(e.file_type().is_dir()
                    && matches!(
                        e.file_name().to_string_lossy().to_lowercase().as_str(),
                        ".git"
                            | "node_modules"
                            | "_commonredist"
                            | "$recycle.bin"
                            | "system volume information"
                            | "redist"
                            | "__macosx"
                    ))
        })
    {
        let item = match item {
            Ok(v) => v,
            Err(e) => {
                let path = e.path().unwrap_or(Path::new(root));
                issues.push(Entry {
                    title: text(path),
                    paths: vec![path.to_string_lossy().into_owned()],
                    reason: "无法访问目录".into(),
                });
                continue;
            }
        };
        let path = item.path();
        let n = text(path).to_lowercase();
        if !item.file_type().is_file() || !n.ends_with(".exe") || tool(&n) {
            continue;
        }
        let folder = path.parent().unwrap_or(path).to_string_lossy().into_owned();
        folders
            .entry(folder)
            .or_insert_with(|| Entry {
                title: title_for(path),
                paths: vec![],
                reason: String::new(),
            })
            .paths
            .push(path.to_string_lossy().into_owned());
    }
    issues.extend(folders.into_values());
    issues
}
#[tauri::command]
pub async fn scan(root: String) -> Res<Vec<Entry>> {
    tauri::async_runtime::spawn_blocking(move || scan_dir(&root))
        .await
        .map_err(err)
}
#[tauri::command]
pub fn import_game(db: Store, path: String) -> Res<(i64, bool)> {
    let title = title_for(Path::new(&path));
    lock(&db)?.add(&path, title)
}
#[tauri::command]
pub async fn search(keyword: String, source: Option<String>) -> Res<Vec<bangumi::Choice>> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = bangumi::client()?;
        if source.as_deref() == Some("vndb") {
            return crate::vndb::search(&client, &keyword);
        }
        let bgm = bangumi::search(&client, &keyword);
        if source.as_deref() == Some("bgm") || bgm.as_ref().is_ok_and(|xs| !xs.is_empty()) {
            return bgm;
        }
        crate::vndb::search(&client, &keyword)
    })
    .await
    .map_err(err)?
}
pub fn launch(g: &Game) -> Res<()> {
    let p = exe(&g.path)?;
    let dir = Path::new(&p).parent().ok_or("找不到游戏目录。")?;
    std::process::Command::new(&p)
        .env_remove("GPLAY_BGM_TOKEN")
        .current_dir(dir)
        .spawn()
        .map_err(|e| format!("启动失败，请检查游戏文件和权限。{e}"))?;
    Ok(())
}
#[tauri::command]
pub fn action(app: tauri::AppHandle, db: Store, id: i64, op: String, arg: String) -> Res<()> {
    let mut d = lock(&db)?;
    let tag = arg.trim();
    match op.as_str() {
        "exit" => {
            monitor::tick(&mut d)?;
            drop(d);
            app.exit(0);
            return Ok(());
        }
        "refreshAll" => {
            for g in d.games()? {
                if !g.manual {
                    d.queue(g.id, 0)
                }
            }
            return Ok(());
        }
        "newTag" => {
            if tag.is_empty() || tag.chars().count() > 32 {
                return Err("分类名应为 1 至 32 个字符。".into());
            }
            if d.tags()?.contains(&tag.to_string()) {
                return Err("该分类已存在。".into());
            }
            d.con
                .execute("INSERT INTO tags VALUES(?)", [tag])
                .map_err(err)?;
            return Ok(());
        }
        "removeTag" => {
            let tx = d.con.unchecked_transaction().map_err(err)?;
            for mut g in d.games()? {
                g.tags.retain(|s| s != tag);
                d.save(&g)?
            }
            d.con
                .execute("DELETE FROM tags WHERE name=?", [tag])
                .map_err(err)?;
            tx.commit().map_err(err)?;
            return Ok(());
        }
        _ => {}
    }
    let mut g = d.get(id)?;
    match op.as_str() {
        "wallpaper" => {
            let old = std::mem::take(&mut g.wallpaper);
            let dir = d.root.join("Covers");
            if !arg.is_empty() {
                if arg.len() > 28_000_000 {
                    return Err("背景图片不能超过 20 MB。".into());
                }
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(&arg)
                    .map_err(err)?;
                if bytes.len() > 20 * 1024 * 1024
                    || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                        || bytes.starts_with(&[255, 216, 255])
                        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")))
                {
                    return Err("请选择不超过 20 MB 的 PNG、JPEG 或 WebP 图片。".into());
                }
                g.wallpaper = format!("0-{id}-{}.img", now());
                std::fs::write(dir.join(&g.wallpaper), bytes).map_err(err)?;
            }
            d.save(&g)?;
            if old != g.wallpaper && old.starts_with("0-") && bangumi::safe_cover(&old) {
                let _ = std::fs::remove_file(dir.join(old));
            }
            return Ok(());
        }
        "play" => {
            if d.live.contains(&id) {
                return Err("游戏已在运行。".into());
            }
            launch(&g)?;
            monitor::tick(&mut d)?;
            return Ok(());
        }
        "favorite" => g.fav = !g.fav,
        "alias" => g.alias = arg.trim().chars().take(120).collect(),
        "status" => {
            g.status = arg
                .parse::<u8>()
                .ok()
                .filter(|s| *s < 4)
                .ok_or("未知的游戏状态。")?
        }
        "tag" => {
            if !d.tags()?.contains(&arg) {
                return Err("分类已移除。".into());
            }
            if g.tags.contains(&arg) {
                g.tags.retain(|s| s != &arg)
            } else {
                g.tags.push(arg)
            }
        }
        "path" | "target" => {
            if d.live.contains(&id) {
                return Err("请先关闭游戏再修改路径。".into());
            }
            let p = exe(&arg)?;
            if d.games()?.iter().any(|other| {
                other.id != id && (key(&other.path) == key(&p) || key(&other.target) == key(&p))
            }) {
                return Err("该程序已关联其他游戏。".into());
            }
            if op == "path" {
                if g.target == g.path {
                    g.target = p.clone()
                }
                g.path = p
            } else {
                g.target = p
            }
        }
        "detach" => {
            g.subject = 0;
            g.name.clear();
            g.original.clear();
            g.date.clear();
            g.score = 0.;
            g.cover.clear();
            g.summary.clear();
            g.manual = true;
            g.updated = 0;
            g.hint.clear();
            d.jobs.retain(|j| j.id != id)
        }
        "match" => {
            let subject = arg.parse::<i64>().map_err(err)?;
            d.queue(id, subject);
            return Ok(());
        }
        "refresh" => {
            g.manual = false;
            d.queue(id, 0)
        }
        "remove" => {
            if d.live.contains(&id) {
                return Err("请先退出游戏。".into());
            }
            d.con
                .execute("DELETE FROM games WHERE id=?", [id])
                .map_err(err)?;
            d.jobs.retain(|j| j.id != id);
            if bangumi::safe_cover(&g.cover) {
                let _ = std::fs::remove_file(d.root.join("Covers").join(&g.cover));
            }
            if g.wallpaper.starts_with("0-") && bangumi::safe_cover(&g.wallpaper) {
                let _ = std::fs::remove_file(d.root.join("Covers").join(&g.wallpaper));
            }
            return Ok(());
        }
        _ => return Err("未知操作。".into()),
    }
    d.save(&g)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn five_minutes() {
        let mut d = crate::store::tests::sample();
        let root = d.root.clone();
        let src = root.join("fixture.rs");
        std::fs::write(
            &src,
            "fn main(){std::thread::sleep(std::time::Duration::from_secs(300))}",
        )
        .unwrap();
        let path = root.join("Game.exe");
        assert!(std::process::Command::new("rustc")
            .arg(&src)
            .arg("-o")
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let (id, _) = d.add(path.to_str().unwrap(), "计时样本".into()).unwrap();
        let other = root.join("同名");
        std::fs::create_dir_all(&other).unwrap();
        let copy = other.join("Game.exe");
        std::fs::copy(&path, &copy).unwrap();
        let (other_id, _) = d.add(copy.to_str().unwrap(), "另一个样本".into()).unwrap();
        launch(&d.get(id).unwrap()).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(6));
        for i in 0..210 {
            if i == 15 {
                drop(d);
                std::thread::sleep(std::time::Duration::from_secs(5));
                d = Db::open(root.clone()).unwrap()
            }
            monitor::tick(&mut d).unwrap();
            if !d.live.contains(&id) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
        let games = d.library().unwrap();
        let secs = games.iter().find(|g| g.id == id).unwrap().seconds;
        println!("5 分钟样本计时结果 {secs} 秒");
        assert!((295..=305).contains(&secs));
        assert_eq!(games.iter().find(|g| g.id == other_id).unwrap().seconds, 0);
    }
    #[test]
    fn scan_and_dedup() {
        let mut d = crate::store::tests::sample();
        let folder = d.root.join("测试 中文");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["Game.exe", "Config.exe", "Uninstall.exe"] {
            std::fs::write(folder.join(name), []).unwrap()
        }
        let list = scan_dir(folder.to_str().unwrap());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].paths.len(), 1);
        let path = &list[0].paths[0];
        assert!(d.add(path, "测试".into()).unwrap().1);
        assert!(!d.add(path, "重复".into()).unwrap().1)
    }
}
