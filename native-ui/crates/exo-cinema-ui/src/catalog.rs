use crate::shared_layout::{
    GRID_GAP_X, GRID_GAP_Y, content_w, page_head, page_shell, poster_w, wrap_grid,
};
use crate::shared_shelf::{catalog_poster, poster_tile_h, skeleton_poster_tile};
use crate::shell::{
    effective_catalog, effective_library_state, effective_rows, retry_live_library,
};
use crate::state::{AppState, Route};
use cinema_rpc::CatalogCard;
use exo_kit::{
    Btn, CONTROL_GAP, Chip, EmptyState, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, SPACE_8, SPACE_24,
    SPACE_32, SelectMenuSpec, SelectOption, SelectTrigger, fg_secondary, select_menu_layers,
    select_trigger, type_control,
};
use rune::{Align, Cx, El, col, el, row, text};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CatalogSort {
    Recent,
    TitleAz,
    Rating,
    Year,
}

impl CatalogSort {
    const ALL: [Self; 4] = [Self::Recent, Self::TitleAz, Self::Rating, Self::Year];

    fn label(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::TitleAz => "A–Z",
            Self::Rating => "Rating",
            Self::Year => "Year",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::TitleAz => "az",
            Self::Rating => "rating",
            Self::Year => "year",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|opt| opt.key() == key)
    }
}

const CATALOG_VISIBLE_PAGE: usize = 96;

#[derive(Clone, Debug)]
struct CatalogViewPrefs {
    movies_sort: CatalogSort,
    shows_sort: CatalogSort,
    movies_genre: Option<String>,
    shows_genre: Option<String>,
    movies_room_idx: usize,
    shows_room_idx: usize,
    movies_visible_limit: usize,
    shows_visible_limit: usize,
}

impl Default for CatalogViewPrefs {
    fn default() -> Self {
        Self {
            movies_sort: CatalogSort::Recent,
            shows_sort: CatalogSort::Recent,
            movies_genre: None,
            shows_genre: None,
            movies_room_idx: 0,
            shows_room_idx: 0,
            movies_visible_limit: CATALOG_VISIBLE_PAGE,
            shows_visible_limit: CATALOG_VISIBLE_PAGE,
        }
    }
}

impl CatalogViewPrefs {
    fn visible_limit(&self, is_movies: bool) -> usize {
        if is_movies {
            self.movies_visible_limit
        } else {
            self.shows_visible_limit
        }
    }

    fn visible_limit_mut(&mut self, is_movies: bool) -> &mut usize {
        if is_movies {
            &mut self.movies_visible_limit
        } else {
            &mut self.shows_visible_limit
        }
    }

    fn show_more(&mut self, is_movies: bool) {
        let limit = self.visible_limit_mut(is_movies);
        *limit = limit.saturating_add(CATALOG_VISIBLE_PAGE);
    }

    fn reset_visible_limit(&mut self, is_movies: bool) {
        *self.visible_limit_mut(is_movies) = CATALOG_VISIBLE_PAGE;
    }

    fn set_sort(&mut self, is_movies: bool, sort: CatalogSort) {
        if is_movies {
            self.movies_sort = sort;
        } else {
            self.shows_sort = sort;
        }
        self.reset_visible_limit(is_movies);
    }
}

fn catalog_visible_count(total: usize, visible_limit: usize) -> usize {
    total.min(visible_limit)
}

#[derive(Clone)]
struct CatalogViewCache {
    source_ptr: usize,
    source_len: usize,
    generation: u64,
    catalog_id: String,
    kind: &'static str,
    sort: CatalogSort,
    genre: Option<String>,
    items: Arc<Vec<CatalogCard>>,
    genres: Arc<Vec<String>>,
}

thread_local! {
    static CATALOG_PREFS: RefCell<CatalogViewPrefs> = RefCell::new(CatalogViewPrefs::default());
    static CATALOG_VIEW_CACHE: RefCell<[Option<CatalogViewCache>; 2]> = const { RefCell::new([None, None]) };
}

pub(crate) fn room_sorts() -> [CatalogSort; 2] {
    CATALOG_PREFS.with(|cell| {
        let prefs = cell.borrow();
        [prefs.movies_sort, prefs.shows_sort]
    })
}

pub fn movies_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    catalog_view("Movies", "movie", "library/movies", true, state, cx)
}

pub fn shows_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    catalog_view("Shows", "series", "library/shows", false, state, cx)
}

fn filter_strip(chips: impl IntoIterator<Item = El>) -> El {
    el().min_w(0.0)
        .scroll_x()
        .scroll_edge_fade(SPACE_24)
        .scroll_margin(SPACE_24)
        .child(
            row()
                .role("tablist")
                .focus_group()
                .gap(CONTROL_GAP)
                .padding(FOCUS_RING_WIDTH + FOCUS_RING_OFFSET)
                .center_y()
                .children(chips),
        )
}

fn catalog_view(
    title: &'static str,
    kind: &'static str,
    default_catalog_id: &'static str,
    is_movies: bool,
    state: &AppState,
    _cx: &mut Cx<AppState>,
) -> El {
    let w = state.window_width;
    let h = state.window_height;
    let rows = effective_rows(state);
    let room_rows: Vec<_> = rows
        .iter()
        .filter(|r| r.room && (r.kind == kind || r.id == default_catalog_id))
        .collect();

    let (sort, active_genre, room_idx, visible_limit) = CATALOG_PREFS.with(|cell| {
        let p = cell.borrow();
        if is_movies {
            (
                p.movies_sort,
                p.movies_genre.clone(),
                p.movies_room_idx,
                p.visible_limit(is_movies),
            )
        } else {
            (
                p.shows_sort,
                p.shows_genre.clone(),
                p.shows_room_idx,
                p.visible_limit(is_movies),
            )
        }
    });

    let active_catalog_id = room_rows
        .get(room_idx)
        .or_else(|| room_rows.first())
        .map(|r| r.id.as_str())
        .unwrap_or(default_catalog_id);

    let room = crate::shell::rooms::room(state, kind, active_catalog_id, sort, false);
    let raw_items = if let Some(room) = &room {
        Arc::clone(&room.items)
    } else {
        let items = effective_catalog(state, kind, active_catalog_id);
        if state.rpc.is_none() && items.is_empty() && active_catalog_id != default_catalog_id {
            effective_catalog(state, kind, default_catalog_id)
        } else {
            items
        }
    };
    let generation = if state.rpc.is_some() {
        crate::shell::live_store_generation()
    } else {
        state.library.generation
    };
    let source_ptr = if state.rpc.is_some() {
        Arc::as_ptr(&raw_items) as usize
    } else {
        state
            .library
            .catalogs
            .get(active_catalog_id)
            .map(|v| v.as_ptr() as usize)
            .unwrap_or(0)
    };
    let source_len = raw_items.len();
    let slot = usize::from(!is_movies);
    let cached = CATALOG_VIEW_CACHE.with(|cell| {
        cell.borrow()[slot]
            .as_ref()
            .filter(|cache| {
                cache.source_ptr == source_ptr
                    && cache.source_len == source_len
                    && cache.generation == generation
                    && cache.catalog_id == active_catalog_id
                    && cache.kind == kind
                    && cache.sort == sort
                    && cache.genre == active_genre
            })
            .map(|cache| (Arc::clone(&cache.items), Arc::clone(&cache.genres)))
    });
    let (items, genres) = if let Some(cached) = cached {
        cached
    } else {
        let genres_arc = Arc::new(
            raw_items
                .iter()
                .flat_map(|c| c.genres.iter().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<String>>(),
        );
        let items_arc = if active_genre.is_none() && state.rpc.is_some() {
            Arc::clone(&raw_items)
        } else {
            let mut filtered: Vec<CatalogCard> = if let Some(ref genre) = active_genre {
                raw_items
                    .iter()
                    .filter(|c| c.genres.iter().any(|g| g == genre))
                    .cloned()
                    .collect()
            } else {
                (*raw_items).clone()
            };
            if state.rpc.is_none() {
                sort_cards(&mut filtered, sort);
            }
            Arc::new(filtered)
        };
        CATALOG_VIEW_CACHE.with(|cell| {
            cell.borrow_mut()[slot] = Some(CatalogViewCache {
                source_ptr,
                source_len,
                generation,
                catalog_id: active_catalog_id.to_string(),
                kind,
                sort,
                genre: active_genre.clone(),
                items: Arc::clone(&items_arc),
                genres: Arc::clone(&genres_arc),
            });
        });
        (items_arc, genres_arc)
    };

    let mut filters: Vec<El> = Vec::new();

    if room_rows.len() > 1 {
        let active_room = room_idx.min(room_rows.len() - 1);
        filters.push(
            filter_strip(room_rows.iter().enumerate().map(|(i, r)| {
                Chip::new(
                    format!("cat-room-{kind}-{i}"),
                    r.title.clone(),
                    i == active_room,
                )
                .on_press(move |_: &mut AppState| {
                    crate::shell::evict_art_room(crate::image_cache::ArtRoom::Browse);
                    CATALOG_PREFS.with(|cell| {
                        let mut p = cell.borrow_mut();
                        if is_movies {
                            p.movies_room_idx = i;
                            p.movies_genre = None;
                        } else {
                            p.shows_room_idx = i;
                            p.shows_genre = None;
                        }
                        p.reset_visible_limit(is_movies);
                    });
                })
            }))
            .key(format!("cat-{kind}-rooms")),
        );
    }

    if !genres.is_empty() {
        let mut genre_chips = Vec::with_capacity(genres.len() + 1);
        genre_chips.push(
            Chip::new(
                format!("cat-genre-{kind}-all"),
                "All genres",
                active_genre.is_none(),
            )
            .on_press(move |_: &mut AppState| {
                CATALOG_PREFS.with(|cell| {
                    let mut p = cell.borrow_mut();
                    if is_movies {
                        p.movies_genre = None;
                    } else {
                        p.shows_genre = None;
                    }
                    p.reset_visible_limit(is_movies);
                });
            }),
        );
        for (i, g) in genres.iter().enumerate() {
            let selected = active_genre.as_deref() == Some(g.as_str());
            let g_clone = g.clone();
            genre_chips.push(
                Chip::new(format!("cat-genre-{kind}-{i}"), g.clone(), selected).on_press(
                    move |_: &mut AppState| {
                        CATALOG_PREFS.with(|cell| {
                            let mut p = cell.borrow_mut();
                            if is_movies {
                                p.movies_genre = Some(g_clone.clone());
                            } else {
                                p.shows_genre = Some(g_clone.clone());
                            }
                            p.reset_visible_limit(is_movies);
                        });
                    },
                ),
            );
        }
        filters.push(filter_strip(genre_chips).key(format!("cat-{kind}-genres")));
    }

    let mut blocks: Vec<El> = Vec::new();
    blocks.push(page_head(
        &format!("cat-{kind}"),
        title,
        Some(items.len()),
        Some(catalog_sort_control(state, kind, sort)),
    ));
    if !filters.is_empty() {
        blocks.push(col().w_full().gap(SPACE_8).children(filters));
    }

    let (library_loading, failed) = match &room {
        Some(room) => (room.loading, room.failed),
        None => {
            let (loading, error) = effective_library_state(state);
            (loading, error.is_some())
        }
    };

    if !items.is_empty() {
        crate::shell::content_frame(state);
    }
    if library_loading && items.is_empty() {
        blocks.push(skeleton_grid(w));
    } else if items.is_empty()
        && !library_loading
        && failed
        && room.as_ref().is_none_or(|r| r.next_skip.is_none())
    {
        blocks.push(
            col().w_full().py(SPACE_32).child(
                EmptyState::new(
                    "Library unavailable",
                    "Check your connection and try again.",
                )
                .error(true)
                .action(
                    Btn::primary(format!("cat-retry-{kind}"), "Try again")
                        .on_press(|s: &mut AppState| retry_live_library(s)),
                )
                .build(),
            ),
        );
    } else if items.is_empty() {
        let has_genre_filter = active_genre.is_some();
        let empty = if has_genre_filter {
            EmptyState::new("No titles match", "Try another genre or show all titles.").action(
                Btn::primary(format!("cat-clear-filter-{kind}"), "Show all").on_press(
                    move |_: &mut AppState| {
                        CATALOG_PREFS.with(|cell| {
                            let mut p = cell.borrow_mut();
                            if is_movies {
                                p.movies_genre = None;
                            } else {
                                p.shows_genre = None;
                            }
                            p.reset_visible_limit(is_movies);
                        });
                    },
                ),
            )
        } else {
            EmptyState::new(
                if is_movies {
                    "No movies in your library"
                } else {
                    "No shows in your library"
                },
                "Titles on your Jellyfin server appear here.",
            )
            .action(
                Btn::primary(format!("cat-back-home-{kind}"), "Go home")
                    .on_press(|s: &mut AppState| s.navigate(Route::Home)),
            )
        };
        blocks.push(col().w_full().py(SPACE_32).child(empty.build()));
    } else {
        let (cols, each) =
            crate::shared_layout::fitted_tile(content_w(w), poster_w(w), GRID_GAP_X, 24);
        let visible = catalog_visible_count(items.len(), visible_limit);
        if visible > cols * 3 {
            let row_count = visible.div_ceil(cols);
            let row_h = poster_tile_h(each) + GRID_GAP_Y;
            let items_for_rows = Arc::clone(&items);
            let version = (
                generation,
                active_catalog_id,
                sort.key(),
                active_genre.as_deref(),
                cols,
                each.to_bits(),
                visible,
            );
            blocks.push(
                col()
                    .key(format!("cat-{kind}-grid"))
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        row_count,
                        row_h,
                        move |_: &AppState, r| Cow::Owned(format!("cat-{kind}-row-{r}")),
                        move |s: &AppState, r| {
                            let start = r * cols;
                            let end = (start + cols).min(visible).min(items_for_rows.len());
                            row()
                                .w_full()
                                .h(row_h)
                                .gap(GRID_GAP_X)
                                .items_start()
                                .children((start..end).map(|i| {
                                    catalog_poster(
                                        s,
                                        &items_for_rows[i],
                                        format!("cat-card-{kind}-{i}"),
                                        each,
                                        sort == CatalogSort::Rating,
                                    )
                                }))
                        },
                    )
                    .virtual_rows_version(version),
            );
        } else {
            let cards: Vec<El> = items
                .iter()
                .take(visible)
                .enumerate()
                .map(|(i, card)| {
                    catalog_poster(
                        state,
                        card,
                        format!("cat-card-{kind}-{i}"),
                        each,
                        sort == CatalogSort::Rating,
                    )
                })
                .collect();
            blocks.push(wrap_grid(&format!("cat-{kind}"), cards, GRID_GAP_Y));
        }
    }

    let remaining = items.len().saturating_sub(visible_limit);
    let fetch_more = remaining == 0 && room.as_ref().is_some_and(|r| r.next_skip.is_some());
    if remaining > 0 || fetch_more {
        let id = active_catalog_id.to_owned();
        let label = if remaining > 0 && room.as_ref().is_none_or(|r| r.next_skip.is_none()) {
            format!("Show more ({remaining} remaining)")
        } else if library_loading {
            "Loading…".into()
        } else if room.as_ref().is_some_and(|r| r.failed) {
            "Try again".into()
        } else {
            "Show more".into()
        };
        blocks.push(
            row()
                .key(format!("cat-more-row-{kind}"))
                .w_full()
                .justify_center()
                .child(
                    Btn::quiet(format!("cat-more-{kind}"), label)
                        .disabled(fetch_more && library_loading)
                        .on_press(move |s: &mut AppState| {
                            if fetch_more {
                                crate::shell::rooms::room(s, kind, &id, sort, true);
                            }
                            CATALOG_PREFS.with(|cell| cell.borrow_mut().show_more(is_movies));
                        }),
                ),
        );
    }

    page_shell(&format!("cinema-catalog-{title}"), blocks, w, h)
}

fn catalog_sort_control(state: &AppState, kind: &str, sort: CatalogSort) -> El {
    select_trigger(
        SelectTrigger::new(
            format!("cat-{kind}-sort"),
            format!("Sort, {}", sort.label()),
            sort.label(),
        )
        .leading(Some(
            text("Sort")
                .font(rune::TextStyle {
                    weight: 500.0,
                    ..type_control()
                })
                .color(fg_secondary()),
        ))
        .open(state.catalog_sort_open),
        |s: &mut AppState, _| {
            s.catalog_sort_open = !s.catalog_sort_open;
        },
    )
}

pub fn sort_menu_layers(state: &AppState) -> Vec<El> {
    if !state.catalog_sort_open {
        return Vec::new();
    }
    let (kind, is_movies, sort) = match state.route {
        Route::Movies => (
            "movie",
            true,
            CATALOG_PREFS.with(|cell| cell.borrow().movies_sort),
        ),
        Route::Shows => (
            "series",
            false,
            CATALOG_PREFS.with(|cell| cell.borrow().shows_sort),
        ),
        _ => return Vec::new(),
    };
    select_menu_layers(SelectMenuSpec {
        id: format!("cat-{kind}-sort-menu"),
        trigger_key: format!("cat-{kind}-sort"),
        selected: sort.key().to_string(),
        options: CatalogSort::ALL
            .into_iter()
            .map(|opt| SelectOption::new(opt.key(), opt.label()))
            .collect(),
        width: 240.0,
        align: Align::End,
        gamepad_focus: false,
        on_select: Rc::new(move |s: &mut AppState, val: &str, _| {
            if let Some(opt) = CatalogSort::from_key(val)
                && opt != sort
            {
                CATALOG_PREFS.with(|cell| cell.borrow_mut().set_sort(is_movies, opt));
            }
            s.catalog_sort_open = false;
        }),
        on_dismiss: Rc::new(|s: &mut AppState, _| {
            s.catalog_sort_open = false;
        }),
    })
}

fn skeleton_grid(w: f32) -> El {
    let (cols, each) = crate::shared_layout::fitted_tile(content_w(w), poster_w(w), GRID_GAP_X, 24);
    let tiles: Vec<El> = (0..cols * 2)
        .map(|i| skeleton_poster_tile(format!("cat-skeleton-{i}"), each))
        .collect();
    wrap_grid("cat-skeleton", tiles, GRID_GAP_Y)
}

fn sort_cards(items: &mut [CatalogCard], sort: CatalogSort) {
    match sort {
        CatalogSort::Recent => {}
        CatalogSort::TitleAz => {
            items.sort_by_key(|a| a.name.to_ascii_lowercase());
        }
        CatalogSort::Rating => {
            items.sort_by(|a, b| {
                let ra = parse_rating(a.imdb_rating.as_deref());
                let rb = parse_rating(b.imdb_rating.as_deref());
                rb.total_cmp(&ra).then_with(|| a.name.cmp(&b.name))
            });
        }
        CatalogSort::Year => {
            items.sort_by(|a, b| {
                let ya = parse_year(a.year.as_deref());
                let yb = parse_year(b.year.as_deref());
                yb.cmp(&ya).then_with(|| a.name.cmp(&b.name))
            });
        }
    }
}

fn parse_rating(raw: Option<&str>) -> f32 {
    raw.and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(-1.0)
}

fn parse_year(raw: Option<&str>) -> i32 {
    raw.and_then(|s| s.trim().get(0..4))
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        CATALOG_PREFS, CATALOG_VISIBLE_PAGE, CatalogSort, CatalogViewPrefs, catalog_visible_count,
        parse_rating, parse_year, sort_cards,
    };
    use cinema_rpc::CatalogCard;

    fn card(name: &str, rating: Option<&str>, year: Option<&str>) -> CatalogCard {
        CatalogCard {
            id: name.to_string(),
            name: name.to_string(),
            imdb_rating: rating.map(str::to_string),
            year: year.map(str::to_string),
            ..Default::default()
        }
    }

    fn names(items: &[CatalogCard]) -> Vec<String> {
        items.iter().map(|c| c.name.clone()).collect()
    }

    #[test]
    fn sorts_put_missing_ratings_and_years_last() {
        let mut items = vec![
            card("No score", None, None),
            card("Seven", Some("7.1"), Some("1999")),
            card("Nine", Some("9.0"), Some("2010")),
        ];
        sort_cards(&mut items, CatalogSort::Rating);
        assert_eq!(names(&items), ["Nine", "Seven", "No score"]);

        sort_cards(&mut items, CatalogSort::Year);
        assert_eq!(names(&items), ["Nine", "Seven", "No score"]);

        sort_cards(&mut items, CatalogSort::TitleAz);
        assert_eq!(names(&items), ["Nine", "No score", "Seven"]);
    }

    #[test]
    fn title_sort_ignores_case_and_rating_sort_is_stable_on_ties() {
        let mut items = vec![
            card("beta", Some("8.0"), None),
            card("Alpha", Some("8.0"), None),
            card("gamma", Some("8.0"), None),
        ];
        sort_cards(&mut items, CatalogSort::TitleAz);
        assert_eq!(names(&items), ["Alpha", "beta", "gamma"]);

        sort_cards(&mut items, CatalogSort::Rating);
        assert_eq!(names(&items), ["Alpha", "beta", "gamma"]);
    }

    #[test]
    fn visible_limit_starts_at_one_page_and_show_more_adds_one_per_kind() {
        assert_eq!(CATALOG_VISIBLE_PAGE, 96);
        let mut prefs = CatalogViewPrefs::default();
        assert_eq!(prefs.visible_limit(true), 96);
        assert_eq!(prefs.visible_limit(false), 96);
        prefs.show_more(true);
        assert_eq!(prefs.visible_limit(true), 192);
        assert_eq!(prefs.visible_limit(false), 96);
        prefs.reset_visible_limit(true);
        assert_eq!(prefs.visible_limit(true), 96);
        assert_eq!(catalog_visible_count(500, prefs.visible_limit(true)), 96);
        assert_eq!(catalog_visible_count(10, prefs.visible_limit(true)), 10);
        assert_eq!(catalog_visible_count(0, prefs.visible_limit(true)), 0);
    }

    #[test]
    fn sort_keys_round_trip_and_unknown_keys_are_none() {
        for sort in CatalogSort::ALL {
            assert_eq!(CatalogSort::from_key(sort.key()), Some(sort));
        }
        assert_eq!(CatalogSort::from_key("nonsense"), None);
    }

    #[test]
    fn catalogue_at_640px_keeps_genres_on_one_row_and_sorts_from_the_head() {
        use crate::state::{AppState, Route};
        use rune::{Env, Runtime};

        CATALOG_PREFS.with(|cell| cell.borrow_mut().set_sort(true, CatalogSort::Recent));

        let mut state = AppState::demo_fixture("movies");
        state.route = Route::Movies;
        if let Some(cards) = state.library.catalogs.get_mut("library/movies") {
            for card in cards.iter_mut() {
                card.genres = (0..20).map(|i| format!("Genre {i:02}")).collect();
            }
        }
        let mut rt = Runtime::new(
            state,
            crate::shell::view,
            (640.0, 400.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(2.0 / 60.0);

        let rect = |rt: &Runtime<AppState>, key: &str| {
            rt.presented(key)
                .unwrap_or_else(|| panic!("{key} is not on screen"))
                .0
        };
        assert!(rt.presented("cat-movie-sort").is_some());
        assert!(rt.presented("cat-sort-movie-recent").is_none());
        let first = rect(&rt, "cat-genre-movie-0");
        let early = rect(&rt, "cat-genre-movie-3");
        assert!(
            (first[1] - early[1]).abs() < 0.5,
            "genre chips wrapped: {first:?} {early:?}"
        );
        let strip = rect(&rt, "cat-movie-genres");
        assert!(
            strip[3] < 64.0,
            "genre strip is more than one row tall: {strip:?}"
        );
        let card = rect(&rt, "cat-card-movie-0");
        assert!(
            card[1] - strip[1] < 160.0,
            "first poster pushed down the page: strip {strip:?} card {card:?}"
        );

        let (x, y) = rt.find("cat-movie-sort").expect("sort trigger");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(3.0 / 60.0);
        rt.settle_all();
        rt.frame(4.0 / 60.0);
        assert!(rt.state.catalog_sort_open);
        assert!(rt.presented("cat-movie-sort-menu-opt-rating").is_some());

        let (x, y) = rt
            .find("cat-movie-sort-menu-opt-rating")
            .expect("rating option");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(5.0 / 60.0);
        rt.settle_all();
        rt.frame(6.0 / 60.0);
        assert!(!rt.state.catalog_sort_open);
        assert_eq!(
            CATALOG_PREFS.with(|cell| cell.borrow().movies_sort),
            CatalogSort::Rating
        );
    }

    #[test]
    fn filtered_empty_catalogue_offers_one_white_primary_show_all() {
        use crate::state::{AppState, Route};
        use exo_kit::FG;
        use rune::{Env, Runtime};

        CATALOG_PREFS.with(|cell| {
            let mut p = cell.borrow_mut();
            p.movies_genre = Some("A genre nobody has".into());
            p.set_sort(true, CatalogSort::Recent);
        });

        let mut state = AppState::demo_fixture("movies");
        state.route = Route::Movies;
        let mut rt = Runtime::new(
            state,
            crate::shell::view,
            (1280.0, 720.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(2.0 / 60.0);

        let fill = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("cat-clear-filter-movie"))
            .expect("filtered-empty Show all is not on screen")
            .fill;

        CATALOG_PREFS.with(|cell| cell.borrow_mut().movies_genre = None);

        assert_eq!(
            fill, FG,
            "filtered-empty catalogue's Show all is the white primary"
        );
    }

    #[test]
    fn parsers_read_the_first_four_digits_of_a_year() {
        assert_eq!(parse_year(Some("2019-04-26")), 2019);
        assert_eq!(parse_year(Some("unknown")), 0);
        assert!((parse_rating(Some("7.4")) - 7.4).abs() < 1.0e-5);
        assert!(parse_rating(None) < 0.0);
    }
}
