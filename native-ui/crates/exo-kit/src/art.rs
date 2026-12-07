use crate::focus::focus_rings_at;
use crate::tokens::{
    AMBIENT_TEXT_CAP, ART_RING_GAP, ART_RING_WIDTH, BG, CONTROL_GAP, COVER_GRID_SCALE, COVER_LIFT,
    COVER_LIFT_SCALE, COVER_RATIO, FG, FOCUS_RING_OFFSET, HERO_SHADE_BLUR, HERO_SHADE_PAD,
    MOTION_ART_FADE, MOTION_IN, MOTION_OUT, PAGE_X, RADIUS_COVER, SHELF_EDGE_FADE, SHELF_GAP,
    SHELF_MAX_COVER_H, SHELF_ROOM_BOTTOM, SHELF_ROOM_TOP, SHELF_ROOM_X, TRANSPARENT, art_ring,
    cover_veil, fg_on_art, motion_reduced, placeholder_fill, shadow_contact, shadow_cover_lifted,
    type_body, type_detail, type_display, type_row_title,
};
use rune::color::srgb_encode;
use rune::{Anim, Cursor, El, Pixels, Shadow, SurfaceFit, Tx, col, el, row, text};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

pub fn art_selection(node: El, selected: bool) -> El {
    if selected {
        node.outline(ART_RING_WIDTH, ART_RING_GAP, art_ring())
    } else {
        node
    }
}

pub fn art_image(art: Option<&Pixels>, radius: f32) -> El {
    let base = el().w_full().h_full().radius(radius).clip_rounded(radius);
    match art {
        Some(px) => base.pixels_fit(px, SurfaceFit::Fill),
        None => base.fill(placeholder_fill()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lift {
    Deck,
    Grid,
}

pub struct CoverTile {
    key: String,
    title: String,
    art: El,
    width: f32,
    ratio: f32,
    selected: bool,
    lift: Lift,
    veil: bool,
    meta: Option<String>,
    play: Option<El>,
    label: Option<String>,
    picked: Option<bool>,
    hover_ring: bool,
    offset_x: f32,
}

impl CoverTile {
    pub fn new(key: impl Into<String>, title: impl Into<String>, art: El) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            art,
            width: 150.0,
            ratio: COVER_RATIO,
            selected: false,
            lift: Lift::Grid,
            veil: true,
            meta: None,
            play: None,
            label: None,
            picked: None,
            hover_ring: false,
            offset_x: 0.0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn lift(mut self, lift: Lift) -> Self {
        self.lift = lift;
        self
    }

    pub fn veil(mut self, veil: bool) -> Self {
        self.veil = veil;
        self
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn play(mut self, play: El) -> Self {
        self.play = Some(play);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn picked(mut self, picked: Option<bool>) -> Self {
        self.picked = picked;
        self
    }

    pub fn hover_ring(mut self, on: bool) -> Self {
        self.hover_ring = on;
        self
    }

    pub fn offset_x(mut self, dx: f32) -> Self {
        self.offset_x = dx;
        self
    }

    pub fn build(self) -> El {
        self.assemble(|surface| surface)
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        self.assemble(|surface| surface.on_press(f))
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        self.assemble(|surface| surface.on_press_tx(f))
    }

    pub fn build_with(self, wire: impl FnOnce(El) -> El) -> El {
        self.assemble(wire)
    }

    fn assemble(self, wire: impl FnOnce(El) -> El) -> El {
        let h = self.width * self.ratio;
        let (scale, dy, origin) = match (self.selected, self.lift) {
            (false, _) => (1.0, 0.0, (0.5, 0.5)),
            (true, Lift::Deck) => (COVER_LIFT_SCALE, -COVER_LIFT, (0.0, 1.0)),
            (true, Lift::Grid) => (COVER_GRID_SCALE, 0.0, (0.5, 0.5)),
        };
        let shadow = if self.selected {
            Shadow {
                y: 18.0,
                blur: 40.0,
                color: shadow_cover_lifted(),
                ..Shadow::default()
            }
        } else {
            Shadow {
                y: 10.0,
                blur: 30.0,
                color: shadow_contact(),
                ..Shadow::default()
            }
        };
        let mut veil_layer = None;
        if self.veil {
            let caption = col()
                .pin(Some(14.0), None, Some(14.0), Some(14.0))
                .child(
                    text(self.title.clone())
                        .font(type_row_title())
                        .color(FG)
                        .w_full()
                        .wrap(),
                )
                .children(self.meta.clone().map(|m| {
                    text(m)
                        .font(type_detail())
                        .color(fg_on_art())
                        .mt(4.0)
                        .truncate()
                }))
                .children(self.play.map(|p| el().w_full().mt(12.0).child(p)));
            veil_layer = Some(
                el().key(format!("{}-veil", self.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(RADIUS_COVER)
                    .clip_rounded(RADIUS_COVER)
                    .linear_gradient(
                        std::f32::consts::PI,
                        [
                            (0.0, TRANSPARENT),
                            (0.38, TRANSPARENT),
                            (0.92, cover_veil()),
                        ],
                    )
                    .group_opacity(
                        if self.selected && self.lift == Lift::Grid {
                            1.0
                        } else {
                            0.0
                        },
                        1.0,
                    )
                    .child(caption),
            );
        }
        let hover_ring = (self.hover_ring && !self.selected).then(|| {
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(RADIUS_COVER)
                .outline(ART_RING_WIDTH, ART_RING_GAP, art_ring())
                .group_opacity(0.0, 1.0)
                .inert()
                .a11y_hidden()
        });
        let ring_at = if self.selected {
            ART_RING_GAP + ART_RING_WIDTH + FOCUS_RING_OFFSET
        } else {
            ART_RING_GAP
        };
        let mut surface = el()
            .key(self.key.clone())
            .role("button")
            .label(self.label.unwrap_or_else(|| self.title.clone()))
            .w_full()
            .h_full()
            .radius(RADIUS_COVER)
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .child(self.art.w_full().h_full());
        if let Some(on) = self.picked {
            surface = surface.checked(on);
        }
        let surface = focus_rings_at(wire(surface), RADIUS_COVER, ring_at);
        let tile = el()
            .key(format!("{}-tile", self.key))
            .role("group")
            .label(self.title)
            .size(self.width, h)
            .radius(RADIUS_COVER)
            .hover_group()
            .hover_motion(MOTION_IN, MOTION_OUT)
            .box_shadow(shadow)
            .origin(origin.0, origin.1)
            .scale(scale)
            .offset(self.offset_x, dy)
            .motion(MOTION_IN)
            .offset_motion(MOTION_IN)
            .child(surface)
            .children(veil_layer)
            .children(hover_ring);
        art_selection(tile, self.selected)
    }
}

pub fn shelf_room(cover_h: f32) -> (f32, f32) {
    let ring = ART_RING_GAP + ART_RING_WIDTH;
    let top = COVER_LIFT + cover_h * (COVER_LIFT_SCALE - 1.0) + ring;
    (top.ceil(), ring)
}

pub fn shelf(key: impl Into<String>, items: Vec<El>) -> El {
    let (top, ring) = shelf_room(SHELF_MAX_COVER_H);
    row()
        .key(key)
        .w_full()
        .gap(SHELF_GAP)
        .items_end()
        .pt(top)
        .pb(ring)
        .pr(PAGE_X)
        .children(items)
}

pub fn meta_line(parts: &[(&str, bool)]) -> El {
    let groups: Vec<Vec<(String, bool)>> = parts
        .iter()
        .map(|(part, strong)| vec![(part.to_string(), *strong)])
        .collect();
    meta_spans(&groups)
}

pub fn meta_spans(groups: &[Vec<(String, bool)>]) -> El {
    let mut r = row().gap(0.0).center_y().flex_wrap();
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            r = r.child(text("·").font(type_body()).color(fg_on_art()).mx(9.0));
        }
        let mut words = row().gap(0.0).center_y();
        for (part, strong) in group {
            words = words.child(
                text(part.clone())
                    .font(if *strong {
                        rune::TextStyle {
                            weight: 600.0,
                            ..type_body()
                        }
                    } else {
                        type_body()
                    })
                    .color(if *strong { FG } else { fg_on_art() }),
            );
        }
        r = r.child(words);
    }
    r
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroStage {
    pub block_h: f32,
    pub art_h: f32,
    pub logo_w: f32,
    pub logo_h: f32,
}

impl HeroStage {
    pub fn featured(window_w: f32, window_h: f32) -> Self {
        Self {
            block_h: (window_h * 0.47).clamp(380.0, 560.0),
            art_h: (window_h * 0.58).clamp(500.0, 640.0),
            logo_w: (window_w * 0.24).clamp(300.0, 440.0),
            logo_h: (window_h * 0.14).clamp(104.0, 170.0),
        }
    }

    pub fn item(window_w: f32, window_h: f32) -> Self {
        Self {
            block_h: (window_h * 0.52).clamp(410.0, 600.0),
            art_h: (window_h * 0.64).clamp(500.0, 700.0),
            logo_w: (window_w * 0.21).clamp(240.0, 400.0),
            logo_h: (window_h * 0.14).clamp(92.0, 170.0),
        }
    }
}

pub fn cover_min_w(window_w: f32) -> f32 {
    (window_w * 0.10).clamp(150.0, 210.0)
}

pub fn shot_min_w(window_w: f32) -> f32 {
    (window_w * 0.15).clamp(200.0, 300.0)
}

pub fn track_room(track: El, strip: El) -> El {
    track
        .px(SHELF_ROOM_X)
        .pt(SHELF_ROOM_TOP)
        .pb(SHELF_ROOM_BOTTOM)
        .mx(-SHELF_ROOM_X)
        .mt(-SHELF_ROOM_TOP)
        .mb(-SHELF_ROOM_BOTTOM)
        .clip_fade_linear(SHELF_EDGE_FADE, 0.0, SHELF_EDGE_FADE, 0.0)
        .child(strip)
}

pub fn fill_columns(width: f32, min_w: f32, gap: f32) -> (usize, f32) {
    let width = width.max(1.0);
    let count = (((width + gap) / (min_w + gap)).floor() as usize).max(1);
    let each = (width - (count - 1) as f32 * gap) / count as f32;
    (count, each.max(1.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtTone {
    pub haze: f32,
    pub text: f32,
    pub floor: f32,
}

impl ArtTone {
    pub const BRIGHTEST: Self = Self {
        haze: 255.0,
        text: 255.0,
        floor: 255.0,
    };
}

const TONE_CACHE: usize = 64;
const GRID_COLUMNS: usize = 64;
const GRID_ROWS: usize = 36;

#[derive(Clone, Debug)]
pub struct ArtGrid {
    columns: usize,
    rows: usize,
    aspect: (f32, f32),
    cells: Rc<[[f32; 3]]>,
}

impl ArtGrid {
    pub fn mean(
        &self,
        rect: [f32; 4],
        anchor: (f32, f32),
        point: (f32, f32),
        reach: f32,
    ) -> [f32; 3] {
        let [x, y, w, h] = rect;
        let scale = (w / self.aspect.0).max(h / self.aspect.1);
        let drawn = (self.aspect.0 * scale, self.aspect.1 * scale);
        let origin = (x + (w - drawn.0) * anchor.0, y + (h - drawn.1) * anchor.1);
        let cell = |at: f32, from: f32, span: f32, count: usize| {
            (((at - from) / span * count as f32).floor().max(0.0) as usize).min(count - 1)
        };
        let across = cell(point.0 - reach, origin.0, drawn.0, self.columns)
            ..=cell(point.0 + reach, origin.0, drawn.0, self.columns);
        let down = cell(point.1 - reach, origin.1, drawn.1, self.rows)
            ..=cell(point.1 + reach, origin.1, drawn.1, self.rows);
        let mut sum = [0.0_f32; 3];
        let mut count = 0.0_f32;
        for row in down {
            for column in across.clone() {
                let colour = self.cells[row * self.columns + column];
                sum = std::array::from_fn(|i| sum[i] + colour[i]);
                count += 1.0;
            }
        }
        sum.map(|v| v / count.max(1.0))
    }
}
const HAZE_SATURATION: f32 = 1.35;
const FLOOR_FROM: f32 = 0.4;
const LOCKUP_TO: f32 = 0.65;
const SAMPLE_EVERY_PIXEL_TO: usize = 256;

struct Recent<K, V> {
    held: VecDeque<(K, V)>,
}

impl<K: PartialEq, V: Clone> Recent<K, V> {
    const fn new() -> Self {
        Self {
            held: VecDeque::new(),
        }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        let at = self.held.iter().position(|(held, _)| held == key)?;
        let entry = self.held.remove(at)?;
        let value = entry.1.clone();
        self.held.push_back(entry);
        Some(value)
    }

    fn put(&mut self, key: K, value: V, room: usize) {
        while self.held.len() >= room.max(1) {
            self.held.pop_front();
        }
        self.held.push_back((key, value));
    }
}

type Measured = Recent<(u64, u64), (ArtTone, ArtGrid)>;

fn measured(art: &Pixels) -> Option<(ArtTone, ArtGrid)> {
    thread_local! {
        static ART: RefCell<Measured> = const { RefCell::new(Measured::new()) };
    }
    let signature = art.signature();
    if let Some(known) = ART.with(|art| art.borrow_mut().get(&signature)) {
        return Some(known);
    }
    let (width, height, rgba) = art.to_rgba8();
    let (width, height) = (width as usize, height as usize);
    let known = (
        measure_tone(width, height, &rgba)?,
        measure_grid(width, height, &rgba)?,
    );
    ART.with(|art| art.borrow_mut().put(signature, known.clone(), TONE_CACHE));
    Some(known)
}

pub fn art_tone(art: &Pixels) -> ArtTone {
    measured(art).map_or(ArtTone::BRIGHTEST, |(tone, _)| tone)
}

pub fn art_grid(art: &Pixels) -> Option<ArtGrid> {
    measured(art).map(|(_, grid)| grid)
}

fn measure_grid(width: usize, height: usize, rgba: &[u8]) -> Option<ArtGrid> {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return None;
    }
    let (columns, rows) = (GRID_COLUMNS.min(width), GRID_ROWS.min(height));
    let under = srgb_encode(BG.r) * 255.0;
    let mut sums = vec![[0.0_f32; 4]; columns * rows];
    let step = if width > SAMPLE_EVERY_PIXEL_TO { 2 } else { 1 };
    for y in (0..height).step_by(step) {
        for x in (0..width).step_by(step) {
            let px = &rgba[(y * width + x) * 4..][..4];
            let alpha = f32::from(px[3]) / 255.0;
            let cell = &mut sums[y * rows / height * columns + x * columns / width];
            for (sum, value) in cell.iter_mut().zip(&px[..3]) {
                *sum += alpha * f32::from(*value) + (1.0 - alpha) * under;
            }
            cell[3] += 1.0;
        }
    }
    let cells = sums
        .iter()
        .map(|cell| {
            let count = cell[3].max(1.0);
            [cell[0] / count, cell[1] / count, cell[2] / count]
        })
        .collect();
    Some(ArtGrid {
        columns,
        rows,
        aspect: (width as f32, height as f32),
        cells,
    })
}

fn measure_tone(width: usize, height: usize, rgba: &[u8]) -> Option<ArtTone> {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return None;
    }
    let under = srgb_encode(BG.r) * 255.0;
    let peak = |columns: usize, rows: usize, from: f32, to_x: f32, saturation: f32| {
        let (columns, rows) = (columns.min(width), rows.min(height));
        let mut sums = vec![[0.0_f32; 4]; columns * rows];
        let step = if width > SAMPLE_EVERY_PIXEL_TO { 2 } else { 1 };
        for y in ((height as f32 * from) as usize..height).step_by(step) {
            for x in (0..(width as f32 * to_x).ceil() as usize).step_by(step) {
                let px = &rgba[(y * width + x) * 4..][..4];
                let alpha = f32::from(px[3]) / 255.0;
                let cell = &mut sums[y * rows / height * columns + x * columns / width];
                for (sum, value) in cell.iter_mut().zip(&px[..3]) {
                    *sum += alpha * f32::from(*value) + (1.0 - alpha) * under;
                }
                cell[3] += 1.0;
            }
        }
        sums.iter()
            .filter(|cell| cell[3] > 0.0)
            .map(|cell| {
                let rgb = [cell[0] / cell[3], cell[1] / cell[3], cell[2] / cell[3]];
                let grey = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                rgb.iter()
                    .map(|v| (grey + (v - grey) * saturation).clamp(0.0, 255.0))
                    .fold(0.0, f32::max)
            })
            .fold(0.0, f32::max)
    };
    Some(ArtTone {
        haze: peak(8, 5, 0.0, 1.0, HAZE_SATURATION),
        text: peak(32, 18, 0.0, LOCKUP_TO, 1.0),
        floor: peak(32, 18, FLOOR_FROM, 1.0, 1.0),
    })
}

pub fn shade_for(peak: f32, cap: f32) -> f32 {
    let under = srgb_encode(BG.r) * 255.0;
    if peak <= cap {
        0.0
    } else {
        ((peak - cap) / (peak - under)).clamp(0.0, 1.0)
    }
}

pub fn hero_shade(key: &str, alpha: f32) -> El {
    el().key(format!("{key}-shade"))
        .pin(
            Some(-HERO_SHADE_PAD),
            Some(-HERO_SHADE_PAD),
            Some(-HERO_SHADE_PAD),
            Some(-HERO_SHADE_PAD),
        )
        .radius(HERO_SHADE_PAD)
        .fill(BG)
        .blur(HERO_SHADE_BLUR)
        .cache()
        .opacity(alpha.clamp(0.0, 1.0))
        .opacity_motion(if motion_reduced() {
            Anim::INSTANT
        } else {
            MOTION_ART_FADE.into()
        })
        .inert()
        .a11y_hidden()
}

pub struct AmbientHero {
    key: String,
    title: String,
    kicker: Option<El>,
    logo: Option<El>,
    meta: Option<El>,
    meta_gap: f32,
    action_gap: f32,
    actions: Vec<El>,
    footer: Vec<El>,
    shade: f32,
}

impl AmbientHero {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            kicker: None,
            logo: None,
            meta: None,
            meta_gap: 20.0,
            action_gap: 22.0,
            actions: Vec::new(),
            footer: Vec::new(),
            shade: 0.0,
        }
    }

    pub fn over(mut self, art: Option<&Pixels>) -> Self {
        self.shade = art.map_or(0.0, |art| shade_for(art_tone(art).text, AMBIENT_TEXT_CAP));
        self
    }

    pub fn shade(mut self, alpha: f32) -> Self {
        self.shade = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn footer(mut self, line: El) -> Self {
        self.footer.push(line);
        self
    }

    pub fn kicker(mut self, kicker: El) -> Self {
        self.kicker = Some(kicker);
        self
    }

    pub fn gaps(mut self, meta: f32, actions: f32) -> Self {
        self.meta_gap = meta;
        self.action_gap = actions;
        self
    }

    pub fn logo(mut self, logo: El) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn logo_pixels(self, logo: &Pixels, max_w: f32, max_h: f32) -> Self {
        let el = el()
            .w(max_w)
            .h(max_h)
            .pixels_fit(logo, SurfaceFit::Fit)
            .surface_anchor(rune::Align::Start, rune::Align::End);
        self.logo(el)
    }

    pub fn meta(mut self, meta: El) -> Self {
        self.meta = Some(meta);
        self
    }

    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    pub fn build(self) -> El {
        let head = match self.logo {
            Some(logo) => logo.label(self.title).role("heading"),
            None => text(self.title)
                .font(type_display())
                .color(FG)
                .role("heading")
                .max_w(760.0)
                .wrap(),
        };
        let meta_gap = self.meta_gap;
        let action_gap = self.action_gap;
        let scrim = hero_shade(&self.key, self.shade);
        col()
            .key(self.key)
            .child(scrim)
            .children(self.kicker.map(|k| el().mb(14.0).child(k)))
            .child(head)
            .children(self.meta.map(|m| col().mt(meta_gap).child(m)))
            .children((!self.actions.is_empty()).then(|| {
                row()
                    .mt(action_gap)
                    .gap(CONTROL_GAP)
                    .center_y()
                    .flex_wrap()
                    .children(self.actions)
            }))
            .children(self.footer)
    }
}

pub fn art_placeholder() -> El {
    el().w_full().h_full().fill(placeholder_fill())
}

pub fn ring_rect<S: 'static>(rt: &rune::Runtime<S>, key: &str) -> Option<([f32; 4], [f32; 4])> {
    let (tile, _) = rt.presented(key)?;
    let (cx, cy) = (tile[0] + tile[2] * 0.5, tile[1] + tile[3] * 0.5);
    let out = ART_RING_GAP + ART_RING_WIDTH;
    rt.instances
        .iter()
        .filter(|i| i.params[1] == rune::render::KIND_RECT && i.border[3] > 0.0)
        .filter(|i| {
            i.params[0] >= ART_RING_WIDTH - 0.01
                && i.params[0] <= ART_RING_WIDTH * COVER_GRID_SCALE + 0.01
        })
        .find(|i| {
            let (rx, ry) = (i.rect[0] + i.rect[2] * 0.5, i.rect[1] + i.rect[3] * 0.5);
            (rx - cx).abs() < 1.0 && (ry - cy).abs() < 1.0 && i.rect[2] >= tile[2] + out
        })
        .map(|i| (i.rect, i.clip))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn deck(cover_h: &f32, _: &mut Cx<f32>) -> El {
        let w = *cover_h / COVER_RATIO;
        let tiles = (0..6)
            .map(|i| {
                CoverTile::new(format!("c{i}"), "Game", art_placeholder())
                    .width(w)
                    .lift(Lift::Deck)
                    .selected(i == 0)
                    .veil(false)
                    .build()
            })
            .collect();
        el().w_full().h_full().fill(BG).child(
            row()
                .key("track")
                .pin(Some(0.0), Some(80.0), Some(0.0), None)
                .pl(PAGE_X)
                .scroll_x()
                .child(shelf("shelf", tiles)),
        )
    }

    #[test]
    fn a_full_art_cache_drops_only_the_one_used_longest_ago() {
        let mut cache = Recent::new();
        for key in 0..3 {
            cache.put(key, key * 10, 3);
        }
        assert_eq!(cache.get(&0), Some(0));
        cache.put(3, 30, 3);
        assert_eq!(cache.get(&1), None);
        for key in [0, 2, 3] {
            assert_eq!(cache.get(&key), Some(key * 10));
        }
    }

    #[test]
    fn deck_selection_ring_is_inside_the_shelf_clip() {
        for cover_h in [204.0_f32, 250.0, SHELF_MAX_COVER_H] {
            let mut rt = Runtime::new(cover_h, deck, (1280.0, 800.0), Env::new(true, 1.0));
            rt.frame(0.0);
            rt.settle_all();
            rt.frame(1.0);
            let (track, _) = rt.presented("track").expect("track");
            let Some((ring, clip)) = ring_rect(&rt, "c0") else {
                let tile = rt.presented("c0");
                let bordered: Vec<_> = rt
                    .instances
                    .iter()
                    .filter(|i| i.border[3] > 0.0)
                    .map(|i| (i.rect, i.params, i.clip))
                    .collect();
                panic!("no ring for {tile:?}: {bordered:?}");
            };
            assert!(
                clip[1] >= track[1] - 0.5 && clip[3] <= track[1] + track[3] + 0.5,
                "the shelf's scroll track clips the ring: clip {clip:?} track {track:?}"
            );
            assert!(
                ring[0] >= clip[0] - 0.5
                    && ring[1] >= clip[1] - 0.5
                    && ring[0] + ring[2] <= clip[2] + 0.5
                    && ring[1] + ring[3] <= clip[3] + 0.5,
                "cover {cover_h}: ring {ring:?} is clipped by {clip:?}"
            );
        }
    }
}
