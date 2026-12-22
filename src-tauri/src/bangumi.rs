use crate::store::*;
use reqwest::blocking::Client;
use serde::Serialize;
use serde_json::{json, Value};
use std::{io::Read, path::Path, sync::Mutex, time::Duration};
use tauri::Manager;
const API: &str = "https://api.bgm.tv/v0";
const WEEK: i64 = 604800000;
pub fn client() -> Res<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(14))
        .user_agent(concat!(
            "Gplay/",
            env!("CARGO_PKG_VERSION"),
            " (2534179170-design; Windows)"
        ))
        .build()
        .map_err(|_| "无法初始化网络连接。".into())
}
#[derive(Clone, Serialize, Debug)]
pub struct Choice {
    pub id: i64,
    #[serde(skip)]
    pub names: Vec<String>,
    pub name: String,
    pub original: String,
    pub date: String,
    pub cover: String,
    pub score: f64,
    pub summary: String,
}
fn parse(v: &Value) -> Option<Choice> {
    if v["type"] != 4 {
        return None;
    }
    let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_owned();
    let original = s("name");
    let cn = s("name_cn");
    let cover = (v["nsfw"] == false)
        .then(|| {
            ["large", "common", "medium"]
                .iter()
                .find_map(|k| {
                    v["images"][*k]
                        .as_str()
                        .filter(|u| u.starts_with("https://lain.bgm.tv/"))
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
        .into();
    let rating = &v["rating"];
    Some(Choice {
        id: v["id"].as_i64().filter(|n| *n > 0)?,
        names: vec![],
        name: if cn.is_empty() { original.clone() } else { cn },
        original,
        date: s("date"),
        cover,
        summary: s("summary"),
        score: if rating["total"].as_u64().unwrap_or(0) > 0 {
            rating["score"].as_f64().unwrap_or_default()
        } else {
            0.
        },
    })
}
fn request(r: reqwest::blocking::RequestBuilder) -> Res<Value> {
    let r = match std::env::var("GPLAY_BGM_TOKEN") {
        Ok(token) if !token.trim().is_empty() => r.bearer_auth(token.trim()),
        _ => r,
    };
    let resp = r
        .send()
        .map_err(|_| "暂时连不上番组计划，已保留本地资料。")?;
    if resp.status().as_u16() == 401 {
        return Err("番组计划授权失败，请检查或移除 GPLAY_BGM_TOKEN。".into());
    }
    if resp.status().as_u16() == 429 {
        return Err("请求较多，请稍后重试。".into());
    }
    resp.error_for_status()
        .and_then(|r| r.json())
        .map_err(|_| "资料暂不可用，稍后可重试。".into())
}
pub fn keyword(title: &str) -> Res<&str> {
    let title = title.trim();
    if title.is_empty() || title.contains('\\') || title.starts_with('/') || title.contains(":/") {
        return Err("请输入作品名称。".into());
    }
    Ok(title)
}
pub fn search(c: &Client, title: &str) -> Res<Vec<Choice>> {
    let title = keyword(title)?;
    let v = request(
        c.post(format!("{API}/search/subjects?limit=16"))
            .json(&json!({"keyword":title,"filter":{"type":[4],"nsfw":true}})),
    )?;
    Ok(v["data"]
        .as_array()
        .ok_or("搜索服务暂时不可用。")?
        .iter()
        .filter_map(parse)
        .collect())
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}
fn identify(title: &str, items: Vec<Choice>) -> Res<i64> {
    if items.is_empty() {
        return Err("未找到资料，可修改关键词再试。".into());
    }
    let t = norm(title);
    let mut exact = items.iter().filter(|i| {
        norm(&i.name) == t || norm(&i.original) == t || i.names.iter().any(|s| norm(s) == t)
    });
    match (exact.next(), exact.next()) {
        (Some(one), None) => Ok(one.id),
        _ => Err("有相近作品，请确认匹配。".into()),
    }
}
fn image(c: &Client, url: &str, dir: &Path, id: i64) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    let mut bytes = vec![];
    c.get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .take(8_388_609)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 8_388_608
        || !(bytes.starts_with(&[255, 216, 255])
            || bytes.starts_with(b"\x89PNG")
            || bytes.starts_with(b"RIFF"))
    {
        return None;
    }
    let name = format!("{}-{}.img", id, now());
    std::fs::write(dir.join("Covers").join(&name), bytes).ok()?;
    Some(name)
}
fn retrieve(c: &Client, job: &Job, g: &Game, root: &Path) -> Res<(Choice, Option<String>)> {
    let id = if job.subject != 0 {
        job.subject
    } else if g.subject != 0 {
        g.subject
    } else {
        let primary = search(c, &g.title);
        let has_candidates = primary.as_ref().is_ok_and(|items| !items.is_empty());
        match primary.and_then(|items| identify(&g.title, items)) {
            Ok(id) => id,
            Err(e) => {
                let secondary = crate::vndb::search(c, &g.title);
                match secondary.and_then(|items| identify(&g.title, items)) {
                    Ok(id) => id,
                    Err(_) if has_candidates => return Err(e),
                    Err(fallback) => return Err(fallback),
                }
            }
        }
    };
    let item = if id < 0 {
        crate::vndb::by_id(c, id)?
    } else {
        parse(&request(c.get(format!("{API}/subjects/{id}")))?)
            .filter(|x| x.id == id)
            .ok_or("没有适用的公开游戏资料。")?
    };
    let file = image(c, &item.cover, root, id);
    Ok((item, file))
}
pub fn due(g: &Game, t: i64) -> bool {
    !g.manual && t - g.updated >= WEEK
}
pub fn worker(app: tauri::AppHandle) {
    let state = app.state::<Mutex<Db>>();
    let mut check = 0;
    loop {
        let work = {
            let Ok(mut db) = state.lock() else { return };
            let t = now();
            if t >= check {
                if let Ok(games) = db.games() {
                    for g in games {
                        if due(&g, t) {
                            db.queue(g.id, 0)
                        }
                    }
                }
                check = t + 3600000;
            }
            db.jobs.pop_front().and_then(|j| {
                let g = db.get(j.id).ok()?;
                db.active = Some(j.clone());
                Some((j, g, db.root.clone()))
            })
        };
        if let Some((j, old, root)) = work {
            let result = client().and_then(|c| retrieve(&c, &j, &old, &root));
            let Ok(mut db) = state.lock() else { return };
            db.active = None;
            if let Ok(mut g) = db.get(j.id) {
                if g.manual && j.subject == 0 {
                    continue;
                }
                let mut expired = String::new();
                match result {
                    Ok((x, file)) => {
                        if file.is_some() || x.id != g.subject {
                            expired = g.cover;
                            g.cover = file.unwrap_or_default()
                        }
                        g.name = x.name;
                        g.original = x.original;
                        g.subject = x.id;
                        g.summary = x.summary;
                        g.date = x.date;
                        g.score = x.score;
                        g.updated = now();
                        g.hint.clear();
                        g.manual = false;
                    }
                    Err(e) => g.hint = e,
                }
                if let Err(e) = db.save(&g) {
                    db.warning = e
                } else if !expired.is_empty() && safe_cover(&expired) {
                    let _ = std::fs::remove_file(root.join("Covers").join(expired));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(550))
    }
}
pub fn safe_cover(s: &str) -> bool {
    s.len() > 4
        && s.ends_with(".img")
        && s.trim_end_matches(".img")
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-')
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_and_ambiguity() {
        let mut v =
            json!({"id":123,"type":4,"name":"test","nsfw":false,"rating":{"total":0,"score":5}});
        let c = parse(&v).unwrap();
        assert_eq!(c.score, 0.);
        assert_eq!(identify("Test", vec![c.clone()]), Ok(123));
        assert!(identify("Test", vec![c.clone(), c.clone()]).is_err());
        assert!(identify("Te", vec![c]).is_err());
        v["nsfw"] = json!(true);
        v["images"] = json!({"large":"https://lain.bgm.tv/test.jpg"});
        assert!(parse(&v).unwrap().cover.is_empty());
        v["nsfw"] = Value::Null;
        assert!(parse(&v).is_some());
        v["nsfw"] = json!(false);
        v["type"] = json!(2);
        assert!(parse(&v).is_none());
    }
    #[test]
    fn seven_days() {
        let g = Game {
            updated: 777,
            ..Default::default()
        };
        assert!(!due(&g, WEEK + 776));
        assert!(due(&g, WEEK + 777))
    }
    #[test]
    #[ignore]
    fn automatic_secondary_lookup() {
        let c = client().unwrap();
        let g = Game {
            title: "planetarian ~Dream of Little Star~".into(),
            ..Default::default()
        };
        let root = std::env::temp_dir().join(format!("Gplay-fallback-{}", now()));
        std::fs::create_dir_all(root.join("Covers")).unwrap();
        let (item, file) = retrieve(&c, &Job { id: 1, subject: 0 }, &g, &root).unwrap();
        assert_eq!(item.id, -34);
        assert!(file.is_some());
    }
    #[test]
    #[ignore]
    fn public_subject() {
        let c = client().unwrap();
        let id = identify("星之梦", search(&c, "星之梦").unwrap()).unwrap();
        let dir = std::env::temp_dir().join(format!("Gplay-cover-{}", now()));
        std::fs::create_dir_all(dir.join("Covers")).unwrap();
        let (x, file) = retrieve(&c, &Job { id: 1, subject: id }, &Game::default(), &dir).unwrap();
        println!("{} {} {} {}", x.id, x.name, x.score, x.summary.len());
        assert!(x.score > 0. && !x.summary.is_empty() && file.is_some())
    }
}
