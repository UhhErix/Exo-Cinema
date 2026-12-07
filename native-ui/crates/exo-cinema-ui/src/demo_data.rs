use cinema_rpc::{
    CatalogCard, EpisodeItem, PersonCard, TitleDetail, WatchData, WatchEntry, WatchPosition,
};

const MOVIE_NAMES: [(&str, &str, &str, &str); 14] = [
    (
        "Solaris Drift",
        "2025",
        "2 h 14 min",
        "An orbital archivist intercepts a transmission from an uncharted deep-space observatory and has to decide whether the crew it describes ever existed.",
    ),
    (
        "Nocturne Express",
        "2024",
        "1 h 52 min",
        "A sleeper train crosses a winter mountain pass carrying a sealed diplomatic case that three governments want opened before dawn.",
    ),
    (
        "Glass Horizon",
        "2026",
        "2 h 03 min",
        "Architects racing to save a sinking coastal city uncover an older blueprint buried beneath the bay.",
    ),
    (
        "The Extraordinary Voyage of the Last Lighthouse Keeper on the Northern Coast",
        "2023",
        "2 h 38 min",
        "A keeper refuses to leave a lighthouse scheduled for demolition while a storm rewrites the coastline around it.",
    ),
    (
        "Salt & Static",
        "2022",
        "1 h 41 min",
        "Two radio operators on opposite shores trade messages that neither can prove came from the other.",
    ),
    (
        "Paper Lanterns",
        "2025",
        "1 h 58 min",
        "A festival in a mountain town is planned by people who have not spoken since the last one.",
    ),
    (
        "The Quiet Engine",
        "2021",
        "2 h 21 min",
        "An engineer builds a machine that only runs while nobody watches it.",
    ),
    (
        "Nine Bridges",
        "2024",
        "1 h 47 min",
        "A city inspector crosses the same river nine times in one night, each crossing a decade apart.",
    ),
    (
        "Winter Orchard",
        "2020",
        "2 h 09 min",
        "A family returns to a frozen orchard to settle an inheritance nobody wants.",
    ),
    (
        "Blue Meridian",
        "2026",
        "2 h 32 min",
        "A salvage crew finds a satellite still transmitting from beneath the ice shelf.",
    ),
    (
        "The Cartographer's Wife",
        "2019",
        "1 h 55 min",
        "A mapmaker's notebooks are deciphered by the person who knew him least.",
    ),
    (
        "Low Tide",
        "2023",
        "1 h 44 min",
        "A marina empties for the season and the people left behind start telling the truth.",
    ),
    (
        "Static Bloom",
        "2025",
        "2 h 06 min",
        "A botanist grows a garden from seeds recovered from a malfunctioning server farm.",
    ),
    (
        "The Longest Night Shift",
        "2022",
        "2 h 12 min",
        "A night porter at a hotel with one guest works until the guest finally checks out.",
    ),
];

const SHOW_NAMES: [(&str, &str, &str); 10] = [
    (
        "Meridian Station",
        "2025",
        "Crew members aboard a polar relay station decode anomalous atmospheric echoes across the Arctic winter.",
    ),
    (
        "Kyoto Rain",
        "2026",
        "A young restorer inherits a century-old film archive hidden in a quiet neighbourhood.",
    ),
    (
        "The Understudy",
        "2023",
        "An understudy plays a role she was never supposed to learn, in a theatre that keeps changing its play.",
    ),
    (
        "Copper Valley",
        "2021",
        "A mining town splits in two when the seam runs out and one half keeps working.",
    ),
    (
        "Night Bus 12",
        "2024",
        "The last bus of the night takes a route that does not appear on any map of the city.",
    ),
    (
        "Field Notes",
        "2020",
        "Two researchers file weekly reports from a forest that answers back.",
    ),
    (
        "The Lighthouse Years",
        "2022",
        "Three keepers share one rotation, one radio and a rule they all agree to break.",
    ),
    (
        "Quiet Season",
        "2026",
        "A hotel on a lake closes for winter while its staff keep working for nobody.",
    ),
    (
        "Signal Hill",
        "2019",
        "A town tunes every radio to the same frequency and waits.",
    ),
    (
        "Granite & Glass",
        "2025",
        "A stonemason rebuilds a cathedral that was never finished.",
    ),
];

fn badges_for(index: usize) -> Vec<String> {
    match index % 4 {
        0 => vec!["4K".into(), "HDR10".into(), "Atmos".into()],
        1 => vec!["4K".into(), "Dolby Vision".into(), "Atmos".into()],
        2 => vec!["1080p".into(), "5.1".into()],
        _ => Vec::new(),
    }
}

pub fn movies() -> Vec<CatalogCard> {
    MOVIE_NAMES
        .iter()
        .enumerate()
        .map(|(i, (name, year, runtime, overview))| CatalogCard {
            id: format!("jf:movie-{}", i + 1),
            kind: "movie".into(),
            name: (*name).to_string(),
            poster: (i != 10).then(|| format!("jf:image/movie-{}-poster", i + 1)),
            background: (i != 12).then(|| format!("jf:image/movie-{}-backdrop", i + 1)),
            logo: None,
            description: Some((*overview).to_string()),
            year: Some((*year).to_string()),
            runtime: Some((*runtime).to_string()),
            imdb_rating: Some(format!("{:.1}", 6.8 + (i % 7) as f32 * 0.3)),
            genres: match i % 4 {
                0 => vec!["Sci-Fi".into(), "Drama".into()],
                1 => vec!["Thriller".into(), "Mystery".into()],
                2 => vec!["Drama".into()],
                _ => vec!["Adventure".into(), "History".into()],
            },
            badges: badges_for(i),
        })
        .collect()
}

pub fn shows() -> Vec<CatalogCard> {
    SHOW_NAMES
        .iter()
        .enumerate()
        .map(|(i, (name, year, overview))| CatalogCard {
            id: format!("jf:show-{}", i + 1),
            kind: "series".into(),
            name: (*name).to_string(),
            poster: Some(format!("jf:image/show-{}-poster", i + 1)),
            background: Some(format!("jf:image/show-{}-backdrop", i + 1)),
            logo: None,
            description: Some((*overview).to_string()),
            year: Some((*year).to_string()),
            runtime: Some(if i % 3 == 0 { "52 min" } else { "44 min" }.into()),
            imdb_rating: Some(format!("{:.1}", 7.1 + (i % 6) as f32 * 0.3)),
            genres: match i % 3 {
                0 => vec!["Sci-Fi".into(), "Mystery".into()],
                1 => vec!["Anime".into(), "Slice of Life".into()],
                _ => vec!["Drama".into()],
            },
            badges: badges_for(i + 1),
        })
        .collect()
}
#[allow(clippy::too_many_arguments)]
fn entry(
    id: &str,
    title: &str,
    kind: &str,
    poster: Option<&str>,
    background: Option<&str>,
    season: Option<i32>,
    episode: Option<i32>,
    position: Option<(i64, i64)>,
) -> WatchEntry {
    WatchEntry {
        pid: id.to_string(),
        id: Some(id.to_string()),
        show_id: None,
        at: 1_764_400_000_000,
        title: title.to_string(),
        source: "jellyfin".into(),
        kind: Some(kind.to_string()),
        poster: poster.map(str::to_string),
        background: background.map(str::to_string),
        logo: None,
        thumbnail: background.map(str::to_string),
        season,
        episode,
        air_day: None,
        air_time: None,
        position: position.map(|(ms, runtime)| WatchPosition {
            ms,
            runtime: Some(runtime),
            at: Some(1_764_400_000_000),
        }),
    }
}

pub fn watch() -> WatchData {
    WatchData {
        continue_watching: vec![
            entry(
                "jf:movie-1",
                "Solaris Drift",
                "movie",
                Some("jf:image/movie-1-poster"),
                Some("jf:image/movie-1-backdrop"),
                None,
                None,
                Some((2_820_000, 8_040_000)),
            ),
            entry(
                "jf:ep-2",
                "Meridian Station · S1:E2 Whiteout",
                "series",
                Some("jf:image/show-1-poster"),
                Some("jf:image/show-1-ep2"),
                Some(1),
                Some(2),
                Some((1_140_000, 3_120_000)),
            ),
            entry(
                "jf:movie-4",
                "The Extraordinary Voyage of the Last Lighthouse Keeper on the Northern Coast",
                "movie",
                Some("jf:image/movie-4-poster"),
                Some("jf:image/movie-4-backdrop"),
                None,
                None,
                Some((5_100_000, 9_480_000)),
            ),
            entry(
                "jf:ep-9",
                "Kyoto Rain · S2:E1 The Archive",
                "series",
                Some("jf:image/show-2-poster"),
                Some("jf:image/show-2-ep1"),
                Some(2),
                Some(1),
                Some((420_000, 1_440_000)),
            ),
            entry(
                "jf:movie-7",
                "The Quiet Engine",
                "movie",
                Some("jf:image/movie-7-poster"),
                Some("jf:image/movie-7-backdrop"),
                None,
                None,
                Some((6_900_000, 8_460_000)),
            ),
            entry(
                "jf:movie-11",
                "The Cartographer's Wife",
                "movie",
                None,
                Some("jf:image/movie-11-backdrop"),
                None,
                None,
                Some((120_000, 6_900_000)),
            ),
            entry(
                "jf:movie-12",
                "Field Notes from the Ice",
                "movie",
                None,
                None,
                None,
                None,
                Some((1_800_000, 5_400_000)),
            ),
        ],
        next_up: vec![
            entry(
                "jf:ep-3",
                "Meridian Station · S1:E3 Echo Chamber",
                "series",
                Some("jf:image/show-1-poster"),
                Some("jf:image/show-1-ep3"),
                Some(1),
                Some(3),
                None,
            )
            .with_show("jf:show-1"),
            entry(
                "jf:ep-9b",
                "Kyoto Rain · S1:E4 Rain on the Roof",
                "series",
                Some("jf:image/show-2-poster"),
                Some("jf:image/show-2-ep4"),
                Some(1),
                Some(4),
                None,
            )
            .with_show("jf:show-2"),
            entry(
                "jf:ep-20",
                "The Understudy · S2:E2 Curtain",
                "series",
                Some("jf:image/show-3-poster"),
                Some("jf:image/show-3-ep2"),
                Some(2),
                Some(2),
                None,
            )
            .with_show("jf:show-3"),
            entry(
                "jf:ep-31",
                "Copper Valley · S3:E1 Seam",
                "series",
                None,
                Some("jf:image/show-4-ep1"),
                Some(3),
                Some(1),
                None,
            )
            .with_show("jf:show-4"),
        ],
        airing: vec![
            entry(
                "jf:ep-4",
                "Meridian Station · S1:E4 Long Dark",
                "series",
                Some("jf:image/show-1-poster"),
                Some("jf:image/show-1-ep4"),
                Some(1),
                Some(4),
                None,
            )
            .aired("Tomorrow", "21:00"),
            entry(
                "jf:ep-16",
                "Field Notes · S4:E7 Canopy",
                "series",
                Some("jf:image/show-6-poster"),
                Some("jf:image/show-6-ep7"),
                Some(4),
                Some(7),
                None,
            )
            .aired("Friday", "20:30"),
        ],
        watchlist: vec![
            entry(
                "jf:movie-2",
                "Nocturne Express",
                "movie",
                Some("jf:image/movie-2-poster"),
                Some("jf:image/movie-2-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:movie-5",
                "Salt & Static",
                "movie",
                Some("jf:image/movie-5-poster"),
                Some("jf:image/movie-5-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:movie-14",
                "The Longest Night Shift",
                "movie",
                Some("jf:image/movie-14-poster"),
                Some("jf:image/movie-14-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:show-5",
                "Night Bus 12",
                "series",
                Some("jf:image/show-5-poster"),
                Some("jf:image/show-5-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:show-10",
                "Granite & Glass",
                "series",
                Some("jf:image/show-10-poster"),
                Some("jf:image/show-10-backdrop"),
                None,
                None,
                None,
            ),
        ],
        history: vec![
            entry(
                "jf:movie-3",
                "Glass Horizon",
                "movie",
                Some("jf:image/movie-3-poster"),
                Some("jf:image/movie-3-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:ep-1",
                "Meridian Station · S1:E1 Signal Loss",
                "series",
                Some("jf:image/show-1-poster"),
                Some("jf:image/show-1-ep1"),
                Some(1),
                Some(1),
                None,
            ),
            entry(
                "jf:movie-6",
                "Paper Lanterns",
                "movie",
                Some("jf:image/movie-6-poster"),
                Some("jf:image/movie-6-backdrop"),
                None,
                None,
                None,
            ),
            entry(
                "jf:movie-8",
                "Nine Bridges",
                "movie",
                None,
                Some("jf:image/movie-8-backdrop"),
                None,
                None,
                None,
            ),
        ],
        late: false,
    }
}

trait EntryExt {
    fn with_show(self, show_id: &str) -> Self;
    fn aired(self, day: &str, time: &str) -> Self;
}

impl EntryExt for WatchEntry {
    fn with_show(mut self, show_id: &str) -> Self {
        self.show_id = Some(show_id.to_string());
        self
    }

    fn aired(mut self, day: &str, time: &str) -> Self {
        self.air_day = Some(day.to_string());
        self.air_time = Some(time.to_string());
        self
    }
}

fn episode(
    name: &str,
    season: i32,
    number: i32,
    watched: bool,
    position: Option<(i64, i64)>,
) -> EpisodeItem {
    EpisodeItem {
        id: format!("jf:ep-{season}-{number}"),
        season,
        episode: number,
        name: Some(name.to_string()),
        overview: Some(format!(
            "Recorded at the station on the {number}th watch: the log runs long enough to fill two paragraphs and the crew keeps reading it anyway, because the next page is where the weather changes."
        )),
        thumbnail: Some(format!("jf:image/show-1-s{season}e{number}")),
        released: Some(format!(
            "2025-0{}-{:02}",
            (number % 9) + 1,
            (number * 3) % 28 + 1
        )),
        runtime: Some(format!("{} min", 41 + number)),
        watched_at: watched.then_some(1_764_300_000_000 + i64::from(number) * 86_400_000),
        position: position.map(|(ms, runtime)| WatchPosition {
            ms,
            runtime: Some(runtime),
            at: Some(1_764_400_000_000),
        }),
    }
}

const EPISODE_NAMES: [&str; 15] = [
    "Signal Loss",
    "Whiteout",
    "Echo Chamber",
    "Long Dark",
    "The Relay",
    "Frost Line",
    "Aurora",
    "Dead Air",
    "The Second Winter",
    "Magnetic North",
    "Ice Core",
    "The Broadcast",
    "Last Light",
    "Thaw",
    "After the Silence",
];

pub fn detail() -> TitleDetail {
    let mut videos: Vec<EpisodeItem> = Vec::new();
    for (i, name) in EPISODE_NAMES.iter().enumerate() {
        let number = (i + 1) as i32;
        videos.push(episode(
            name,
            1,
            number,
            number <= 2,
            if number == 3 {
                Some((1_140_000, 3_120_000))
            } else {
                None
            },
        ));
    }
    for (i, name) in EPISODE_NAMES.iter().enumerate() {
        let number = (i + 1) as i32;
        videos.push(episode(&format!("{name} (II)"), 2, number, false, None));
    }
    TitleDetail {
        id: "jf:show-1".into(),
        kind: "series".into(),
        name: "Meridian Station".into(),
        poster: Some("jf:image/show-1-poster".into()),
        background: Some("jf:image/show-1-backdrop".into()),
        logo: None,
        description: Some(
            "Crew members aboard a polar relay station decode anomalous atmospheric echoes across the Arctic winter, and slowly work out that the echoes are answering each other."
                .into(),
        ),
        year: Some("2025".into()),
        runtime: Some("52 min".into()),
        imdb_rating: Some("8.7".into()),
        genres: vec!["Sci-Fi".into(), "Mystery".into(), "Drama".into()],
        saved: true,
        watched_at: None,
        position: Some(WatchPosition {
            ms: 1_140_000,
            runtime: Some(3_120_000),
            at: Some(1_764_400_000_000),
        }),
        videos,
        badges: vec!["4K".into(), "Dolby Vision".into(), "Atmos".into()],
        people: people(),
        similar: similar(),
    }
}

pub fn people() -> Vec<PersonCard> {
    [
        ("Ines Alvarado", "Station Chief"),
        ("Tomas Reiner", "Radio Operator"),
        ("June Okafor", "Flight Engineer"),
        ("Selim Bahar", "Cartographer"),
        ("Ada Lindqvist", "Physicist"),
        ("Peder Holm", "Cook"),
        ("Mira Vasquez", "Medic"),
        ("Ola Nyström", "Director"),
        ("Ruth Fenn", "Writer"),
        ("Kai Brandt", "Composer"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (name, role))| PersonCard {
        id: format!("jf:person-{i}"),
        name: (*name).to_string(),
        role: Some((*role).to_string()),
        portrait: Some(format!("jf:image/person-{i}")),
    })
    .collect()
}

pub fn similar() -> Vec<CatalogCard> {
    shows().into_iter().skip(1).take(10).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixtures_are_shaped_like_a_real_library() {
        let films = movies();
        assert!(films.len() >= 12, "only {} films", films.len());
        assert!(
            films.iter().any(|f| f.poster.is_none()),
            "a title without a poster"
        );
        assert!(
            films
                .iter()
                .any(|f| f.poster.is_some() && f.background.is_none()),
            "a title without a backdrop"
        );
        assert!(
            films.iter().any(|f| !f.badges.is_empty()),
            "a title with badges"
        );
        assert!(
            films.iter().any(|f| f.name.len() > 40),
            "a title long enough to truncate"
        );
        assert!(shows().iter().all(|s| s.kind == "series"));

        let watch = watch();
        assert!(watch.continue_watching.len() >= 5);
        assert!(
            watch.continue_watching.iter().any(|e| {
                e.position
                    .as_ref()
                    .is_some_and(|p| p.ms > 0 && p.runtime.is_some_and(|r| p.ms < r))
            }),
            "a half-watched entry"
        );
        assert!(watch.next_up.iter().any(|e| e.show_id.is_some()));
        assert!(watch.airing.iter().any(|e| e.air_day.is_some()));

        let page = detail();
        assert_eq!(page.videos.len(), 30, "two seasons of fifteen");
        assert_eq!(
            page.videos
                .iter()
                .filter(|v| v.watched_at.is_some())
                .count(),
            2
        );
        assert!(page.videos.iter().any(|v| v.position.is_some()));
        assert!(page.videos.iter().any(|v| v.thumbnail.is_some()));
        assert!(!page.people.is_empty(), "cast");
        assert!(page.people.iter().any(|p| p.portrait.is_some()));
        assert!(!page.similar.is_empty(), "more like this");
        assert!(!page.badges.is_empty(), "4K and friends");
        assert!(
            page.logo.is_none(),
            "a title with no logo falls back to its name"
        );
    }

    #[test]
    fn every_fixture_id_is_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for card in movies().into_iter().chain(shows()) {
            assert!(seen.insert(card.id.clone()), "{} appears twice", card.id);
        }
    }
}
