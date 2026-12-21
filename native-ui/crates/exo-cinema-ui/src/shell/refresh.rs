use super::{
    LiveStore, live_store,
    snapshot::{self, Page},
};
use crate::catalog::CatalogSort;
use cinema_rpc::{CatalogCard, CinemaRpcClient, JellyfinAccount, WatchData, WatchEntry};
use std::time::Duration;

pub(super) const BACKOFF: [u64; 3] = [1500, 3000, 6000];

fn stable<T>(old: &[T], new: &mut [T], id: impl Fn(&T) -> &str, keep: impl Fn(&T, &mut T)) {
    let mut placed = vec![false; new.len()];
    for (i, before) in old.iter().take(new.len()).enumerate() {
        if let Some(j) = new
            .iter()
            .enumerate()
            .position(|(j, after)| !placed[j] && id(before) == id(after))
        {
            new.swap(i, j);
            placed[i] = true;
            keep(before, &mut new[i]);
        }
    }
}

pub(super) fn cards(old: &[CatalogCard], new: &mut [CatalogCard]) {
    stable(
        old,
        new,
        |c| &c.id,
        |before, after| {
            if after.poster.is_none() {
                after.poster.clone_from(&before.poster);
            }
            if after.background.is_none() {
                after.background.clone_from(&before.background);
            }
            if after.logo.is_none() {
                after.logo.clone_from(&before.logo);
            }
        },
    );
}

fn entries(old: &[WatchEntry], new: &mut [WatchEntry]) {
    stable(
        old,
        new,
        |e| {
            if e.pid.is_empty() {
                e.id.as_deref().unwrap_or("")
            } else {
                &e.pid
            }
        },
        |before, after| {
            if after.poster.is_none() {
                after.poster.clone_from(&before.poster);
            }
            if after.background.is_none() {
                after.background.clone_from(&before.background);
            }
            if after.logo.is_none() {
                after.logo.clone_from(&before.logo);
            }
            if after.thumbnail.is_none() {
                after.thumbnail.clone_from(&before.thumbnail);
            }
        },
    );
}

impl LiveStore {
    pub(super) fn publish(
        &mut self,
        generation: u64,
        mut pages: Vec<Page>,
        mut watch: WatchData,
        sorts: [CatalogSort; 2],
    ) -> bool {
        if self.library_load_generation != generation || !self.from_snapshot {
            return false;
        }
        if let Some(old) = &self.watch {
            entries(&old.continue_watching, &mut watch.continue_watching);
            entries(&old.next_up, &mut watch.next_up);
            entries(&old.airing, &mut watch.airing);
            entries(&old.watchlist, &mut watch.watchlist);
            entries(&old.history, &mut watch.history);
        }
        if let Some(old) = &self.rows {
            for (i, row) in old.iter().take(pages.len()).enumerate() {
                if let Some(j) = pages
                    .iter()
                    .position(|p| p.row.kind == row.kind && p.row.id == row.id)
                {
                    pages.swap(i, j);
                }
            }
        }
        self.install_pages(pages, watch, sorts);
        self.from_snapshot = false;
        self.library_loading = false;
        true
    }

    pub(super) fn reset_library(&mut self, account: Option<JellyfinAccount>) {
        self.library_load_generation = self.library_load_generation.wrapping_add(1);
        self.generation = self.generation.wrapping_add(1);
        self.jellyfin = Some(account);
        self.initialized = self.jellyfin == Some(None);
        self.from_snapshot = false;
        self.library_loading = false;
        self.library_pending_rows = 0;
        self.library_error = None;
        self.rows = None;
        self.catalogs.clear();
        self.watch = None;
        self.hero_id = None;
        self.detail = None;
        self.begin_search("");
        self.saved = false;
    }
}

fn current(generation: u64) -> bool {
    live_store()
        .lock()
        .is_ok_and(|g| g.library_load_generation == generation)
}

fn read(
    client: &CinemaRpcClient,
    generation: u64,
    sorts: [CatalogSort; 2],
) -> Option<(Vec<Page>, WatchData)> {
    let account = client.jf_account(Duration::from_secs(8)).ok()?;
    {
        let mut store = live_store().lock().ok()?;
        if store.library_load_generation != generation {
            return None;
        }
        if account.as_ref().and_then(snapshot::identity)
            != store
                .jellyfin
                .as_ref()?
                .as_ref()
                .and_then(snapshot::identity)
        {
            store.reset_library(account.filter(|a| !a.expired));
            drop(store);
            snapshot::forget();
            return None;
        }
        let offline = account.as_ref()?.offline;
        store.jellyfin = Some(account);
        if offline {
            return None;
        }
    }
    let (watch_res, rows_res) = std::thread::scope(|scope| {
        let watch_job = scope.spawn(|| client.jf_watch(Duration::from_secs(10)));
        let rows_res = client.jf_rows(Duration::from_secs(30));
        (watch_job.join().ok(), rows_res)
    });
    let mut watch = watch_res?.ok()?;
    if !current(generation) {
        return None;
    }
    let rows = rows_res.ok()?;
    if !current(generation) {
        return None;
    }
    let pages = std::thread::scope(|scope| {
        let requests: Vec<_> = rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                std::thread::Builder::new()
                    .name("cinema-refresh-row".into())
                    .spawn_scoped(scope, move || {
                        if !current(generation) {
                            return None;
                        }
                        let sort = row
                            .room
                            .then_some(sorts[usize::from(row.kind == "series")].key());
                        let page = client
                            .jf_catalog(&row.kind, &row.id, sort, 0, i + 1, Duration::from_secs(12))
                            .ok()?;
                        Some(Page {
                            row,
                            items: page.items,
                            next_skip: page.next_skip,
                        })
                    })
            })
            .collect();
        requests
            .into_iter()
            .map(|job| job.ok()?.join().ok()?)
            .collect::<Option<Vec<_>>>()
    })?;
    for delay in BACKOFF {
        if !watch.late {
            break;
        }
        std::thread::sleep(Duration::from_millis(delay));
        if !current(generation) {
            return None;
        }
        watch = client.jf_watch(Duration::from_secs(10)).ok()?;
    }
    (!watch.late).then_some((pages, watch))
}

pub(super) fn run(
    generation: u64,
    client: &CinemaRpcClient,
    sorts: [CatalogSort; 2],
    waker: &Option<rune::Waker>,
) {
    let wake = || {
        if let Some(w) = waker {
            w();
        }
    };
    for delay in std::iter::once(0).chain(BACKOFF) {
        if delay != 0 {
            std::thread::sleep(Duration::from_millis(delay));
        }
        if !current(generation) {
            return;
        }
        if let Some((pages, watch)) = read(client, generation, sorts) {
            if live_store()
                .lock()
                .is_ok_and(|mut g| g.publish(generation, pages, watch, sorts))
            {
                wake();
                snapshot::save(generation);
            }
            return;
        }
        if let Ok(mut g) = live_store().lock() {
            if g.library_load_generation != generation {
                drop(g);
                wake();
                return;
            }
            if let Some(Some(account)) = g.jellyfin.as_mut() {
                account.offline = true;
            }
            g.library_loading = false;
            g.generation = g.generation.wrapping_add(1);
        }
        wake();
    }
}
