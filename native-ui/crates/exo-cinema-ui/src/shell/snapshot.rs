use super::{LiveStore, current_unix_ms, live_store, rooms::Row};
use crate::catalog::CatalogSort;
use cinema_rpc::{CatalogCard, CatalogPage, CinemaRpcClient, JellyfinAccount, RowDef, WatchData};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SCHEMA: u32 = 1;
const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(super) struct Page {
    pub row: RowDef,
    pub items: Vec<CatalogCard>,
    pub next_skip: Option<i32>,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    schema: u32,
    server_id: String,
    user_id: String,
    saved_ms: i64,
    pages: Vec<Page>,
    watch: WatchData,
}

fn path() -> Option<PathBuf> {
    Some(crate::window_placement::data_dir()?.join("cache/library.json"))
}

pub(super) fn forget() {
    if let Some(path) = path() {
        let _ = fs::remove_file(path);
    }
}

pub(super) fn identity(a: &JellyfinAccount) -> Option<(&str, &str)> {
    (!a.server_id.is_empty() && !a.user_id.is_empty() && !a.server.is_empty() && !a.expired)
        .then_some((&a.server_id, &a.user_id))
}

fn art(value: &mut Option<String>, server: &str, restoring: bool) {
    let Some(raw) = value.take() else { return };
    let Some(reference) = (if restoring {
        Some(raw.as_str())
    } else {
        raw.strip_prefix(server)
    }) else {
        return;
    };
    let Some((path, query)) = reference
        .strip_prefix("/Items/")
        .and_then(|s| s.split_once("?tag="))
    else {
        return;
    };
    let Some((id, kind)) = path.split_once("/Images/") else {
        return;
    };
    let tag = query.split('&').next().unwrap_or_default();
    let safe = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.%~".contains(&b))
    };
    if !safe(id) || !safe(tag) || !matches!(kind, "Primary" | "Backdrop" | "Logo") {
        return;
    }
    let prefix = if restoring { server } else { "" };
    *value = Some(format!(
        "{prefix}/Items/{id}/Images/{kind}?tag={tag}&maxWidth=1920"
    ));
}

impl Snapshot {
    fn map_art(&mut self, account: &JellyfinAccount, restoring: bool) {
        let server = account.server.trim_end_matches('/');
        for card in self.pages.iter_mut().flat_map(|p| &mut p.items) {
            for slot in [&mut card.poster, &mut card.background, &mut card.logo] {
                art(slot, server, restoring);
            }
        }
        let w = &mut self.watch;
        for entry in [
            &mut w.continue_watching,
            &mut w.next_up,
            &mut w.watchlist,
            &mut w.airing,
            &mut w.history,
        ]
        .into_iter()
        .flatten()
        {
            for slot in [
                &mut entry.poster,
                &mut entry.background,
                &mut entry.logo,
                &mut entry.thumbnail,
            ] {
                art(slot, server, restoring);
            }
        }
    }

    fn encode(mut self, account: &JellyfinAccount) -> Option<Vec<u8>> {
        self.map_art(account, false);
        for p in &mut self.pages {
            p.items.truncate(if p.row.room { 60 } else { 24 });
        }
        self.watch.watchlist.truncate(200);
        self.watch.history.truncate(300);
        loop {
            let bytes = serde_json::to_vec(&self).ok()?;
            if bytes.len() < LIMIT {
                let suspicious = |text: &str| {
                    text.contains(&account.server)
                        || (!account.host.is_empty() && text.contains(&account.host))
                        || text.contains("://")
                        || text.contains("api_key=")
                        || text.contains("access_token=")
                };
                if !suspicious(std::str::from_utf8(&bytes).ok()?) {
                    return Some(bytes);
                }
                fn redact(value: &mut serde_json::Value, suspicious: &impl Fn(&str) -> bool) {
                    use serde_json::Value;
                    match value {
                        Value::String(s) if suspicious(s) => s.clear(),
                        Value::Array(items) => items.iter_mut().for_each(|i| redact(i, suspicious)),
                        Value::Object(fields) => {
                            fields.values_mut().for_each(|i| redact(i, suspicious))
                        }
                        _ => {}
                    }
                }
                let mut safe: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
                redact(&mut safe, &suspicious);
                return serde_json::to_vec(&safe).ok();
            }
            let mut trimmed = false;
            for p in &mut self.pages {
                for c in &mut p.items {
                    trimmed |= c.description.take().is_some();
                }
            }
            if !trimmed {
                let w = &mut self.watch;
                for part in [
                    &mut w.continue_watching,
                    &mut w.next_up,
                    &mut w.watchlist,
                    &mut w.airing,
                    &mut w.history,
                ] {
                    trimmed |= part.len() > 1;
                    part.truncate(part.len().div_ceil(2));
                }
                for page in &mut self.pages {
                    trimmed |= page.items.len() > 1;
                    page.items.truncate(page.items.len().div_ceil(2));
                    if page.row.room {
                        page.next_skip = Some(page.items.len() as i32);
                    }
                }
                if !trimmed {
                    return None;
                }
            }
        }
    }

    fn decode(bytes: &[u8], account: &JellyfinAccount) -> Result<Self, &'static str> {
        let mut snapshot: Self = serde_json::from_slice(bytes).map_err(|e| {
            if e.is_eof() {
                "snapshot-truncated"
            } else {
                "snapshot-corrupt"
            }
        })?;
        if snapshot.schema != SCHEMA {
            return Err("snapshot-schema");
        }
        if identity(account) != Some((&snapshot.server_id, &snapshot.user_id)) {
            return Err("snapshot-owner");
        }
        if snapshot.saved_ms <= 0
            || snapshot.watch.late
            || snapshot.pages.iter().any(|p| {
                p.row.id.is_empty()
                    || p.row.kind.is_empty()
                    || p.items.iter().any(|c| c.id.is_empty())
            })
        {
            return Err("snapshot-corrupt");
        }
        snapshot.map_art(account, true);
        Ok(snapshot)
    }
}

pub(crate) fn restore(client: &CinemaRpcClient) {
    let Some(path) = path() else { return };
    let Ok(file) = File::open(path) else { return };
    let account = match client.saved_account(Duration::from_secs(2)) {
        Ok(Some(a)) if identity(&a).is_some() => a,
        Ok(_) => {
            forget();
            return;
        }
        Err(_) => return,
    };
    let started = Instant::now();
    let mut bytes = Vec::new();
    if file.take(LIMIT as u64).read_to_end(&mut bytes).is_err() {
        return;
    }
    let decoded = if bytes.len() >= LIMIT {
        Err("snapshot-oversize")
    } else {
        Snapshot::decode(&bytes, &account)
    };
    match decoded {
        Ok(snapshot) => {
            if let Ok(mut g) = live_store().lock()
                && !g.initialized
            {
                g.jellyfin = Some(Some(account));
                g.install_pages(snapshot.pages, snapshot.watch, [CatalogSort::Recent; 2]);
                g.from_snapshot = true;
            }
            #[cfg(test)]
            println!("snapshot_read_us={}", started.elapsed().as_micros());
            client.library_mark("snapshot-read", None, started.elapsed());
        }
        Err(kind) => {
            forget();
            let _ = client.send_mark(kind);
        }
    }
}

impl LiveStore {
    pub(super) fn install_pages(
        &mut self,
        pages: Vec<Page>,
        watch: WatchData,
        sorts: [CatalogSort; 2],
    ) {
        let mut old = std::mem::take(&mut self.catalogs);
        let mut rows = Vec::with_capacity(pages.len());
        for Page {
            row,
            items,
            next_skip,
        } in pages
        {
            let sort = row.room.then_some(sorts[usize::from(row.kind == "series")]);
            let previous = old.get_mut(&row.kind).and_then(|m| m.remove(&row.id));
            let page = CatalogPage { items, next_skip };
            let ready = Row::refreshed(previous, rows.len() + 1, sort, page);
            self.catalogs
                .entry(row.kind.clone())
                .or_default()
                .insert(row.id.clone(), ready);
            rows.push(row);
        }
        self.rows = Some(Arc::new(rows));
        self.watch = Some(Arc::new(watch));
        self.generation = self.generation.wrapping_add(1);
    }
}

pub(super) fn save(generation: u64) {
    let Some(path) = path() else { return };
    let (account, pages, watch) = {
        let Ok(mut g) = live_store().lock() else {
            return;
        };
        if g.library_load_generation != generation
            || g.library_loading
            || g.from_snapshot
            || g.library_error.is_some()
            || g.saved
        {
            return;
        }
        let Some(Some(account)) = g.jellyfin.clone() else {
            return;
        };
        if identity(&account).is_none() {
            return;
        }
        let Some(watch) = g.watch.clone().filter(|w| !w.late) else {
            return;
        };
        let Some(rows) = &g.rows else { return };
        let mut pages = Vec::new();
        for row in rows.iter() {
            let Some(room) = g.catalogs.get(&row.kind).and_then(|m| m.get(&row.id)) else {
                return;
            };
            if room.loading || room.failed {
                return;
            }
            pages.push((row.clone(), room.items.clone(), room.next_skip));
        }
        g.saved = true;
        (account, pages, watch)
    };
    let snapshot = Snapshot {
        schema: SCHEMA,
        saved_ms: current_unix_ms(),
        server_id: account.server_id.clone(),
        user_id: account.user_id.clone(),
        pages: pages
            .into_iter()
            .map(|(row, items, next_skip)| Page {
                row,
                items: items.iter().take(60).cloned().collect(),
                next_skip: if items.len() > 60 {
                    Some(60)
                } else {
                    next_skip
                },
            })
            .collect(),
        watch: watch.as_ref().clone(),
    };
    let Some(bytes) = snapshot.encode(&account) else {
        return;
    };
    let temp = path.with_extension(format!("{}.{}.tmp", std::process::id(), generation));
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = File::create_new(&temp)?;
        file.write_all(&bytes)?;
        drop(file);
        let should_commit = live_store()
            .lock()
            .is_ok_and(|g| g.library_load_generation == generation && g.saved);
        if should_commit {
            fs::rename(&temp, &path)?;
        }
        Ok(())
    };
    let _ = write();
    let _ = fs::remove_file(temp);
}
