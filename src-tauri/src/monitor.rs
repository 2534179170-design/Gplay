use crate::store::*;
use std::{
    collections::{HashMap, HashSet},
    mem::{size_of, zeroed},
    sync::Mutex,
    time::Duration,
};
use tauri::Manager;
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, SystemInformation::GetTickCount64, Threading::*},
};
#[link(name = "kernel32")]
extern "system" {
    fn QueryUnbiasedInterruptTime(t: *mut u64) -> i32;
}
pub fn sleep_clock() -> i64 {
    unsafe {
        let mut active = 0;
        if QueryUnbiasedInterruptTime(&mut active) == 0 {
            return 0;
        }
        GetTickCount64() as i64 - (active / 10000) as i64
    }
}
fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn running(targets: &HashMap<String, i64>) -> Res<(Vec<(i64, u32, i64)>, bool)> {
    let names: HashSet<_> = targets
        .keys()
        .filter_map(|s| s.rsplit('\\').next())
        .collect();
    let mut out = vec![];
    let mut blocked = false;
    if !names.is_empty() {
        // Only query full paths for processes with the same executable name as a library entry.
        unsafe {
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if h == INVALID_HANDLE_VALUE {
                return Err("暂时无法检查游戏运行状态。".into());
            }
            let snap = Handle(h);
            let mut e: PROCESSENTRY32W = zeroed();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap.0, &mut e);
            while more != 0 {
                let pid = e.th32ProcessID;
                if names.contains(text(&e.szExeFile).to_lowercase().as_str()) {
                    let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if !raw.is_null() {
                        let p = Handle(raw);
                        let mut path = vec![0u16; 32768];
                        let mut len = path.len() as u32;
                        let mut c: FILETIME = zeroed();
                        let mut x = zeroed();
                        let mut k = zeroed();
                        let mut u = zeroed();
                        if QueryFullProcessImageNameW(p.0, 0, path.as_mut_ptr(), &mut len) != 0
                            && GetProcessTimes(p.0, &mut c, &mut x, &mut k, &mut u) != 0
                        {
                            if let Some(&id) = targets.get(&key(&text(&path[..len as usize]))) {
                                let ms = (((c.dwHighDateTime as u64) << 32)
                                    | c.dwLowDateTime as u64)
                                    / 10000;
                                out.push((id, pid, ms as i64 - 11644473600000))
                            }
                        } else {
                            blocked = true
                        }
                    } else {
                        blocked = true
                    }
                }
                more = Process32NextW(snap.0, &mut e);
            }
        }
    }
    Ok((out, blocked))
}

pub fn tick(db: &mut Db) -> Res<()> {
    let games = db.games()?;
    let targets = games.iter().map(|g| (key(&g.target), g.id)).collect();
    let (found, blocked) = running(&targets)?;
    let t = now();
    let mut live = HashSet::new();
    for (id, pid, start) in found {
        if start <= 0 || start > t {
            continue;
        }
        db.record(id, pid, start, t)?;
        live.insert(id);
        if !db.live.contains(&id) {
            let mut g = db.get(id)?;
            if g.status == 0 {
                g.status = 1;
                db.save(&g)?
            }
        }
    }
    db.live = live;
    db.warning = if blocked {
        "有同名程序无法读取完整路径，暂未计时。".into()
    } else {
        String::new()
    };
    Ok(())
}
pub fn watch(app: tauri::AppHandle) {
    let mut last = sleep_clock();
    loop {
        let s = sleep_clock();
        let delta = s - last;
        last = s;
        {
            let state = app.state::<Mutex<Db>>();
            let Ok(mut db) = state.lock() else { return };
            if delta > 1500 {
                let t = now();
                if let Err(e) = db.pause(t - delta, t) {
                    db.warning = e
                }
            }
            if let Err(e) = tick(&mut db) {
                db.warning = e
            }
        }
        std::thread::sleep(Duration::from_millis(1500))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_process_is_identified() {
        let p = std::env::current_exe().unwrap();
        let (lst, _) = running(&HashMap::from([(key(&p.to_string_lossy()), 4)])).unwrap();
        assert!(lst.iter().any(|&(id, pid, t)| id == 4
            && pid == std::process::id()
            && t <= now()
            && now() - t < 120000));
    }
}
