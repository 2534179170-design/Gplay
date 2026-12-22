use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub type Res<T> = Result<T, String>;
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
pub fn err(e: impl std::fmt::Display) -> String {
    format!("读写游戏库失败，请检查文件权限和可用空间。{e}")
}
pub fn key(p: &str) -> String {
    p.trim_start_matches(r"\\?\")
        .replace('/', r"\")
        .to_lowercase()
}
pub fn exe(path: &str) -> Res<String> {
    let p = Path::new(path);
    if !p.is_file() || !path.to_lowercase().ends_with(".exe") {
        return Err("找不到可运行的游戏文件，请重新选择。".into());
    }
    let path = std::fs::canonicalize(p).map_err(err)?;
    if std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .as_ref()
        == Some(&path)
    {
        return Err("请选游戏程序，不能选择 Gplay 自身。".into());
    }
    let s = path.to_string_lossy();
    Ok(if s.starts_with(r"\\?\UNC\") {
        format!(r"\\{}", &s[8..])
    } else {
        s.trim_start_matches(r"\\?\").to_string()
    })
}
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Game {
    pub id: i64,
    pub alias: String,
    pub title: String,
    pub path: String,
    pub target: String,
    pub status: u8,
    pub fav: bool,
    pub tags: Vec<String>,
    // Preserve existing Bangumi IDs. Negative values encode VNDB entries; zero is unbound.
    pub subject: i64,
    pub name: String,
    pub original: String,
    pub summary: String,
    pub score: f64,
    pub cover: String,
    pub wallpaper: String,
    pub date: String,
    pub updated: i64,
    pub hint: String,
    pub manual: bool,
    #[serde(skip_deserializing)]
    pub seconds: i64,
    #[serde(skip_deserializing)]
    pub running: bool,
    #[serde(skip_deserializing)]
    pub last: i64,
}
#[derive(Clone, PartialEq)]
pub struct Job {
    pub id: i64,
    pub subject: i64,
}
pub struct Db {
    pub con: Connection,
    pub root: PathBuf,
    pub live: HashSet<i64>,
    pub jobs: VecDeque<Job>,
    pub active: Option<Job>,
    pub warning: String,
}
impl Db {
    pub fn open(root: PathBuf) -> Res<Self> {
        std::fs::create_dir_all(root.join("Covers")).map_err(err)?;
        let con = Connection::open(root.join("games.db")).map_err(err)?;
        con.execute_batch("PRAGMA foreign_keys=ON;
 CREATE TABLE IF NOT EXISTS games(id INTEGER PRIMARY KEY AUTOINCREMENT,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS tags(name TEXT PRIMARY KEY);
 CREATE TABLE IF NOT EXISTS sessions(game INTEGER REFERENCES games(id) ON DELETE CASCADE,pid INTEGER,start INTEGER,stop INTEGER,PRIMARY KEY(game,pid,start));
 CREATE TABLE IF NOT EXISTS pauses(start INTEGER PRIMARY KEY,stop INTEGER);").map_err(err)?;
        Ok(Self {
            con,
            root,
            live: HashSet::new(),
            jobs: VecDeque::new(),
            active: None,
            warning: String::new(),
        })
    }
    pub fn games(&self) -> Res<Vec<Game>> {
        let mut st = self
            .con
            .prepare("SELECT id,data FROM games ORDER BY id DESC")
            .map_err(err)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        rows.map(|row| {
            let (id, json) = row.map_err(err)?;
            let mut g: Game = serde_json::from_str(&json).map_err(err)?;
            g.id = id;
            Ok(g)
        })
        .collect()
    }
    pub fn get(&self, id: i64) -> Res<Game> {
        let data: String = self
            .con
            .query_row("SELECT data FROM games WHERE id=?", [id], |row| row.get(0))
            .map_err(|_| "游戏已不在库中。".to_string())?;
        let mut game: Game = serde_json::from_str(&data).map_err(err)?;
        game.id = id;
        Ok(game)
    }
    pub fn save(&self, g: &Game) -> Res<()> {
        self.con
            .execute(
                "UPDATE games SET data=? WHERE id=?",
                params![serde_json::to_string(g).map_err(err)?, g.id],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn add(&mut self, path: &str, title: String) -> Res<(i64, bool)> {
        let path = exe(path)?;
        if let Some(g) = self
            .games()?
            .iter()
            .find(|g| key(&g.path) == key(&path) || key(&g.target) == key(&path))
        {
            return Ok((g.id, false));
        }
        let g = Game {
            title,
            path: path.clone(),
            target: path,
            ..Default::default()
        };
        self.con
            .execute(
                "INSERT INTO games(data) VALUES(?)",
                [serde_json::to_string(&g).map_err(err)?],
            )
            .map_err(err)?;
        let id = self.con.last_insert_rowid();
        self.queue(id, 0);
        Ok((id, true))
    }
    pub fn queue(&mut self, id: i64, subject: i64) {
        let j = Job { id, subject };
        if self.active.as_ref() == Some(&j) || self.jobs.contains(&j) {
            return;
        }
        self.jobs.retain(|q| q.id != id);
        self.jobs.push_back(j)
    }
    pub fn tags(&self) -> Res<Vec<String>> {
        let mut s = self
            .con
            .prepare("SELECT name FROM tags ORDER BY rowid")
            .map_err(err)?;
        let rows = s.query_map([], |r| r.get(0)).map_err(err)?;
        rows.collect::<Result<Vec<String>, _>>().map_err(err)
    }
    pub fn pause(&self, a: i64, b: i64) -> Res<()> {
        self.con
            .execute("INSERT OR REPLACE INTO pauses VALUES(?,?)", (a, b))
            .map_err(err)?;
        Ok(())
    }
    pub fn record(&self, id: i64, pid: u32, start: i64, stop: i64) -> Res<()> {
        self.con.execute("INSERT INTO sessions VALUES(?,?,?,?) ON CONFLICT(game,pid,start) DO UPDATE SET stop=max(stop,excluded.stop)",params![id,pid,start,stop]).map_err(err)?;
        Ok(())
    }
    pub fn library(&self) -> Res<Vec<Game>> {
        let mut games = self.games()?;
        let mut ps = self
            .con
            .prepare("SELECT start,stop FROM pauses ORDER BY start")
            .map_err(err)?;
        let pauses = ps
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let mut q = self
            .con
            .prepare("SELECT start,stop FROM sessions WHERE game=? ORDER BY start")
            .map_err(err)?;
        for g in &mut games {
            let mut end = 0;
            let mut elapsed = 0;
            let mut rows = q.query([g.id]).map_err(err)?;
            while let Some(r) = rows.next().map_err(err)? {
                let a = r.get::<_, i64>(0).map_err(err)?.max(end);
                let b: i64 = r.get(1).map_err(err)?;
                if b <= a {
                    continue;
                }
                let mut t = a;
                for &(p, s) in &pauses {
                    if p >= b {
                        break;
                    }
                    if s > t {
                        elapsed += p.min(b).max(t) - t;
                        t = s.min(b)
                    }
                }
                elapsed += b - t;
                end = b;
            }
            g.seconds = elapsed / 1000;
            g.last = end;
            g.running = self.live.contains(&g.id);
        }
        Ok(games)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn sample() -> Db {
        let path = std::env::temp_dir().join(format!(
            "Gplay-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let db = Db::open(path).unwrap();
        db.con
            .execute("INSERT INTO games(id,data) VALUES(1,'{}')", [])
            .unwrap();
        db
    }
    #[test]
    fn overlap_resume_sleep() {
        let d = sample();
        d.record(1, 23, 0, 1800000).unwrap();
        d.record(1, 23, 0, 3600000).unwrap();
        d.record(1, 23, 0, 7200000).unwrap();
        d.record(1, 24, 800000, 4400000).unwrap();
        assert_eq!(d.library().unwrap()[0].seconds, 7200);
        d.pause(1800000, 2400000).unwrap();
        assert_eq!(d.library().unwrap()[0].seconds, 6600);
        d.record(1, 23, 7500000, 7800000).unwrap();
        assert_eq!(d.library().unwrap()[0].seconds, 6900);
    }
}
