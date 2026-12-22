use crate::{bangumi::Choice, store::Res};
use reqwest::blocking::Client;
use serde_json::{json, Value};

fn plain(text: &str) -> String {
    let mut output = String::new();
    let mut tag = false;
    for ch in text.chars() {
        match ch {
            '[' => tag = true,
            ']' if tag => tag = false,
            _ if !tag => output.push(ch),
            _ => {}
        }
    }
    output.trim().to_owned()
}

fn parse(v: &Value) -> Option<Choice> {
    let id = v["id"].as_str()?.strip_prefix('v')?.parse::<i64>().ok()?;
    if id <= 0 {
        return None;
    }
    let titles = v["titles"].as_array()?;
    let localized = |lang: &str| {
        titles
            .iter()
            .find(|t| t["lang"] == lang)
            .and_then(|t| t["title"].as_str())
    };
    let title = v["title"].as_str()?;
    let name = localized("zh-Hans")
        .or_else(|| localized("zh-Hant"))
        .unwrap_or(title);
    let original = titles
        .iter()
        .find(|t| t["main"] == true)
        .and_then(|t| t["title"].as_str())
        .unwrap_or(title);
    let mut names = vec![title.to_owned()];
    for t in titles {
        if matches!(
            t["lang"].as_str(),
            Some("ja" | "en" | "zh-Hans" | "zh-Hant")
        ) {
            if let Some(s) = t["title"].as_str() {
                names.push(s.to_owned())
            }
        }
    }
    let pic = &v["image"];
    let cover = if pic["sexual"].as_f64() == Some(0.) && pic["violence"].as_f64() == Some(0.) {
        pic["url"]
            .as_str()
            .filter(|u| u.starts_with("https://t.vndb.org/cv/"))
            .unwrap_or("")
    } else {
        ""
    };
    Some(Choice {
        id: -id,
        name: name.into(),
        original: original.into(),
        names,
        cover: cover.into(),
        date: v["released"].as_str().unwrap_or_default().into(),
        score: v["rating"]
            .as_f64()
            .filter(|x| (0.0..=100.0).contains(x))
            .unwrap_or_default()
            / 10.,
        summary: plain(v["description"].as_str().unwrap_or_default()),
    })
}

// Both name lookup and subsequent ID refreshes use the same eligibility rules.
fn query(c: &Client, selector: Value) -> Res<Vec<Choice>> {
    let req = json!({
      "filters":selector,
      "fields":"title,titles.title,titles.lang,titles.main,released,rating,description,image.url,image.sexual,image.violence",
      "results":16
    });
    let response = c
        .post("https://api.vndb.org/kana/vn")
        .json(&req)
        .send()
        .map_err(|_| "暂时连不上视觉小说数据库，已保留本地资料。")?;
    if response.status().as_u16() == 429 {
        return Err("视觉小说数据库请求过多，请稍后重试。".into());
    }
    let data: Value = response
        .error_for_status()
        .and_then(|r| r.json())
        .map_err(|_| "视觉小说数据库暂时不可用。")?;
    Ok(data["results"]
        .as_array()
        .ok_or("未能读取视觉小说数据库资料。")?
        .iter()
        .filter_map(parse)
        .collect())
}
pub fn search(c: &Client, title: &str) -> Res<Vec<Choice>> {
    let title = crate::bangumi::keyword(title)?;
    query(c, json!(["search", "=", title]))
}
pub fn by_id(c: &Client, id: i64) -> Res<Choice> {
    let key = format!("v{}", id.unsigned_abs());
    query(c, json!(["id", "=", key]))?
        .into_iter()
        .find(|x| x.id == id)
        .ok_or("没有适用的作品资料。".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        let mut v = json!({"id":"v34","title":"Sample","titles":[{"lang":"zh-Hans","title":"样本"},{"lang":"ja","main":true,"title":"サンプル"}],"rating":78.4,"image":{"url":"https://t.vndb.org/cv/test.jpg","sexual":0,"violence":0}});
        let x = parse(&v).unwrap();
        assert_eq!(x.id, -34);
        assert_eq!(x.name, "样本");
        assert_eq!(x.original, "サンプル");
        assert!((x.score - 7.84).abs() < 0.001);
        assert!(!x.cover.is_empty());
        v["image"]["sexual"] = Value::Null;
        assert!(parse(&v).unwrap().cover.is_empty());
    }
    #[test]
    #[ignore]
    fn all_ratings_lookup() {
        let c = crate::bangumi::client().unwrap();
        let items = search(&c, "Fate/stay night").unwrap();
        assert!(items.iter().any(|x| x.id == -11));
        assert_eq!(by_id(&c, -11).unwrap().id, -11);
    }
    #[test]
    #[ignore]
    fn public_lookup() {
        let c = crate::bangumi::client().unwrap();
        let items = search(&c, "planetarian").unwrap();
        let x = items.iter().find(|x| x.id == -34).unwrap();
        let again = by_id(&c, x.id).unwrap();
        assert!(
            again.score > 0.
                && !again.date.is_empty()
                && !again.summary.is_empty()
                && !again.cover.is_empty()
        );
    }
}
