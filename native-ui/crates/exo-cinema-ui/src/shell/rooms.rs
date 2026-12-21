use super::{LiveStore, live_store};
use crate::catalog::CatalogSort;
use crate::state::AppState;
use cinema_rpc::{CatalogCard, CatalogPage, CinemaRpcClient, RowDef};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub(crate) struct Row {
    pub items: Arc<Vec<CatalogCard>>,
    pub next_skip: Option<i32>,
    pub loading: bool,
    pub failed: bool,
    sort: Option<CatalogSort>,
    revision: u64,
    number: usize,
}

impl Row {
    pub(super) fn refreshed(
        previous: Option<Self>,
        number: usize,
        sort: Option<CatalogSort>,
        mut page: CatalogPage,
    ) -> Self {
        if let Some(mut old) = previous {
            if old.sort != sort {
                old.number = number;
                return old;
            }
            super::refresh::cards(&old.items, &mut page.items);
            if old.items.len() > 60 && page.next_skip.is_some() {
                page.items.extend_from_slice(&old.items[60..]);
                page.next_skip = old.next_skip;
            }
        }
        Self {
            items: Arc::new(page.items),
            number,
            sort,
            next_skip: page.next_skip,
            ..Default::default()
        }
    }

    fn start(&mut self, sort: Option<CatalogSort>, skip: i32) -> u64 {
        if skip == 0 {
            self.items = Arc::default();
            self.next_skip = None;
        }
        self.sort = sort;
        self.revision = self.revision.wrapping_add(1);
        self.loading = true;
        self.failed = false;
        self.revision
    }

    fn finish(&mut self, revision: u64, result: Result<CatalogPage, String>) -> bool {
        if self.revision != revision || !self.loading {
            return false;
        }
        self.loading = false;
        match result {
            Ok(page) => {
                Arc::make_mut(&mut self.items).extend(page.items);
                self.next_skip = page.next_skip;
            }
            Err(_) => self.failed = true,
        }
        true
    }
}

pub(super) struct Request {
    kind: String,
    id: String,
    number: usize,
    sort: Option<CatalogSort>,
    skip: i32,
    generation: u64,
    revision: u64,
    bootstrap: bool,
}

impl LiveStore {
    pub(super) fn start_rows(
        &mut self,
        rows: Vec<RowDef>,
        [movies, shows]: [CatalogSort; 2],
    ) -> Vec<Request> {
        self.library_pending_rows = rows.len();
        self.library_loading = !rows.is_empty();
        let requests = rows
            .iter()
            .enumerate()
            .map(|(index, r)| {
                let sort = r
                    .room
                    .then_some(if r.kind == "series" { shows } else { movies });
                let row = self
                    .catalogs
                    .entry(r.kind.clone())
                    .or_default()
                    .entry(r.id.clone())
                    .or_default();
                row.number = index + 1;
                Request {
                    kind: r.kind.clone(),
                    id: r.id.clone(),
                    number: row.number,
                    sort,
                    skip: 0,
                    generation: self.library_load_generation,
                    revision: row.start(sort, 0),
                    bootstrap: true,
                }
            })
            .collect();
        self.rows = Some(Arc::new(rows));
        self.generation = self.generation.wrapping_add(1);
        requests
    }

    pub(super) fn finish_page(&mut self, request: &Request, result: Result<CatalogPage, String>) {
        if self.library_load_generation != request.generation {
            return;
        }
        if request.bootstrap {
            self.finish_library_row(request.generation);
        }
        let Some(row) = self
            .catalogs
            .get_mut(&request.kind)
            .and_then(|rows| rows.get_mut(&request.id))
        else {
            return;
        };
        let error = result.as_ref().err().cloned();
        if row.finish(request.revision, result) {
            if request.bootstrap
                && let Some(error) = error
            {
                self.record_library_error(request.generation, error);
            }
            self.generation = self.generation.wrapping_add(1);
        }
    }
}

impl Request {
    fn complete(&self, result: Result<CatalogPage, String>, waker: &Option<rune::Waker>) {
        if let Ok(mut g) = live_store().lock() {
            g.finish_page(self, result);
        }
        super::snapshot::save(self.generation);
        if let Some(w) = waker {
            w();
        }
    }

    pub(super) fn fetch(self, client: &CinemaRpcClient, waker: &Option<rune::Waker>) {
        let rpc = client.clone();
        let wake = waker.clone();
        let started = Instant::now();
        let request = Arc::new(self);
        let task = Arc::clone(&request);
        let spawned = crate::rpc_pool::spawn(move || {
            let result = rpc.jf_catalog(
                &task.kind,
                &task.id,
                task.sort.map(CatalogSort::key),
                task.skip,
                task.number,
                Duration::from_secs(12),
            );
            task.complete(result.map_err(|err| err.to_string()), &wake);
        });
        if !spawned {
            client.library_mark("catalog-start", Some(request.number), started.elapsed());
            request.complete(Err("Could not start the library load.".into()), waker);
        }
    }
}

pub(crate) fn room(
    state: &AppState,
    kind: &str,
    id: &str,
    sort: CatalogSort,
    more: bool,
) -> Option<Row> {
    let client = state.rpc.as_ref()?;
    let mut store = live_store().lock().ok()?;
    let generation = store.library_load_generation;
    let row = store.catalogs.get_mut(kind)?.get_mut(id)?;
    let skip = if !more && row.sort != Some(sort) {
        0
    } else if more
        && row.sort == Some(sort)
        && !row.loading
        && let Some(skip) = row.next_skip
    {
        skip
    } else {
        return Some(row.clone());
    };
    let request = Request {
        kind: kind.into(),
        id: id.into(),
        number: row.number,
        sort: Some(sort),
        skip,
        generation,
        revision: row.start(Some(sort), skip),
        bootstrap: false,
    };
    let snapshot = row.clone();
    drop(store);
    request.fetch(client, &state.waker);
    Some(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> Result<CatalogPage, String> {
        Ok(CatalogPage {
            items: vec![CatalogCard {
                name: name.into(),
                ..Default::default()
            }],
            next_skip: Some(60),
        })
    }

    #[test]
    fn stale_pages_cannot_join_a_new_sort_even_after_switching_back() {
        let mut row = Row::default();
        let recent = row.start(Some(CatalogSort::Recent), 0);
        assert!(row.finish(recent, page("New")));
        let old_more = row.start(Some(CatalogSort::Recent), 60);
        let rating = row.start(Some(CatalogSort::Rating), 0);
        assert!(row.items.is_empty() && row.next_skip.is_none());
        let fresh = row.start(Some(CatalogSort::Recent), 0);
        assert!(!row.finish(rating, page("Rated")));
        assert!(!row.finish(old_more, page("Old")));
        assert!(row.loading);
        assert!(row.finish(fresh, page("Newest")));
        let more = row.start(Some(CatalogSort::Recent), 60);
        assert!(row.finish(more, page("Older")));
        assert_eq!(
            row.items
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            ["Newest", "Older"]
        );
    }
}
