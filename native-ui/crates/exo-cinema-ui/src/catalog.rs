use crate::shell::{effective_catalog, effective_rows, poster_card};
use crate::state::{AppState, Route};
use cinema_rpc::CatalogCard;
use exo_kit::{
    BG, Btn, Chip, EmptyTone, ExoScrollBar, FG, PAGE_GUTTER, RADIUS_PILL, chip_row, empty_state,
    fg_muted, hairline, icon_film, icon_tv, page_scroll_fade, spinner, type_body, type_label,
    type_page, type_small,
};
use rune::{Cx, El, ScrollSpec, col, el, row, text};
use std::cell::RefCell;
use std::collections::BTreeSet;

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

thread_local! {
    static CATALOG_PREFS: RefCell<CatalogViewPrefs> = RefCell::new(CatalogViewPrefs::default());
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
    cx: &mut Cx<AppState>,
) -> El {
    let scale = cx.env().scale;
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

    let mut raw_items = effective_catalog(state, active_catalog_id);
    if raw_items.is_empty() && active_catalog_id != default_catalog_id {
        raw_items = effective_catalog(state, default_catalog_id);
    }

    let genres: Vec<String> = raw_items
        .iter()
        .flat_map(|c| c.genres.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut items: Vec<CatalogCard> = if let Some(ref genre) = active_genre {
        raw_items
            .iter()
            .filter(|c| c.genres.iter().any(|g| g == genre))
            .cloned()
            .collect()
    } else {
        raw_items.clone()
    };

    sort_cards(&mut items, sort);

    let count_text = if items.len() == 1 {
        "1 title".to_string()
    } else {
        format!("{} titles", items.len())
    };

    let heading_icon = if is_movies {
        icon_film(20.0, fg_muted())
    } else {
        icon_tv(20.0, fg_muted())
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

    let header = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(16.0)
        .flex_wrap()
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(heading_icon)
                .child(text(title).font(type_page()).color(FG))
                .child(
                    el().h(24.0)
                        .px(9.0)
                        .radius(RADIUS_PILL)
                        .center()
                        .fill(BG)
                        .border(1.0, hairline())
                        .child(text(count_text).font(type_label()).color(fg_muted())),
                ),
        )
        .child(sort_chips);

    let mut inner = col().w_full().gap(18.0).child(header);

    if room_rows.len() > 1 {
        let active_room = room_idx.min(room_rows.len() - 1);
        let room_tabs = chip_row(room_rows.iter().enumerate().map(|(i, r)| {
            Chip::new(
                format!("cat-room-{kind}-{i}"),
                r.title.clone(),
                i == active_room,
            )
            .on_press(move |_: &mut AppState| {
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
        }));
        inner = inner.child(room_tabs);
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
        inner = inner.child(
            row()
                .w_full()
                .pb(4.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], hairline())
                .child(chip_row(genre_chips)),
        );
    }

    if state.library.loading && items.is_empty() {
        inner = inner.child(
            row()
                .w_full()
                .py(72.0)
                .center()
                .gap(12.0)
                .child(spinner(format!("cat-spin-{kind}"), 18.0, FG))
                .child(
                    text(format!("Loading {title}..."))
                        .font(type_body())
                        .color(fg_muted()),
                ),
        );
    } else if items.is_empty() {
        let has_genre_filter = active_genre.is_some();
        let (empty_title, empty_body, actions) = if has_genre_filter {
            (
                "No titles match this genre",
                "Clear the active filter to see everything in this library.",
                vec![
                    Btn::primary(format!("cat-clear-filter-{kind}"), "Show all genres").on_press(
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
                    "No movies found"
                } else {
                    "No shows found"
                },
                "Titles added to your Jellyfin library will appear here automatically.",
                vec![
                    Btn::secondary(format!("cat-back-home-{kind}"), "Back to Home")
                        .on_press(|s: &mut AppState| s.navigate(Route::Home)),
                ],
            )
        };
        inner = inner.child(
            el().w_full().pt(48.0).child(empty_state(
                empty_title,
                Some(empty_body),
                None,
                EmptyTone::Neutral,
                actions,
            )),
        );
    } else {
        let grid_cards: Vec<El> = items
            .iter()
            .enumerate()
            .map(|(i, card)| {
                poster_card(state, card, format!("cat-card-{kind}-{i}"), 168.0, scale)
            })
            .collect();

        inner = inner.child(
            row()
                .key(format!("cat-grid-{kind}"))
                .w_full()
                .flex_wrap()
                .gaps(20.0, 16.0)
                .children(grid_cards),
        );
    }

    if let Some(ref err) = state.library.error {
        inner = inner.child(
            text(err.clone())
                .font(type_small())
                .color(exo_kit::bad()),
        );
    }

    col()
        .key(format!("cinema-catalog-{title}"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(page_scroll_fade())
        .child(
            col()
                .w_full()
                .px(PAGE_GUTTER)
                .pt(20.0)
                .pb(48.0)
                .child(inner),
        )
        .amoled_page_scroll_bar()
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
