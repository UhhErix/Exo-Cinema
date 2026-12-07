use crate::shared_layout::{
    GRID_GAP_X, GRID_GAP_Y, content_w, gutter, page_head, page_shell, poster_w, wrap_grid,
};
use crate::shared_shelf::poster_tile;
use crate::shell::{effective_catalog, effective_rows};
use crate::state::{AppState, Route};
use cinema_rpc::CatalogCard;
use exo_kit::{
    Btn, Chip, EmptyTone, FG, bad, chip_row, empty_state, fg_secondary, type_body, type_label,
};
use rune::{Cx, El, col, el, row, text};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CatalogSort {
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

    fn key(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::TitleAz => "az",
            Self::Rating => "rating",
            Self::Year => "year",
        }
    }
}

#[derive(Clone, Debug)]
struct CatalogViewPrefs {
    movies_sort: CatalogSort,
    shows_sort: CatalogSort,
    movies_genre: Option<String>,
    shows_genre: Option<String>,
    movies_room_idx: usize,
    shows_room_idx: usize,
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
        }
    }
}

#[derive(Clone)]
struct CatalogViewCache {
    source_ptr: usize,
    generation: u64,
    catalog_id: String,
    sort: CatalogSort,
    genre: Option<String>,
    items: Arc<Vec<CatalogCard>>,
    genres: Arc<Vec<String>>,
}

thread_local! {
    static CATALOG_PREFS: RefCell<CatalogViewPrefs> = RefCell::new(CatalogViewPrefs::default());
    static CATALOG_VIEW_CACHE: RefCell<Option<CatalogViewCache>> = const { RefCell::new(None) };
}

pub fn movies_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    catalog_view("Movies", "movie", "library/movies", true, state, cx)
}

pub fn shows_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    catalog_view("Shows", "series", "library/shows", false, state, cx)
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

    let (sort, active_genre, room_idx) = CATALOG_PREFS.with(|cell| {
        let p = cell.borrow();
        if is_movies {
            (p.movies_sort, p.movies_genre.clone(), p.movies_room_idx)
        } else {
            (p.shows_sort, p.shows_genre.clone(), p.shows_room_idx)
        }
    });

    let active_catalog_id = room_rows
        .get(room_idx)
        .or_else(|| room_rows.first())
        .map(|r| r.id.as_str())
        .unwrap_or(default_catalog_id);

    let raw_items = effective_catalog(state, active_catalog_id);
    let raw_items = if raw_items.is_empty() && active_catalog_id != default_catalog_id {
        effective_catalog(state, default_catalog_id)
    } else {
        raw_items
    };
    let generation = crate::shell::live_store_generation();
    let source_ptr = Arc::as_ptr(&raw_items) as usize;
    let cached = CATALOG_VIEW_CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .filter(|cache| {
                cache.source_ptr == source_ptr
                    && cache.generation == generation
                    && cache.catalog_id == active_catalog_id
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
        let mut filtered: Vec<CatalogCard> = if let Some(ref genre) = active_genre {
            raw_items
                .iter()
                .filter(|c| c.genres.iter().any(|g| g == genre))
                .cloned()
                .collect()
        } else {
            (*raw_items).clone()
        };
        sort_cards(&mut filtered, sort);
        let items_arc = Arc::new(filtered);
        CATALOG_VIEW_CACHE.with(|cell| {
            *cell.borrow_mut() = Some(CatalogViewCache {
                source_ptr,
                generation,
                catalog_id: active_catalog_id.to_string(),
                sort,
                genre: active_genre.clone(),
                items: Arc::clone(&items_arc),
                genres: Arc::clone(&genres_arc),
            });
        });
        (items_arc, genres_arc)
    };

    let sort_chips = chip_row(CatalogSort::ALL.into_iter().map(|opt| {
        Chip::new(
            format!("cat-sort-{kind}-{}", opt.key()),
            opt.label(),
            sort == opt,
        )
        .on_press(move |_: &mut AppState| {
            CATALOG_PREFS.with(|cell| {
                let mut p = cell.borrow_mut();
                if is_movies {
                    p.movies_sort = opt;
                } else {
                    p.shows_sort = opt;
                }
            });
        })
    }));

    let mut filters: Vec<El> = vec![sort_chips];

    if room_rows.len() > 1 {
        let active_room = room_idx.min(room_rows.len() - 1);
        filters.push(chip_row(room_rows.iter().enumerate().map(|(i, r)| {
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
                });
            })
        })));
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
                        });
                    },
                ),
            );
        }
        filters.push(chip_row(genre_chips));
    }

    let mut blocks: Vec<El> = Vec::new();
    blocks.push(page_head(
        &format!("cat-{kind}"),
        title,
        Some(items.len()),
        None,
    ));
    blocks.push(col().w_full().gap(8.0).children(filters));

    if let Some(err) = state.library.error.clone() {
        blocks.push(text(err).font(type_label()).color(bad()).w_full().wrap());
    }

    if state.library.loading && items.is_empty() {
        blocks.push(skeleton_grid(w));
    } else if items.is_empty() {
        let has_genre_filter = active_genre.is_some();
        let (words, actions) = if has_genre_filter {
            (
                "No titles match",
                vec![
                    Btn::quiet(format!("cat-clear-filter-{kind}"), "Show all").on_press(
                        move |_: &mut AppState| {
                            CATALOG_PREFS.with(|cell| {
                                let mut p = cell.borrow_mut();
                                if is_movies {
                                    p.movies_genre = None;
                                } else {
                                    p.shows_genre = None;
                                }
                            });
                        },
                    ),
                ],
            )
        } else {
            (
                if is_movies {
                    "No movies in your library"
                } else {
                    "No shows in your library"
                },
                vec![
                    Btn::quiet(format!("cat-back-home-{kind}"), "Go home")
                        .on_press(|s: &mut AppState| s.navigate(Route::Home)),
                ],
            )
        };
        blocks.push(
            col()
                .w_full()
                .py(40.0)
                .center()
                .child(empty_state(words, None, None, EmptyTone::Neutral, actions)),
        );
    } else {
        let (_, each) = crate::shared_layout::fitted_tile(
            content_w(w),
            poster_w(w),
            GRID_GAP_X,
            24,
        );
        let cards: Vec<El> = items
            .iter()
            .enumerate()
            .map(|(i, card)| poster_tile(state, card, format!("cat-card-{kind}-{i}"), each))
            .collect();
        blocks.push(wrap_grid(&format!("cat-{kind}"), cards, GRID_GAP_Y));
    }

    let _ = gutter(w);
    page_shell(&format!("cinema-catalog-{title}"), blocks, w, h)
}

fn skeleton_grid(w: f32) -> El {
    let (cols, each) = crate::shared_layout::fitted_tile(content_w(w), poster_w(w), GRID_GAP_X, 24);
    let count = cols * 2;
    let mut tiles: Vec<El> = Vec::new();
    for i in 0..count {
        tiles.push(
            col()
                .key(format!("cat-skeleton-{i}"))
                .w(each)
                .h(each * 1.5)
                .radius(12.0)
                .fill(exo_kit::placeholder_fill()),
        );
    }
    row()
        .key("cat-skeleton-grid")
        .w_full()
        .flex_wrap()
        .gaps(GRID_GAP_Y, GRID_GAP_X)
        .child(text("Loading…").font(type_body()).color(fg_secondary()))
        .children(tiles)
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
    use super::{CatalogSort, parse_rating, parse_year, sort_cards};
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
    fn parsers_read_the_first_four_digits_of_a_year() {
        assert_eq!(parse_year(Some("2019-04-26")), 2019);
        assert_eq!(parse_year(Some("unknown")), 0);
        assert!((parse_rating(Some("7.4")) - 7.4).abs() < 1.0e-5);
        assert!(parse_rating(None) < 0.0);
    }
}
