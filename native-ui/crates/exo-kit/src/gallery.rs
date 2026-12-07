use crate::art::{AmbientHero, CoverTile, Lift, art_image, meta_line, meta_spans, shelf};
use crate::button::{
    Btn, Chip, IconBtn, ToolPill, back_icon, back_pill, chip_row, chip_strip, discount_tag,
    was_price,
};
use crate::chart::trace_chart;
use crate::components::{bar_capsule, info_chip, pager, progress_bar, top_tab};
use crate::controls::{
    Segmented, Switch, Tabs, search_field, slider_with_value, text_field_on, value_field_on,
};
use crate::icons::{
    ICON_FNS, icon_check, icon_chevron_right, icon_close, icon_download, icon_folder, icon_grid,
    icon_heart_outline, icon_minimize, icon_play, icon_plus, icon_refresh, icon_search,
    icon_settings, icon_sliders, icon_sparkles, icon_star, icon_trash, icon_win_maximize,
};
use crate::layout::{
    ConfirmDialog, EmptyTone, ListRow, LiveMetric, Metric, PageHeader, PendingBar, Toast, Tone,
    close_group, empty_state, fact_row, head_link, list_section, metric_row, metric_row_hug,
    open_list, open_row, panel, panel_row_ground, popover_row, popover_surface, section_head,
    section_head_status, section_status, sheet_header, status_text, toast_action,
};
use crate::material::{Ambient, Ground, GroundScope, HeroHeight, help_look};
use crate::menu::{
    MenuEntry, MenuItem, menu_rows, menu_section_label, menu_surface, palette_art, palette_frame,
    palette_row, palette_sheet, palette_tile,
};
use crate::slider::Slider;
use crate::tokens::window_glyph_ink;
use crate::tokens::{
    BG, CONTROL_GAP, DEVICE_CHEVRON, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, OPEN_ROW_BLEED,
    PAGE_X, PRIMARY_FG, RADIUS_FLOAT, TOOLTIP_H, TOP_BAR_H, TOP_BAR_X, bad, fg_secondary,
    fg_tertiary, focus_ring_color, good, raised, type_control, type_menu, type_section,
};
use rune::{Cx, El, Pixels, ScrollSpec, TextEdit, Vec2, col, el, row, text, text_input};

const GALLERY_TOP: f32 = 76.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GalleryGround {
    Void,
    Art,
}

pub struct Gallery {
    pub ground: GalleryGround,
    pub art: Option<Pixels>,
    pub covers: Vec<Option<Pixels>>,
    pub query: TextEdit,
    pub name: TextEdit,
    pub height: f32,
}

impl Gallery {
    pub fn new(ground: GalleryGround) -> Self {
        Self {
            ground,
            art: None,
            covers: Vec::new(),
            query: TextEdit::new(""),
            name: TextEdit::new("Couch co-op"),
            height: 1200.0,
        }
    }
}

fn top_bar(s: &Gallery) -> El {
    let ground = Ground::from_media(s.ground == GalleryGround::Art);
    let search = bar_capsule("g-search", ground).w(200.0).pl(17.0).child(
        text("Search")
            .font(rune::TextStyle {
                weight: 500.0,
                ..type_control()
            })
            .color(crate::tokens::fg_quiet()),
    );
    let rooms = [
        "Library", "Store", "Discord", "Music", "Devices", "PC", "Apps",
    ];
    let tabs = bar_capsule("g-rooms", ground).role("tablist").children(
        rooms
            .iter()
            .enumerate()
            .map(|(i, r)| top_tab(format!("g-room-{i}"), *r, i == 0)),
    );
    let glyph = window_glyph_ink();
    let win = bar_capsule("g-window", ground)
        .child(
            IconBtn::plain(
                "g-win-settings",
                "Open settings",
                icon_settings(16.0, glyph),
            )
            .size_px(28.0)
            .build(),
        )
        .child(
            IconBtn::plain("g-win-min", "Minimize window", icon_minimize(16.0, glyph))
                .size_px(28.0)
                .build(),
        )
        .child(
            IconBtn::plain(
                "g-win-max",
                "Maximize window",
                icon_win_maximize(16.0, glyph),
            )
            .size_px(28.0)
            .build(),
        )
        .child(
            IconBtn::plain("g-win-close", "Close Exo", icon_close(16.0, glyph))
                .size_px(28.0)
                .build(),
        );
    let _ = s;
    row()
        .key("g-top-bar")
        .glass_group()
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(TOP_BAR_H)
        .px(TOP_BAR_X)
        .center_y()
        .justify_between()
        .child(search)
        .child(tabs)
        .child(win)
}

fn label(words: &str) -> El {
    text(words.to_string())
        .font(type_section())
        .color(fg_secondary())
        .mt(6.0)
}

fn controls_column(s: &Gallery) -> El {
    let art = s.ground == GalleryGround::Art;
    let ground = Ground::from_media(art);
    col()
        .key("g-col-controls")
        .glass_group()
        .w(440.0)
        .gap(14.0)
        .child(label("Buttons"))
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .child(
                    Btn::primary("g-play", "Play")
                        .hero()
                        .icon(icon_play(16.0, PRIMARY_FG))
                        .build(),
                )
                .child(
                    Btn::quiet("g-details", "Game details")
                        .hero()
                        .ground(ground)
                        .build(),
                ),
        )
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .flex_wrap()
                .child(Btn::primary("g-run", "Run again").build())
                .child(Btn::quiet("g-sessions", "Sessions").ground(ground).build())
                .child(
                    Btn::destructive("g-reset", "Reset Exo…")
                        .ground(ground)
                        .build(),
                )
                .child(
                    Btn::quiet("g-busy", "Saving")
                        .ground(ground)
                        .busy(true)
                        .build(),
                )
                .child(
                    Btn::quiet("g-off", "Disabled")
                        .ground(ground)
                        .disabled(true)
                        .build(),
                ),
        )
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .pb(TOOLTIP_H + 14.0)
                .child(
                    ToolPill::new("g-tool-search", "Search", icon_search(16.0, FG))
                        .ground(ground)
                        .build(),
                )
                .child(
                    ToolPill::new("g-tool-all", "All games", icon_grid(16.0, FG))
                        .count("48")
                        .ground(ground)
                        .build(),
                )
                .child(
                    ToolPill::new("g-tool-add", "Add a game", icon_plus(16.0, FG))
                        .ground(ground)
                        .build(),
                )
                .child(
                    IconBtn::quiet(
                        "g-icon-refresh",
                        "Look for new devices",
                        icon_refresh(16.0, FG),
                    )
                    .ground(ground)
                    .build()
                    .help_open(true),
                ),
        )
        .child(label("Chips, tags, status"))
        .child(
            col().w(300.0).child(chip_strip(
                "g-chip-strip",
                [
                    "Elden Ring",
                    "Cyberpunk 2077",
                    "Ghost of Tsushima",
                    "Hades II",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, game)| {
                    Chip::new(format!("g-strip-{i}"), game, i == 0)
                        .ground(ground)
                        .build()
                }),
            )),
        )
        .child(chip_row([
            Chip::new("g-chip-all", "All", true).ground(ground).build(),
            Chip::new("g-chip-inst", "Installed", false)
                .count("21")
                .ground(ground)
                .build(),
            Chip::new("g-chip-fav", "Favorites", false)
                .count("6")
                .ground(ground)
                .build(),
        ]))
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    text("$17.99")
                        .font(crate::tokens::type_row_title())
                        .color(FG),
                )
                .child(discount_tag(40))
                .child(was_price("$29.99"))
                .child(el().w(18.0))
                .child(status_text("1 issue".into(), Tone::Warn)),
        )
        .child(label("Choices"))
        .child(
            Segmented::new("g-dpi", "DPI stage", "1600", |_: &mut Gallery, _, _| {})
                .option("400", "400")
                .option("800", "800")
                .option("1600", "1600")
                .option("3200", "3200")
                .ground(ground)
                .build(),
        )
        .child(
            el().w(400.0).child(
                Tabs::new("g-tabs", "Music", "home", |_: &mut Gallery, _, _| {})
                    .tab("home", "Home")
                    .tab_count("library", "Library", "312")
                    .tab("following", "Following")
                    .build(),
            ),
        )
        .child(label("Fields"))
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .child(
                    search_field("g-search-field", &s.query, "Search your games")
                        .width(240.0)
                        .ground(ground)
                        .build(),
                )
                .child(crate::select::select_trigger(
                    crate::select::SelectTrigger::new("g-select", "Display mode", "Borderless")
                        .ground(ground),
                    |_: &mut Gallery, _| {},
                )),
        )
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(
                    el().w(200.0).child(text_field_on(
                        text_input(&s.name, crate::tokens::type_body())
                            .key("g-name")
                            .label("Collection name")
                            .single_line(),
                        ground,
                    )),
                )
                .child(
                    Switch::new("g-sw-on", "Open Exo when Windows starts", true)
                        .ground(ground)
                        .build(),
                )
                .child(
                    Switch::new("g-sw-off", "Pause downloads while playing", false)
                        .ground(ground)
                        .build(),
                ),
        )
        .child(slider_with_value(
            Slider::new("g-slider", "Stage 3", 260.0, 0.31)
                .ground(ground)
                .build(),
            value_field_on("1600", Some("DPI"), ground),
        ))
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .child(back_pill("g-back", "Devices", |_: &mut Gallery| {}))
                .child(
                    Segmented::new(
                        "g-seg-off",
                        "Lift-off distance",
                        "1",
                        |_: &mut Gallery, _, _| {},
                    )
                    .option("1", "1 mm")
                    .option("2", "2 mm")
                    .disabled(true)
                    .build(),
                ),
        )
        .child(
            el().w_full().child(
                ListRow::new("Back side button")
                    .key("g-row-inline")
                    .compact()
                    .changed_inline(Some("Changed"))
                    .build(),
            ),
        )
        .child(badges_row())
        .child(toggles_row(ground))
}

fn toggles_row(ground: Ground) -> El {
    use crate::icons::{icon_heart, icon_pin, icon_pin_filled, icon_video, icon_video_filled};
    let favorite = |key: &str, on: bool| {
        IconBtn::quiet(key.to_string(), "Favorite", icon_heart_outline(16.0, FG))
            .checked_icon(icon_heart(16.0, FG))
            .checked(on)
            .ground(ground)
    };
    let pinned = |key: &str, on: bool| {
        Btn::quiet(key.to_string(), "Pinned")
            .icon(icon_pin(16.0, FG))
            .checked_icon(icon_pin_filled(16.0, FG))
            .checked(on)
            .ground(ground)
    };
    let camera = |key: &str, on: bool| {
        IconBtn::quiet(key.to_string(), "Camera", icon_video(16.0, FG))
            .checked_icon(icon_video_filled(16.0, FG))
            .checked(on)
            .broadcast_look()
            .ground(ground)
    };
    row()
        .key("g-toggles")
        .gap(CONTROL_GAP)
        .center_y()
        .child(favorite("g-toggle-off", false).build())
        .child(favorite("g-toggle-on", true).build())
        .child(camera("g-toggle-broadcast", true).build())
        .child(pinned("g-toggle-word-off", false).build())
        .child(pinned("g-toggle-word-on", true).build())
}

fn badges_row() -> El {
    use crate::badge::{
        count_pill_on, live_tag, quick_action, quick_bar, quick_bar_divider, unread_dot_on,
    };
    row()
        .key("g-badges")
        .gap(14.0)
        .center_y()
        .child(count_pill_on(3, BG))
        .child(unread_dot_on(BG))
        .child(live_tag())
        .child(
            quick_bar("g-quick-bar", "Message actions")
                .child(quick_action(
                    "g-qa-react",
                    "Add reaction",
                    crate::icons::icon_smile(16.0, FG),
                ))
                .child(quick_bar_divider())
                .child(quick_action(
                    "g-qa-reply",
                    "Reply",
                    crate::icons::icon_reply(16.0, FG),
                ))
                .child(quick_action(
                    "g-qa-more",
                    "More",
                    crate::icons::icon_more_horiz(16.0, FG),
                )),
        )
}

fn page_column(s: &Gallery) -> El {
    let art = s.ground == GalleryGround::Art;
    let ground = Ground::from_media(art);
    let row_ctl = |key: &str, label: &str| {
        Btn::quiet(key.to_string(), label.to_string())
            .ground(ground)
            .build()
    };
    col()
        .key("g-col-page")
        .w(560.0)
        .gap(22.0)
        .child(
            PageHeader::new("g-header", "PC")
                .sticky(false)
                .action(row_ctl("g-h-sessions", "Sessions"))
                .action(Btn::primary("g-h-storage", "Storage").build())
                .build(),
        )
        .child(
            el().w_full()
                .h(TOP_BAR_H + 64.0)
                .radius(16.0)
                .clip_rounded(16.0)
                .child(
                    row()
                        .pin(Some(PAGE_X), Some(TOP_BAR_H - 40.0), None, None)
                        .gap(18.0)
                        .children((0..4).map(|i| {
                            el().size(118.0, 177.0)
                                .child(art_image(s.covers.get(i).and_then(Option::as_ref), 14.0))
                        })),
                )
                .child(
                    col()
                        .pin(Some(PAGE_X), Some(TOP_BAR_H), Some(PAGE_X), None)
                        .child(
                            PageHeader::new("g-header-scrolled", "All games")
                                .sticky(false)
                                .scrolled(true)
                                .action(row_ctl("g-hs-sort", "Sort"))
                                .build(),
                        ),
                ),
        )
        .child(metric_row(vec![
            Metric::new("Processor", "41")
                .unit("%")
                .detail("4.62 GHz")
                .build(),
            Metric::new("Graphics", "52")
                .unit("%")
                .detail("35 °C · 30 W")
                .build(),
            Metric::new("Memory", "5.7")
                .unit("GB")
                .detail("of 16 GB")
                .build(),
        ]))
        .child(list_section(
            Some("Auto tune · Windows settings are tuned"),
            Some(Btn::primary("g-run-again", "Run again").build()),
            vec![
                ListRow::new("GPU undervolt")
                    .key("g-row-gpu")
                    .detail(Some("RTX 3070"))
                    .control(row_ctl("g-tune", "Tune"))
                    .build(),
                ListRow::new("Polling rate")
                    .key("g-row-poll")
                    .changed(Some("Changed from 1000 Hz"))
                    .control(row_ctl("g-poll", "4000 Hz"))
                    .build(),
                ListRow::new("Start over")
                    .key("g-row-reset")
                    .detail(Some("Puts every Exo setting back"))
                    .control(
                        Btn::destructive("g-reset-row", "Reset Exo…")
                            .ground(ground)
                            .build(),
                    )
                    .build(),
                ListRow::new("Open game folder")
                    .key("g-row-open")
                    .interactive(true)
                    .control(icon_chevron_right(16.0, fg_tertiary()))
                    .build(),
            ],
        ))
        .child(
            panel("g-panel", Some("Performance"), ground)
                .w_full()
                .child(
                    ListRow::new("Upscalers")
                        .key("g-panel-up")
                        .detail(Some("Up to date · DLSS 310.9, FSR 4.1"))
                        .interactive(true)
                        .control(icon_chevron_right(16.0, fg_tertiary()))
                        .build(),
                )
                .child(
                    ListRow::new("Optimize")
                        .key("g-panel-opt")
                        .detail(Some("Applied"))
                        .divider(false)
                        .control(
                            Btn::quiet("g-panel-mode", "Borderless")
                                .ground(panel_row_ground(ground))
                                .build(),
                        )
                        .build(),
                ),
        )
}

fn art_column(s: &Gallery) -> El {
    let cover = |i: usize| art_image(s.covers.get(i).and_then(Option::as_ref), 14.0);
    let play = Btn::primary("g-cover-play", "Play")
        .icon(icon_play(14.0, PRIMARY_FG))
        .build()
        .w_full();
    col()
        .key("g-col-art")
        .glass_group()
        .grow(1.0)
        .min_w(0.0)
        .gap(18.0)
        .child(
            AmbientHero::new("g-hero", "Ghost of Tsushima")
                .meta(meta_line(&[
                    ("112 hr", true),
                    ("Last played yesterday", false),
                    ("Steam", false),
                ]))
                .action(
                    Btn::primary("g-hero-play", "Play")
                        .hero()
                        .icon(icon_play(16.0, PRIMARY_FG))
                        .build(),
                )
                .action(
                    Btn::quiet("g-hero-details", "Game details")
                        .hero()
                        .ground(Ground::from_media(s.ground == GalleryGround::Art))
                        .build(),
                )
                .build(),
        )
        .child(label("Covers"))
        .child(el().key("g-shelf-box").w_full().child(shelf(
            "g-shelf",
            vec![
                    CoverTile::new("g-cover-a", "Elden Ring", cover(0))
                        .width(118.0)
                        .lift(Lift::Deck)
                        .selected(true)
                        .veil(false)
                        .build(),
                    CoverTile::new("g-cover-b", "Cyberpunk 2077", cover(1))
                        .width(118.0)
                        .meta("86 hr played · Steam")
                        .play(play)
                        .selected(true)
                        .build(),
                    CoverTile::new("g-cover-c", "Sekiro", cover(2))
                        .width(118.0)
                        .hover_ring(true)
                        .build(),
                    CoverTile::new("g-cover-d", "The Witcher 3", cover(3)).width(118.0).build(),
                ],
        )))
        .child(section_head("Empty state", None))
        .child(empty_state(
            "No captures yet",
            Some("Record a clip or snip your screen to see it here."),
            None,
            EmptyTone::Neutral,
            vec![
                Btn::quiet("g-empty-act", "Start recording")
                    .ground(Ground::from_media(s.ground == GalleryGround::Art))
                    .build(),
            ],
        ))
}

fn open_rows_column(s: &Gallery) -> El {
    let ground = Ground::from_media(s.ground == GalleryGround::Art);
    let live = LiveMetric::new("—");
    live.set("61", "°C", "142 W");
    let load = [18.0, 24.0, 22.0, 41.0, 63.0, 58.0, 66.0, 47.0, 52.0].map(Some);
    col()
        .key("g-col-open")
        .w(1060.0)
        .gap(14.0)
        .child(label("Open rows, live metrics, charts, held changes"))
        .child(
            row()
                .w_full()
                .gap(44.0)
                .items_start()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(section_head_status(
                            "g-open-title",
                            "Health",
                            Some(section_status("g-open-status", "1 issue")),
                            None,
                        ))
                        .child(
                            ListRow::new("Graphics link")
                                .open()
                                .key("g-open-warning")
                                .warning(Some("Running below its top speed"))
                                .below(Some(
                                    text("Reseat the graphics card.")
                                        .font(type_control())
                                        .color(fg_secondary())
                                        .mt(CONTROL_GAP),
                                ))
                                .control(
                                    Btn::quiet("g-open-fix", "How to fix")
                                        .ground(ground)
                                        .build(),
                                )
                                .build(),
                        ),
                )
                .child(col().grow(1.0).min_w(0.0).child(metric_row(vec![
                        Metric::live("Graphics", &live)
                            .key("g-live-metric")
                            .pressable("Graphics, 61 degrees", false)
                            .build(),
                        Metric::new("Network", "12")
                            .unit("ms")
                            .detail("Ethernet")
                            .pressable("Network, 12 milliseconds", true)
                            .build(),
                    ]))),
        )
        .child(trace_chart("g-trace", "Graphics load", &load, (0.0, 100.0)))
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .child(
                    Segmented::new("g-seg-off", "Fan mode", "auto", |_: &mut Gallery, _, _| {})
                        .option("auto", "Auto")
                        .option("manual", "Manual")
                        .ground(ground)
                        .disabled(true)
                        .build(),
                )
                .child(
                    PendingBar::new(
                        "g-pending-off",
                        "1 change",
                        |_: &mut Gallery, _| {},
                        |_: &mut Gallery, _| {},
                    )
                    .disabled(true)
                    .bar(),
                ),
        )
        .child(metric_row_hug(vec![
            Metric::new("Rate", "8,000").unit("Hz").compact().build(),
            Metric::new("Travel", "0.15").unit("mm").compact().build(),
        ]))
        .child(
            el().w_full().px(OPEN_ROW_BLEED).child(open_list(
                [
                    ("g-open-row", "Starlight X", None),
                    ("g-open-warn", "Wooting 60HE v2", Some("Show me how")),
                ]
                .into_iter()
                .map(|(key, name, pill)| {
                    let content = row()
                        .w_full()
                        .py(CONTROL_GAP)
                        .gap(CONTROL_GAP)
                        .center_y()
                        .child(text(name).font(type_control()).color(FG).grow(1.0))
                        .children(pill.map(|pill| {
                            Btn::quiet(format!("{key}-act"), pill)
                                .compact()
                                .ground(Ground::Glass)
                                .build()
                        }))
                        .child(
                            icon_chevron_right(DEVICE_CHEVRON, fg_tertiary())
                                .group_color(FG)
                                .a11y_hidden(),
                        );
                    let row = open_row(key, name, content, |_: &mut Gallery| {});
                    (key.to_string(), row)
                })
                .collect(),
            )),
        )
}

fn store_pieces(s: &Gallery) -> El {
    let ground = Ground::from_media(s.ground == GalleryGround::Art);
    let names: Vec<String> = ["Hades II", "Stray", "Balatro"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    col()
        .w(420.0)
        .gap(12.0)
        .child(label("Store pieces"))
        .child(
            row()
                .gap(CONTROL_GAP)
                .center_y()
                .child({
                    let _ground = GroundScope::enter(ground);
                    back_icon("g-store-back", "Back to the store", |_: &mut Gallery| {})
                })
                .child(info_chip("Adventure"))
                .child(icon_heart_outline(16.0, FG))
                .child(pager(
                    "g-pager",
                    "Games",
                    &names,
                    0,
                    |_: &mut Gallery, _| {},
                )),
        )
        .child(meta_spans(&[
            vec![("Team Cherry".into(), false)],
            vec![("97%".into(), true), (" positive reviews".into(), false)],
        ]))
        .child(section_head(
            "Deals",
            Some(head_link(
                "g-see-all",
                "See all",
                Some("124".into()),
                |_: &mut Gallery, _| {},
            )),
        ))
        .child(fact_row(
            "g-fact",
            "Storage",
            "10 GB",
            Some(("483 GB free on this PC".into(), fg_tertiary())),
            None,
        ))
        .child(
            ListRow::new("A game with a name far too long for one line of a narrow column")
                .key("g-row-truncated")
                .detail(Some("On sale"))
                .truncate()
                .interactive(true)
                .value(discount_tag(33))
                .build(),
        )
}

fn floating_column(s: &Gallery) -> El {
    let menu_entries = || {
        vec![
            MenuEntry::item(
                MenuItem::new("g-mi-play", "Play")
                    .icon(icon_play(16.0, fg_secondary()))
                    .hint("Enter"),
            ),
            MenuEntry::item(
                MenuItem::new("g-mi-folder", "Open folder").icon(icon_folder(16.0, fg_secondary())),
            ),
            MenuEntry::item(
                MenuItem::new("g-mi-props", "Properties")
                    .icon(icon_sliders(16.0, fg_secondary()))
                    .hint("Alt Enter"),
            ),
            MenuEntry::item(
                MenuItem::new("g-mi-fav", "Favorite")
                    .icon(icon_star(16.0, fg_secondary()))
                    .checked(true),
            ),
            MenuEntry::item(
                MenuItem::new("g-mi-collect", "Add to collection")
                    .icon(icon_grid(16.0, FG))
                    .submenu(vec![
                        MenuEntry::item(MenuItem::new("g-sub-souls", "Souls-likes").checked(true)),
                        MenuEntry::item(MenuItem::new("g-sub-couch", "Couch co-op")),
                        MenuEntry::item(MenuItem::new("g-sub-done", "Finished")),
                        MenuEntry::Separator,
                        MenuEntry::item(MenuItem::new("g-sub-new", "New collection…")),
                    ]),
            ),
            MenuEntry::Separator,
            MenuEntry::item(
                MenuItem::new("g-mi-uninstall", "Uninstall")
                    .icon(icon_trash(16.0, bad()))
                    .hint("Del")
                    .danger(),
            ),
        ]
    };
    let (rows, sub) = menu_rows::<Gallery>(menu_entries(), Some(4));
    let menu = menu_surface("g-menu".into(), 196.0, Vec2::new(0.0, 0.0), rows);
    let submenu = sub.map(|r| {
        menu_surface("g-submenu".into(), 156.0, Vec2::new(0.0, 0.0), r).absolute(190.0, 136.0)
    });
    let (sel_rows, _) = menu_rows::<Gallery>(
        vec![
            MenuEntry::item(MenuItem::new("g-sel-full", "Fullscreen")),
            MenuEntry::item(MenuItem::new("g-sel-border", "Borderless").checked(true)),
            MenuEntry::item(MenuItem::new("g-sel-window", "Windowed")),
        ],
        None,
    );
    let palette = palette_frame(
        "g-palette",
        300.0,
        row()
            .grow(1.0)
            .gap(12.0)
            .center_y()
            .child(icon_search(20.0, fg_secondary()))
            .child(
                text("Search games, rooms, actions")
                    .font(rune::TextStyle {
                        size: crate::tokens::scaled(14.0),
                        ..type_menu()
                    })
                    .color(fg_tertiary())
                    .grow(1.0),
            )
            .child(crate::menu::menu_hint("Ctrl K")),
        col()
            .w_full()
            .child(menu_section_label("Recent"))
            .child(palette_row(
                "g-pal-elden",
                match s.covers.first().and_then(Option::as_ref) {
                    Some(art) => palette_art(art),
                    None => palette_tile(icon_play(16.0, FG)),
                },
                "Elden Ring",
                Some("Installed".into()),
                true,
            ))
            .child(menu_section_label("Actions"))
            .child(palette_row(
                "g-pal-tune",
                palette_tile(icon_sparkles(16.0, crate::tokens::fg_quiet())),
                "Run auto tune",
                Some("Exo AI".into()),
                false,
            )),
    );
    let toasts = col()
        .gap(8.0)
        .child(
            Toast::new("g-toast-dl", "Silksong is downloading")
                .detail("2.1 GB")
                .icon(icon_download(16.0, fg_tertiary()))
                .build(),
        )
        .child(
            Toast::new("g-toast-ok", "Hades II is ready to play")
                .icon(icon_check(16.0, good()))
                .build(),
        )
        .child(
            Toast::new("g-toast-err", "Control didn't sync")
                .icon(icon_close(16.0, bad()))
                .action(toast_action("g-toast-retry", "Retry", false).build())
                .build(),
        );
    let rich_toast = Toast::new("g-toast-rich", "Updating Control")
        .note("2 min left")
        .body("Exo restarts the download if the connection drops.")
        .icon(icon_download(16.0, fg_tertiary()))
        .trailing(
            IconBtn::plain("g-toast-close", "Dismiss", icon_close(16.0, fg_secondary())).build(),
        )
        .below(progress_bar(248.0, 0.62))
        .build();
    let sheet = col()
        .key("g-sheet")
        .w_full()
        .radius(RADIUS_FLOAT)
        .fill(raised())
        .child(sheet_header(
            "Downloads",
            Some(text("2 waiting").font(type_menu()).color(fg_tertiary())),
            vec![close_group(
                "g-sheet-close",
                "Close downloads",
                |_: &mut Gallery| {},
            )],
        ));
    let palette_card = palette_sheet(
        "g-palette-sheet",
        300.0,
        row()
            .grow(1.0)
            .gap(12.0)
            .center_y()
            .child(icon_search(20.0, fg_secondary()))
            .child(
                text("Search")
                    .font(type_menu())
                    .color(fg_tertiary())
                    .grow(1.0),
            ),
        col().w_full().child(palette_row(
            "g-pal-sheet-row",
            palette_tile(icon_settings(16.0, fg_secondary())),
            "Open settings",
            None,
            false,
        )),
    );
    let dialog = ConfirmDialog::new(
        "g-dialog",
        "Uninstall Hades II?",
        "Uninstall",
        |_: &mut Gallery, _| {},
        |_: &mut Gallery, _| {},
    )
    .body("Frees 17.4 GB. Your saves stay in Steam Cloud.")
    .destructive(true)
    .card();
    let popover = popover_surface(
        "g-popover",
        Some("This PC"),
        vec![
            popover_row("Processor", "Ryzen 5 5600X", Some("41%".into())),
            popover_row("Graphics", "RTX 3070 · 8 GB", Some("52%".into())),
        ],
    )
    .w(216.0);
    let pending = PendingBar::new(
        "g-pending",
        "2 changes",
        |_: &mut Gallery, _| {},
        |_: &mut Gallery, _| {},
    )
    .bar();
    row()
        .key("g-col-float")
        .glass_group()
        .gap(28.0)
        .items_start()
        .child(
            el().w(346.0)
                .h(300.0)
                .child(menu.absolute(0.0, 0.0))
                .children(submenu),
        )
        .child(col().gap(16.0).w(300.0).child(palette).child(palette_card))
        .child(col().gap(16.0).w(300.0).child(toasts).child(pending))
        .child(
            col()
                .gap(16.0)
                .w(340.0)
                .child(dialog)
                .child(rich_toast)
                .child(sheet),
        )
        .child(col().gap(16.0).w(216.0).child(popover).child(menu_surface(
            "g-select-list".into(),
            184.0,
            Vec2::new(0.0, 0.0),
            sel_rows,
        )))
}

fn icons_column() -> El {
    let mut rows = Vec::new();
    for chunk in ICON_FNS.chunks(20) {
        rows.push(
            row()
                .gap(3.0)
                .center_y()
                .children(chunk.iter().map(|(name, draw)| {
                    el().key(format!("g-icon-{name}"))
                        .size(16.0, 16.0)
                        .center()
                        .child(draw(16.0, FG))
                })),
        );
    }
    col()
        .key("g-col-icons")
        .gap(4.0)
        .child(section_head("Exo icons", None))
        .children(rows)
}

pub fn gallery_view(s: &Gallery, cx: &mut Cx<Gallery>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    cx.help_look(help_look());
    let h = s.height;
    let backdrop = match (s.ground, s.art.as_ref()) {
        (GalleryGround::Art, Some(art)) => Ambient::new("gallery", Some(art))
            .hero(HeroHeight::Fraction(1.0))
            .fade_from(0.75)
            .focus(0.5, 0.4)
            .left_shade(0.45)
            .dim(0.3)
            .build(h),
        _ => el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(BG),
    };
    el().w_full()
        .h_full()
        .fill(BG)
        .child(backdrop)
        .child(top_bar(s))
        .child(
            col()
                .key("g-scroll")
                .pin(Some(0.0), Some(GALLERY_TOP), Some(0.0), Some(0.0))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .pl(PAGE_X)
                        .pb(PAGE_X)
                        .gap(40.0)
                        .child(
                            row()
                                .w_full()
                                .gap(44.0)
                                .items_start()
                                .child(controls_column(s))
                                .child(page_column(s))
                                .child(art_column(s))
                                .child(icons_column()),
                        )
                        .child(floating_column(s))
                        .child(
                            row()
                                .w_full()
                                .gap(44.0)
                                .items_start()
                                .child(open_rows_column(s))
                                .child(store_pieces(s)),
                        )
                        .child(crate::media::gallery_media::<Gallery>()),
                ),
        )
        .child(
            text(match s.ground {
                GalleryGround::Void => "Over Void",
                GalleryGround::Art => "Over game art",
            })
            .font(type_section())
            .color(crate::tokens::fg_on_art_faint())
            .pin(None, None, Some(28.0), Some(14.0)),
        )
        .key("g-root")
}
