use crate::art::{CoverTile, art_selection};
use crate::focus::focus_rings;
use crate::material::{Ground, Material, material};
use crate::tokens::{
    ART_RING_GAP, ART_RING_WIDTH, CONTROL_GAP, DISABLED_ALPHA, FG, MOTION_IN, MOTION_OUT, PAGE_X,
    PRESS_SCALE, RADIUS_COVER, RADIUS_FIELD, RADIUS_PILL, RADIUS_SMALL, ROW_PRESS_SCALE, TOP_BAR_H,
    art_ring, fg_on_art, fg_secondary, fg_tertiary, hairline, hover_fill, placeholder_fill,
    pressed_fill, scaled, scrim_fill, selected_fill, type_control, type_detail, type_display,
    type_row_title, type_section,
};
use rune::{Color, Cursor, El, Live, ScrollPos, TextStyle, col, el, row, text};
use std::cell::RefCell;
use std::collections::HashMap;

pub const MEDIA_TILE_GAP: f32 = 22.0;
pub const MEDIA_TILE_PLAY: f32 = 36.0;
pub const MEDIA_TILE_INSET: f32 = 10.0;
pub const MEDIA_TILE_CAPTION_GAP: f32 = 10.0;
pub const MEDIA_ROW_H: f32 = 48.0;
pub const MEDIA_ROW_TALL_H: f32 = 56.0;
pub const MEDIA_ROW_OPEN_H: f32 = 64.0;
pub const MEDIA_ROW_PAD_X: f32 = 12.0;
pub const MEDIA_ROW_GAP: f32 = 14.0;
pub const MEDIA_THUMB: f32 = 36.0;
pub const MEDIA_THUMB_OPEN: f32 = 44.0;
pub const MEDIA_LEAD_W: f32 = 28.0;
pub const MEDIA_TIME_W: f32 = 48.0;
pub const MEDIA_ACTIONS_W: f32 = 76.0;
pub const MEDIA_COLUMN_MIN_W: f32 = 420.0;
pub const MEDIA_LIST_HEAD_H: f32 = 34.0;
pub const MEDIA_LIST_MAX_W: f32 = 1080.0;
pub const MEDIA_GLYPH: f32 = 16.0;
pub const MEDIA_GLASS_REVEAL: f32 = 28.0;

fn media_glass_live(key: &str) -> Live<f32> {
    thread_local! {
        static LIVES: RefCell<HashMap<String, Live<f32>>> = RefCell::new(HashMap::new());
    }
    LIVES.with(|cell| {
        let mut map = cell.borrow_mut();
        if map.len() > 64 && !map.contains_key(key) {
            map.clear();
        }
        map.entry(key.to_owned())
            .or_insert_with(|| Live::new(0.0))
            .clone()
    })
}

pub fn glass_under_tracker(key: &str) -> impl Fn(ScrollPos) + 'static {
    let glass = media_glass_live(key);
    move |at: ScrollPos| {
        glass.set((at.offset[1] / MEDIA_GLASS_REVEAL).clamp(0.0, 1.0));
    }
}

pub fn glass_under(key: &str, scrolled: bool) -> El {
    let live = media_glass_live(key);
    if !scrolled {
        live.snap(0.0);
    }
    material(
        el().key(format!("{key}-glass"))
            .pin(Some(-PAGE_X), Some(-TOP_BAR_H), Some(-PAGE_X), Some(0.0))
            .inert()
            .a11y_hidden(),
        Material::Header,
        Ground::Art,
    )
    .child(
        el().pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(1.0)
            .fill(hairline()),
    )
    .live_opacity(live.smooth(MOTION_IN))
}

pub fn item_art_size(window_w: f32, window_h: f32) -> f32 {
    (window_w * 0.24)
        .min(window_h * 0.42)
        .clamp(220.0, 460.0)
        .round()
}

pub fn type_item_title(window_w: f32) -> TextStyle {
    let display = type_display();
    let size = scaled((window_w * 0.034).clamp(40.0, 54.0));
    let ratio = size / display.size;
    TextStyle {
        size,
        line_height: size * 1.05,
        tracking: display.tracking * ratio,
        ..display
    }
}

pub fn playing_bars(color: Color) -> El {
    row()
        .size(MEDIA_GLYPH, MEDIA_GLYPH)
        .gap(2.5)
        .items_end()
        .justify_center()
        .pb(1.5)
        .a11y_hidden()
        .children([7.0, 13.0, 9.0].map(|h| el().w(3.0).h(h).radius(1.5).fill(color)))
}

pub fn section_action(key: impl Into<String>, words: impl Into<String>, name: String) -> El {
    let node = row()
        .key(key.into())
        .role("button")
        .label(name)
        .h(28.0)
        .mr(-CONTROL_GAP)
        .px(CONTROL_GAP)
        .center_y()
        .radius(RADIUS_PILL)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .hover_group()
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(MOTION_IN, MOTION_OUT)
        .motion(MOTION_OUT);
    let ink = if Ground::current().is_art() {
        fg_on_art()
    } else {
        fg_secondary()
    };
    focus_rings(node, RADIUS_PILL).child(
        text(words.into())
            .font(type_section())
            .color(ink)
            .group_color(FG),
    )
}

pub fn art_tile_fill(glyph: El) -> El {
    el().w_full()
        .h_full()
        .radius(RADIUS_SMALL)
        .fill(placeholder_fill())
        .center()
        .child(glyph)
}

pub struct MediaTile {
    key: String,
    title: String,
    art: El,
    width: f32,
    round: bool,
    selected: bool,
    meta: Option<String>,
    meta_strong: bool,
    badge: Option<El>,
    play: Option<El>,
    more: Option<El>,
}

impl MediaTile {
    pub fn new(key: impl Into<String>, title: impl Into<String>, art: El, width: f32) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            art,
            width,
            round: false,
            selected: false,
            meta: None,
            meta_strong: false,
            badge: None,
            play: None,
            more: None,
        }
    }

    pub fn round(mut self, round: bool) -> Self {
        self.round = round;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        let meta = meta.into();
        self.meta = (!meta.is_empty()).then_some(meta);
        self
    }

    pub fn meta_strong(mut self, strong: bool) -> Self {
        self.meta_strong = strong;
        self
    }

    pub fn badge(mut self, badge: Option<El>) -> Self {
        self.badge = badge;
        self
    }

    pub fn play(mut self, play: El) -> Self {
        self.play = Some(play);
        self
    }

    pub fn more(mut self, more: Option<El>) -> Self {
        self.more = more;
        self
    }

    pub fn build_with(
        self,
        art_wire: impl FnOnce(El) -> El,
        caption_wire: impl FnOnce(El) -> El,
    ) -> El {
        let w = self.width;
        let radius = if self.round {
            RADIUS_PILL
        } else {
            RADIUS_COVER
        };
        let mut tile = if self.round {
            let surface = el()
                .key(self.key.clone())
                .role("button")
                .label(self.title.clone())
                .w_full()
                .h_full()
                .radius(radius)
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
                .child(self.art.w_full().h_full());
            let node = el()
                .key(format!("{}-tile", self.key))
                .role("group")
                .label(self.title.clone())
                .size(w, w)
                .radius(radius)
                .hover_group()
                .hover_motion(MOTION_IN, MOTION_OUT)
                .child(focus_rings(art_wire(surface), radius))
                .child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .radius(radius)
                        .outline(ART_RING_WIDTH, ART_RING_GAP, art_ring())
                        .group_opacity(if self.selected { 1.0 } else { 0.0 }, 1.0)
                        .inert()
                        .a11y_hidden(),
                );
            art_selection(node, self.selected)
        } else {
            CoverTile::new(self.key.clone(), self.title.clone(), self.art)
                .width(w)
                .ratio(1.0)
                .veil(false)
                .selected(self.selected)
                .hover_ring(true)
                .build_with(art_wire)
        };
        if let Some(badge) = self.badge {
            tile = tile.child(
                el().pin(Some(MEDIA_TILE_INSET), None, None, Some(MEDIA_TILE_INSET))
                    .inert()
                    .a11y_hidden()
                    .child(badge),
            );
        }
        if let Some(play) = self.play {
            tile = tile.child(
                el().pin(None, None, Some(MEDIA_TILE_INSET), Some(MEDIA_TILE_INSET))
                    .group_opacity(0.0, 1.0)
                    .child(play),
            );
        }
        if let Some(more) = self.more {
            tile = tile.child(
                el().pin(None, Some(MEDIA_TILE_INSET), Some(MEDIA_TILE_INSET), None)
                    .group_opacity(0.0, 1.0)
                    .child(more),
            );
        }
        let quiet = if Ground::current().is_art() {
            fg_on_art()
        } else {
            fg_tertiary()
        };
        let round = self.round;
        let fitted = |line: El| {
            if round {
                line.max_w(w).truncate()
            } else {
                line.w_full().truncate()
            }
        };
        let mut caption = col()
            .a11y_hidden()
            .w_full()
            .min_w(0.0)
            .mt(MEDIA_TILE_CAPTION_GAP)
            .gap(2.0)
            .child(fitted(text(self.title).font(type_row_title()).color(FG)));
        if round {
            caption = caption.items_center();
        }
        caption = caption.children(self.meta.map(|meta| {
            fitted(
                text(meta)
                    .font(type_detail())
                    .color(if self.meta_strong { FG } else { quiet }),
            )
        }));
        col()
            .key(format!("{}-media", self.key))
            .w(w)
            .child(tile)
            .child(caption_wire(caption))
    }
}

pub fn playing_badge() -> El {
    el().size(MEDIA_TILE_PLAY - 2.0, MEDIA_TILE_PLAY - 2.0)
        .radius(RADIUS_PILL)
        .fill(scrim_fill())
        .center()
        .child(playing_bars(FG))
}

pub struct MediaRow {
    key: String,
    label: String,
    lead: Option<El>,
    title: String,
    tag: Option<El>,
    aside: Option<El>,
    sub: Option<El>,
    columns: Vec<El>,
    trailing: Vec<El>,
    height: f32,
    selected: bool,
    divider: bool,
    disabled: bool,
    checked: Option<bool>,
}

impl MediaRow {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            key: key.into(),
            label: title.clone(),
            lead: None,
            title,
            tag: None,
            aside: None,
            sub: None,
            columns: Vec::new(),
            trailing: Vec::new(),
            height: MEDIA_ROW_TALL_H,
            selected: false,
            divider: true,
            disabled: false,
            checked: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn lead(mut self, lead: El) -> Self {
        self.lead = Some(lead);
        self
    }

    pub fn tag(mut self, tag: Option<El>) -> Self {
        self.tag = tag;
        self
    }

    pub fn aside(mut self, aside: Option<El>) -> Self {
        self.aside = aside;
        self
    }

    pub fn second_line(mut self, sub: Option<El>) -> Self {
        self.sub = sub;
        self
    }

    pub fn sub_text(self, words: impl Into<String>) -> Self {
        let words = words.into();
        let line = (!words.is_empty()).then(|| media_detail(words));
        self.second_line(line)
    }

    pub fn column(mut self, column: El) -> Self {
        self.columns.push(column);
        self
    }

    pub fn trailing(mut self, node: El) -> Self {
        self.trailing.push(node);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn passive(self) -> El {
        self.assemble(None::<fn(El) -> El>)
    }

    pub fn build_with(self, wire: impl FnOnce(El) -> El) -> El {
        self.assemble(Some(wire))
    }

    fn assemble(self, wire: Option<impl FnOnce(El) -> El>) -> El {
        let height = scaled(self.height).max(self.height);
        let mut title = row().w_full().min_w(0.0).gap(CONTROL_GAP).center_y().child(
            text(self.title)
                .font(type_row_title())
                .color(FG)
                .min_w(0.0)
                .truncate(),
        );
        let aside = self
            .aside
            .map(|line| row().w(0.0).grow(1.0).min_w(0.0).child(line));
        title = title.children(self.tag).children(aside);
        let words = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(title)
            .children(self.sub);
        let mut node = row()
            .key(self.key)
            .w_full()
            .h(height)
            .px(MEDIA_ROW_PAD_X)
            .gap(MEDIA_ROW_GAP)
            .center_y()
            .radius(RADIUS_FIELD)
            .hover_group()
            .hover_motion(MOTION_IN, MOTION_OUT);
        if self.selected {
            node = node.fill(selected_fill());
        }
        if let Some(on) = self.checked {
            node = node.checked(on);
        }
        if let Some(wire) = wire {
            node = node.role("button").label(self.label);
            if self.disabled {
                node = node
                    .disabled(true)
                    .focusable(false)
                    .cursor(Cursor::NotAllowed);
            } else {
                node = focus_rings(
                    wire(
                        node.focusable(true)
                            .hit()
                            .cursor(Cursor::Pointer)
                            .press_on_down()
                            .press_scale(ROW_PRESS_SCALE)
                            .hover(hover_fill())
                            .press(pressed_fill())
                            .motion(MOTION_OUT),
                    ),
                    RADIUS_FIELD,
                );
            }
        }
        if self.divider && !self.selected {
            node = node.child(
                el().pin(
                    Some(MEDIA_ROW_PAD_X),
                    None,
                    Some(MEDIA_ROW_PAD_X),
                    Some(0.0),
                )
                .h(1.0)
                .fill(hairline())
                .group_opacity(1.0, 0.0)
                .a11y_hidden(),
            );
        }
        let node = node
            .children(self.lead)
            .child(words)
            .children(self.columns)
            .children(self.trailing);
        if self.disabled {
            node.dim(DISABLED_ALPHA)
        } else {
            node
        }
    }
}

pub fn media_detail(words: impl Into<String>) -> El {
    let ink = if Ground::current().is_art() {
        fg_on_art()
    } else {
        fg_tertiary()
    };
    text(words.into())
        .font(type_detail())
        .color(ink)
        .w_full()
        .truncate()
}

pub fn media_link(
    key: impl Into<String>,
    words: impl Into<String>,
    name: impl Into<String>,
    style: TextStyle,
    ink: Color,
) -> El {
    let node = row()
        .key(key.into())
        .role("link")
        .label(name.into())
        .min_w(0.0)
        .min_h(24.0)
        .mx(-4.0)
        .px(4.0)
        .radius(RADIUS_SMALL)
        .center_y()
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .hover(hover_fill())
        .hover_alone()
        .press(pressed_fill())
        .hover_motion(MOTION_IN, MOTION_OUT)
        .motion(MOTION_OUT);
    focus_rings(node, RADIUS_SMALL).child(text(words.into()).font(style).color(ink).truncate())
}

pub fn media_list_head(first: &str, columns: Vec<El>) -> El {
    let ink = if Ground::current().is_art() {
        fg_on_art()
    } else {
        fg_tertiary()
    };
    let font = TextStyle {
        weight: 600.0,
        ..type_detail()
    };
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .h(MEDIA_LIST_HEAD_H)
                .px(MEDIA_ROW_PAD_X)
                .gap(MEDIA_ROW_GAP)
                .center_y()
                .child(
                    el().w(MEDIA_LEAD_W)
                        .center()
                        .child(text(first.to_owned()).font(font).color(ink)),
                )
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .child(text("Title").font(font).color(ink)),
                )
                .children(columns),
        )
        .child(crate::layout::divider_strong())
}

pub fn gallery_media<S: 'static>() -> El {
    let tile = MediaTile::new(
        "g-media-tile",
        "Underworld Sessions",
        art_tile_fill(el()),
        148.0,
    )
    .meta("Ember Foundry")
    .badge(Some(playing_badge()))
    .build_with(|art| art, |caption| caption);
    let round = MediaTile::new("g-media-round", "Ember Foundry", art_tile_fill(el()), 148.0)
        .round(true)
        .meta("Artist")
        .build_with(|art| art, |caption| caption);
    let song = |key: &'static str, title: &'static str, selected: bool| {
        MediaRow::new(key, title)
            .height(MEDIA_ROW_H)
            .selected(selected)
            .lead(el().w(MEDIA_LEAD_W).center().child(if selected {
                playing_bars(FG)
            } else {
                text("3").font(type_control()).color(fg_tertiary())
            }))
            .trailing(
                row()
                    .w(MEDIA_TIME_W)
                    .justify_end()
                    .child(text("3:58").font(type_detail()).color(fg_tertiary())),
            )
            .build_with(|row| row.on_press(|_: &mut S| {}))
    };
    col()
        .key("g-col-media")
        .w(520.0)
        .gap(CONTROL_GAP * 2.0)
        .child(crate::layout::section_head(
            "Media",
            Some(section_action(
                "g-media-all",
                "See all",
                "See all media".into(),
            )),
        ))
        .child(
            row()
                .gap(MEDIA_TILE_GAP)
                .items_start()
                .child(tile)
                .child(round),
        )
        .child(
            col()
                .w_full()
                .child(media_list_head("#", Vec::new()))
                .child(song("g-media-row", "Moonlit Erebus", false))
                .child(song("g-media-row-playing", "Silver Path", true)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::BG;
    use rune::{Cx, Env, Runtime};

    fn view(_: &u32, _: &mut Cx<u32>) -> El {
        el().w_full()
            .h_full()
            .fill(BG)
            .padding(40.0)
            .child(gallery_media::<u32>())
    }

    #[test]
    fn media_rows_are_open_and_the_playing_row_is_filled() {
        let mut rt = Runtime::new(0, view, (700.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        let resting = rt.presented("g-media-row").expect("row").0;
        let playing = rt.presented("g-media-row-playing").expect("playing row").0;
        assert_eq!(resting[3], MEDIA_ROW_H);
        assert!((playing[1] - (resting[1] + resting[3])).abs() < 0.5);
        for key in [
            "g-media-tile",
            "g-media-round",
            "g-media-row",
            "g-media-all",
        ] {
            let info = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                info.label.as_deref().is_some_and(|l| !l.is_empty()),
                "{key}"
            );
        }
        let art = rt.presented("g-media-tile-tile").expect("square tile").0;
        assert_eq!((art[2], art[3]), (148.0, 148.0));
    }

    #[test]
    fn item_art_follows_the_smaller_window_axis() {
        assert_eq!(item_art_size(1280.0, 800.0), 307.0);
        assert_eq!(item_art_size(1920.0, 1080.0), 454.0);
        assert_eq!(item_art_size(800.0, 500.0), 220.0);
        assert!(type_item_title(1280.0).size >= 40.0);
        assert!(type_item_title(4000.0).size <= type_display().size);
    }
}
