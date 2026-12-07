use crate::art::{ArtGrid, art_grid, art_tone, shade_for};
use crate::tokens::{
    AMBIENT_FADE_AT_MOST, AMBIENT_FLOOR_AT, AMBIENT_GROUND_CAP, BAR_BACKDROP, BG, FG,
    HEADER_BACKDROP, LEGIBLE_LARGE, LEGIBLE_PANEL, LEGIBLE_RAMP, LEGIBLE_TEXT, MOTION_ART_FADE,
    MOTION_FLIGHT, MOTION_OUT, ON_ART_BACKDROP, RADIUS_FLOAT, RADIUS_PILL, RADIUS_RAISED,
    RADIUS_TOOLTIP, SMOKE_BACKDROP, TOOLTIP_H, bar_fill, bar_still, control_fill,
    control_fill_raised, control_hover, control_pressed, fg_quiet, fg_secondary, fg_tertiary,
    header_glass_tint, header_still, hover_fill, motion_reduced, on_art_fill, on_art_hover,
    on_art_pressed, on_art_selected_fill, on_art_still, on_art_veil, panel_highlight, panel_still,
    panel_tint, pressed_fill, quiet_on_glass, raised, raised_highlight, row_hover_on_art,
    row_hover_on_panel, row_press_on_art, row_press_on_panel, segment_selected,
    segment_selected_on_glass, selected_dim_hover, selected_dim_pressed, shadow_contact,
    shadow_deep, shadow_raised, smoke_still, smoke_tint, top_highlight, type_tooltip,
};
use rune::color::{srgb_decode, srgb_encode};
use rune::{
    Color, El, GlassPolicy, HelpLook, LiquidGlass, Pixels, Shadow, SpringPair, SurfaceFit,
    Transition, el,
};

pub const EXO_GLASS_POLICY: GlassPolicy = GlassPolicy::Glass;

thread_local! {
    static GROUND: std::cell::Cell<Ground> = const { std::cell::Cell::new(Ground::Void) };
}

#[must_use = "the ground holds only while the scope is alive"]
pub struct GroundScope {
    previous: Ground,
}

impl GroundScope {
    pub fn enter(ground: Ground) -> Self {
        Self {
            previous: GROUND.with(|g| g.replace(ground)),
        }
    }
}

impl Drop for GroundScope {
    fn drop(&mut self) {
        GROUND.with(|g| g.set(self.previous));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Void,
    Raised,
    Art,
    Glass,
}

impl Ground {
    pub fn current() -> Self {
        GROUND.with(std::cell::Cell::get)
    }

    pub const fn from_media(over_art: bool) -> Self {
        if over_art { Self::Art } else { Self::Void }
    }

    pub const fn is_art(self) -> bool {
        matches!(self, Self::Art)
    }

    pub fn control_fill(self) -> Color {
        match self {
            Self::Void => control_fill(),
            Self::Raised => control_fill_raised(),
            Self::Art => on_art_fill(),
            Self::Glass => quiet_on_glass(),
        }
    }

    pub fn control_hover(self) -> Color {
        match self {
            Self::Art => on_art_hover(),
            Self::Glass => FG.alpha(0.05),
            _ => control_hover(),
        }
    }

    pub fn control_pressed(self) -> Color {
        match self {
            Self::Art => on_art_pressed(),
            Self::Glass => FG.alpha(0.09),
            _ => control_pressed(),
        }
    }

    pub fn selected_fill(self) -> Color {
        match self {
            Self::Void | Self::Raised => segment_selected(),
            Self::Art => on_art_selected_fill(),
            Self::Glass => segment_selected_on_glass(),
        }
    }

    pub fn selected_hover(self) -> Color {
        match self {
            Self::Void | Self::Raised => control_hover(),
            Self::Art | Self::Glass => selected_dim_hover(),
        }
    }

    pub fn selected_pressed(self) -> Color {
        match self {
            Self::Void | Self::Raised => control_pressed(),
            Self::Art | Self::Glass => selected_dim_pressed(),
        }
    }

    pub fn row_hover(self) -> Color {
        match self {
            Self::Art => row_hover_on_art(),
            Self::Glass => row_hover_on_panel(),
            Self::Void | Self::Raised => hover_fill(),
        }
    }

    pub fn row_press(self) -> Color {
        match self {
            Self::Art => row_press_on_art(),
            Self::Glass => row_press_on_panel(),
            Self::Void | Self::Raised => pressed_fill(),
        }
    }

    pub fn detail_ink(self) -> Color {
        match self {
            Self::Art => fg_quiet(),
            Self::Glass | Self::Void | Self::Raised => fg_secondary(),
        }
    }

    pub fn muted_ink(self) -> Color {
        match self {
            Self::Art => FG,
            Self::Glass => fg_quiet(),
            Self::Void | Self::Raised => fg_secondary(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Radius(f32),
    Pill,
    Square,
}

impl Shape {
    pub const fn radius(self) -> f32 {
        match self {
            Self::Radius(r) => r,
            Self::Pill => RADIUS_PILL,
            Self::Square => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaped {
    pub material: Material,
    pub shape: Shape,
    pub clip: bool,
}

impl Shaped {
    pub const fn clipped(mut self) -> Self {
        self.clip = true;
        self
    }

    pub const fn clips(self) -> bool {
        self.clip
            || matches!(
                self.material,
                Material::Smoke | Material::Dialog | Material::Raised | Material::Panel
            )
    }
}

impl From<Material> for Shaped {
    fn from(material: Material) -> Self {
        material.shaped(material.shape())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Smoke,
    Dialog,
    Raised,
    Panel,
    Control,
    Bar,
    Header,
}

impl Material {
    pub const fn shape(self) -> Shape {
        match self {
            Self::Smoke => Shape::Radius(RADIUS_FLOAT),
            Self::Dialog | Self::Raised | Self::Panel => Shape::Radius(RADIUS_RAISED),
            Self::Control | Self::Bar => Shape::Pill,
            Self::Header => Shape::Square,
        }
    }

    pub const fn radius(self) -> f32 {
        self.shape().radius()
    }

    pub const fn shaped(self, shape: Shape) -> Shaped {
        Shaped {
            material: self,
            shape,
            clip: false,
        }
    }

    pub const fn floats(self) -> bool {
        matches!(self, Self::Smoke | Self::Dialog)
    }

    pub fn blurs(self, ground: Ground) -> bool {
        self.glass(ground).is_some()
    }

    pub fn glass(self, ground: Ground) -> Option<LiquidGlass> {
        let (blur, saturation, backdrop, tint, still) = match self {
            Self::Smoke => (50.0, 1.7, SMOKE_BACKDROP, smoke_tint(), smoke_still()),
            Self::Dialog if ground.is_art() => {
                (50.0, 1.7, SMOKE_BACKDROP, smoke_tint(), smoke_still())
            }
            Self::Bar if ground.is_art() => (30.0, 1.4, BAR_BACKDROP, bar_fill(), bar_still()),
            Self::Header => (
                40.0,
                1.5,
                HEADER_BACKDROP,
                header_glass_tint(),
                header_still(),
            ),
            Self::Panel if ground.is_art() => (50.0, 1.5, 1.0, panel_tint(), panel_still()),
            Self::Control if ground.is_art() => {
                (30.0, 1.0, ON_ART_BACKDROP, on_art_veil(), on_art_still())
            }
            Self::Dialog | Self::Bar | Self::Control | Self::Raised | Self::Panel => return None,
        };
        Some(quiet_glass(blur, saturation, backdrop, tint, still))
    }
}

pub(crate) fn quiet_glass(
    blur: f32,
    saturation: f32,
    backdrop: f32,
    tint: Color,
    still: Color,
) -> LiquidGlass {
    LiquidGlass::control()
        .frost(blur)
        .brightness(backdrop)
        .contrast(1.0)
        .saturation(saturation)
        .tint(tint)
        .rim(0.0, 0.0, 0.0)
        .inner_shadow(0.0, 0.0, 0.0, Color::TRANSPARENT)
        .sheen(0.0, 0.0)
        .refraction(0.0)
        .dispersion(0.0)
        .specular(0.0, 0.0)
        .cursor_light(false)
        .shadow(false)
        .still(still)
}

fn inset_highlight(color: Color) -> Shadow {
    Shadow {
        y: 1.0,
        color,
        inset: true,
        ..Shadow::default()
    }
}

fn floating_shadows() -> [Shadow; 3] {
    [
        Shadow {
            y: 24.0,
            blur: 60.0,
            color: shadow_deep(),
            ..Shadow::default()
        },
        Shadow {
            y: 2.0,
            blur: 8.0,
            color: shadow_contact(),
            ..Shadow::default()
        },
        inset_highlight(top_highlight()),
    ]
}

pub fn material(node: El, surface: impl Into<Shaped>, ground: Ground) -> El {
    let surface = surface.into();
    let (m, r) = (surface.material, surface.shape.radius());
    let shaped = if surface.clips() {
        node.radius(r).clip_rounded(r)
    } else {
        node.radius(r)
    };
    match m {
        Material::Smoke | Material::Dialog => {
            let shaped = match m.glass(ground) {
                Some(glass) => shaped.liquid_glass(glass),
                None => shaped.fill(smoke_still()),
            };
            floating_shadows()
                .into_iter()
                .fold(shaped, |node, sh| node.box_shadow(sh))
        }
        Material::Raised => shaped
            .fill(raised())
            .shadow(40.0, 120.0, shadow_raised())
            .box_shadow(inset_highlight(raised_highlight())),
        Material::Panel => match m.glass(ground) {
            Some(glass) => shaped
                .liquid_glass(glass)
                .box_shadow(inset_highlight(panel_highlight())),
            None => shaped
                .fill(raised())
                .box_shadow(inset_highlight(raised_highlight())),
        },
        Material::Control => match m.glass(ground) {
            Some(glass) => shaped.liquid_glass(glass),
            None => shaped.fill(ground.control_fill()),
        },
        Material::Bar => match m.glass(ground) {
            Some(glass) => shaped.liquid_glass(glass),
            None => shaped.fill(bar_still()),
        },
        Material::Header => {
            shaped.liquid_glass(m.glass(ground).unwrap_or_else(LiquidGlass::identity))
        }
    }
}

pub fn help_look() -> HelpLook {
    HelpLook::system(true)
        .fill(smoke_still())
        .ink(FG)
        .ring(0.0, Color::TRANSPARENT)
        .radius(RADIUS_TOOLTIP)
        .padding(11.0, (TOOLTIP_H - 16.0) * 0.5)
        .font(type_tooltip().lh(16.0))
        .gap(6.0)
        .delay(0.45)
        .skip_delay(0.4)
        .on_focus(true)
        .fade(0.16, 0.10, 0.97)
        .shadows(floating_shadows())
        .keycaps(
            Color::TRANSPARENT,
            fg_tertiary(),
            rune::TextStyle {
                weight: 500.0,
                ..type_tooltip()
            },
            false,
        )
        .keycap_shape(16.0, 0.0, 0.0, 6.0, 12.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeroHeight {
    Fraction(f32),
    Points(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientLayer {
    Whole,
    Haze,
    Stage,
}

pub struct Ambient<'a> {
    key: String,
    art: Option<&'a Pixels>,
    hero: HeroHeight,
    focus: (f32, f32),
    fade_from: f32,
    left_shade: f32,
    bottom_shade: f32,
    dim: f32,
    flight: Option<String>,
    darken: f32,
    left_mid: Option<(f32, f32)>,
    left_end: f32,
    top_shade: f32,
    layer: AmbientLayer,
    content_from: Option<f32>,
    legible: Option<(f32, Reading)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub rect: [f32; 4],
    pub max_luminance: f32,
    pub in_panel: bool,
}

impl Reading {
    pub fn text(rect: [f32; 4]) -> Self {
        Self {
            rect,
            max_luminance: LEGIBLE_TEXT,
            in_panel: false,
        }
    }

    pub fn large(rect: [f32; 4]) -> Self {
        Self {
            max_luminance: LEGIBLE_LARGE,
            ..Self::text(rect)
        }
    }

    pub fn panels(rect: [f32; 4]) -> Self {
        Self {
            rect,
            max_luminance: LEGIBLE_PANEL,
            in_panel: true,
        }
    }

    fn shade(&self, under: [f32; 3]) -> f32 {
        let seen = |alpha: f32| {
            let mut c = shaded_by(under, alpha);
            if self.in_panel {
                let grey = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                c = c.map(|v| {
                    let v = (grey + (v - grey) * PANEL_SATURATION).clamp(0.0, 255.0);
                    v + PANEL_VEIL * (255.0 - v)
                });
            }
            luminance(c)
        };
        if seen(0.0) <= self.max_luminance {
            return 0.0;
        }
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..12 {
            let middle = (low + high) * 0.5;
            if seen(middle) > self.max_luminance {
                low = middle;
            } else {
                high = middle;
            }
        }
        high
    }
}

const PANEL_SATURATION: f32 = 1.5;
const PANEL_VEIL: f32 = 0.07;
const HAZE_OUTSET: f32 = 120.0;
const HAZE_BLUR: f32 = 70.0;
const HAZE_SATURATE: f32 = 1.35;
const HAZE_REACH: f32 = HAZE_BLUR * 1.5;
const VEIL_BAND: f32 = 32.0;
const VEIL_BANDS: f32 = 13.0;
const SAMPLE_X: f32 = 20.0;
const SAMPLE_Y: f32 = 8.0;
const SCRIM_EDGE: f32 = 0.94;
const CONTENT_SHARE: f32 = 0.9;

fn shaded_by(under: [f32; 3], alpha: f32) -> [f32; 3] {
    let ink = srgb_encode(BG.r) * 255.0;
    under.map(|v| v + alpha.clamp(0.0, 1.0) * (ink - v))
}

fn luminance(c: [f32; 3]) -> f32 {
    let [r, g, b] = c.map(|v| srgb_decode(v / 255.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn steps(from: f32, length: f32, every: f32) -> impl Iterator<Item = f32> {
    let count = (length / every).ceil().max(1.0) as usize;
    (0..=count).map(move |i| from + length * i as f32 / count as f32)
}

impl<'a> Ambient<'a> {
    pub fn new(key: impl Into<String>, art: Option<&'a Pixels>) -> Self {
        Self {
            key: key.into(),
            art,
            hero: HeroHeight::Fraction(0.86),
            focus: (0.5, 0.28),
            fade_from: 0.5,
            left_shade: 0.55,
            bottom_shade: 0.0,
            dim: 0.0,
            flight: None,
            darken: 0.64,
            left_mid: None,
            left_end: 0.55,
            top_shade: 0.40,
            layer: AmbientLayer::Whole,
            content_from: None,
            legible: None,
        }
    }

    pub fn legible(mut self, width: f32, content: Reading) -> Self {
        self.legible = Some((width.max(1.0), content));
        self
    }

    pub fn shade_under(&self, page_h: f32, text: &[Reading]) -> f32 {
        let Some((width, content)) = self.legible else {
            return 0.0;
        };
        let Some(grid) = self.art.and_then(art_grid) else {
            return 0.0;
        };
        let veil = self.veil(&grid, width, page_h, content);
        let need = text
            .iter()
            .flat_map(|reading| {
                let [x, y, w, h] = reading.rect;
                steps(y, h, SAMPLE_Y)
                    .flat_map(move |py| steps(x, w, SAMPLE_X).map(move |px| (reading, px, py)))
            })
            .map(|(reading, px, py)| {
                let under = self.colour(&grid, width, page_h, px, py);
                reading.shade(shaded_by(under, veil.at(py)))
            })
            .fold(0.0, f32::max);
        (need / SCRIM_EDGE).min(1.0)
    }

    fn hero_height(&self, page_h: f32) -> f32 {
        match self.hero {
            HeroHeight::Fraction(f) => (page_h * f).max(1.0),
            HeroHeight::Points(p) => p,
        }
    }

    fn colour(&self, grid: &ArtGrid, width: f32, page_h: f32, x: f32, y: f32) -> [f32; 3] {
        let haze = grid.mean(
            [
                -HAZE_OUTSET,
                -HAZE_OUTSET,
                width + HAZE_OUTSET * 2.0,
                page_h + HAZE_OUTSET * 2.0,
            ],
            (0.5, 0.5),
            (x, y.min(page_h)),
            HAZE_REACH,
        );
        let grey = 0.2126 * haze[0] + 0.7152 * haze[1] + 0.0722 * haze[2];
        let haze = haze.map(|v| (grey + (v - grey) * HAZE_SATURATE).clamp(0.0, 255.0));
        let mut c = shaded_by(haze, self.darken);
        let hero_h = self.hero_height(page_h);
        if y < hero_h {
            let sharp = grid.mean([0.0, 0.0, width, hero_h], self.focus, (x, y), 0.0);
            let fade = hero_h * (1.0 - self.fade_from);
            let shown = ((hero_h - y) / fade.max(1.0)).clamp(0.0, 1.0);
            c = std::array::from_fn(|i| c[i] + shown * (sharp[i] - c[i]));
        }
        let across = (x / width).clamp(0.0, 1.0);
        let (mid_at, mid) = self
            .left_mid
            .unwrap_or((self.left_end * 0.5, self.left_shade * 0.5));
        let left = if across <= mid_at {
            self.left_shade + (mid - self.left_shade) * across / mid_at.max(0.001)
        } else {
            mid * (1.0 - (across - mid_at) / (self.left_end - mid_at).max(0.001)).max(0.0)
        };
        c = shaded_by(c, left);
        let top_h = (page_h * 0.18).max(60.0);
        c = shaded_by(c, self.top_shade * (1.0 - y / top_h).max(0.0));
        c = shaded_by(c, self.dim);
        if y <= page_h {
            let from = page_h * 0.55;
            let share = ((y - from) / (page_h - from).max(1.0)).clamp(0.0, 1.0);
            c = shaded_by(c, self.bottom_shade * share);
        }
        c
    }

    fn veil(&self, grid: &ArtGrid, width: f32, page_h: f32, content: Reading) -> Veil {
        let [x, from, w, _] = content.rect;
        let band = VEIL_BAND.max((page_h - from) / VEIL_BANDS);
        let need = |y: f32, h: f32| {
            let mut across: Vec<f32> = steps(x, w, SAMPLE_X)
                .map(|px| {
                    steps(y, h, SAMPLE_Y)
                        .map(|py| content.shade(self.colour(grid, width, page_h, px, py)))
                        .fold(0.0, f32::max)
                })
                .collect();
            across.sort_by(f32::total_cmp);
            across[((across.len() - 1) as f32 * CONTENT_SHARE) as usize]
        };
        let count = ((page_h - from) / band).ceil().max(1.0) as usize;
        let bands: Vec<f32> = (0..count)
            .map(|i| need(from + band * i as f32, band))
            .collect();
        let edges = (0..=count)
            .map(|i| {
                let before = i.checked_sub(1).map_or(0.0, |p| bands[p]);
                let after = bands.get(i).copied().unwrap_or(0.0);
                (from + band * i as f32, before.max(after))
            })
            .collect();
        let tail = if content.in_panel {
            need(page_h + 1.0, page_h)
        } else {
            0.0
        };
        Veil { edges, tail }
    }

    pub fn content_from(mut self, y: f32) -> Self {
        self.content_from = Some(y.max(0.0));
        self
    }

    pub fn flight(mut self, matched: Option<String>) -> Self {
        self.flight = matched;
        self
    }

    pub fn layer(mut self, layer: AmbientLayer) -> Self {
        self.layer = layer;
        self
    }

    pub fn darken(mut self, alpha: f32) -> Self {
        self.darken = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn left_ramp(mut self, mid_at: f32, mid_alpha: f32, end_at: f32) -> Self {
        let end = end_at.clamp(0.0, 1.0);
        self.left_mid = Some((mid_at.clamp(0.0, end), mid_alpha.clamp(0.0, 1.0)));
        self.left_end = end;
        self
    }

    pub fn top_shade(mut self, alpha: f32) -> Self {
        self.top_shade = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn dim(mut self, alpha: f32) -> Self {
        self.dim = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn hero(mut self, hero: HeroHeight) -> Self {
        self.hero = hero;
        self
    }

    pub fn focus(mut self, x: f32, y: f32) -> Self {
        self.focus = (x, y);
        self
    }

    pub fn fade_from(mut self, fraction: f32) -> Self {
        self.fade_from = fraction.clamp(0.0, 1.0);
        self
    }

    pub fn left_shade(mut self, alpha: f32) -> Self {
        self.left_shade = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn bottom_shade(mut self, alpha: f32) -> Self {
        self.bottom_shade = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn build(self, page_h: f32) -> El {
        let full = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        let layer = self.layer;
        let hero_h = match self.hero {
            HeroHeight::Fraction(f) => (page_h * f).max(1.0),
            HeroHeight::Points(p) => p,
        };
        let stage_only = layer == AmbientLayer::Stage;
        let mut root = if stage_only {
            el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(hero_h)
                .key("ambient-stage")
        } else {
            full().key("ambient").fill(BG)
        }
        .inert()
        .a11y_hidden()
        .dissolve();
        let Some(art) = self.art else {
            return root;
        };
        let guard = self.legible.and_then(|(width, content)| {
            let grid = art_grid(art)?;
            Some(self.veil(&grid, width, page_h, content))
        });
        let tone = if self.legible.is_some() {
            None
        } else {
            Some(art_tone(art))
        };
        let darken = tone.map_or(self.darken, |tone| {
            self.darken.max(shade_for(tone.haze, AMBIENT_GROUND_CAP))
        });
        let mut stack = full()
            .key(match layer {
                AmbientLayer::Stage => format!("ambient-stage-{}", self.key),
                _ => format!("ambient-{}", self.key),
            })
            .transition(art_fade());
        if !stage_only {
            let haze = full().clip_rounded(0.0).cache().child(
                el().pin(Some(-120.0), Some(-120.0), Some(-120.0), Some(-120.0))
                    .pixels_fit(art, SurfaceFit::Fill)
                    .saturate(1.35)
                    .blur(70.0),
            );
            stack = stack.child(haze).child(full().fill(BG.alpha(darken)));
        }
        let mut ramp = vec![(0.0, BG.alpha(self.left_shade))];
        ramp.extend(self.left_mid.map(|(at, alpha)| (at, BG.alpha(alpha))));
        ramp.push((self.left_end, BG.alpha(0.0)));
        let shade_left = full().linear_gradient(std::f32::consts::FRAC_PI_2, ramp);
        let shade_top = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h((page_h * 0.18).max(60.0))
            .gradient(BG.alpha(self.top_shade), BG.alpha(0.0));
        if layer == AmbientLayer::Haze {
            stack = stack.child(shade_left).child(shade_top);
        } else {
            let mut picture = el()
                .key(format!("ambient-hero-{}", self.key))
                .w_full()
                .h(hero_h)
                .pixels_fit(art, SurfaceFit::Fill)
                .surface_anchor_fraction(self.focus.0, self.focus.1);
            if let Some(id) = self.flight {
                picture = picture.matched(id).motion(MOTION_FLIGHT);
            }
            let mut start = hero_h * self.fade_from;
            let mut end = hero_h;
            if let Some(tone) = tone.filter(|tone| tone.floor > AMBIENT_GROUND_CAP) {
                let from = self.content_from.unwrap_or(hero_h * AMBIENT_FLOOR_AT);
                start = start.min(from * AMBIENT_FADE_AT_MOST);
                let under = srgb_encode(BG.r) * 255.0;
                let ground = tone.haze + darken * (under - tone.haze);
                let room = ((AMBIENT_GROUND_CAP - ground) / (tone.floor - ground)).clamp(0.0, 1.0);
                if room < 1.0 {
                    end = ((from - room * start) / (1.0 - room)).clamp(start + 1.0, hero_h);
                }
            }
            let sharp = el()
                .pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(end)
                .clip_fade_linear(0.0, 0.0, 0.0, end - start)
                .child(picture);
            stack = if stage_only {
                stack.child(sharp.child(shade_left).child(shade_top))
            } else {
                stack.child(sharp).child(shade_left).child(shade_top)
            };
        }
        if self.dim > 0.0 {
            stack = stack.child(full().fill(BG.alpha(self.dim)));
        }
        if self.bottom_shade > 0.0 {
            stack = stack.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(page_h * 0.45)
                    .gradient(BG.alpha(0.0), BG.alpha(self.bottom_shade)),
            );
        }
        if let Some(veil) = guard {
            stack = stack.children(veil.layers(page_h));
        }
        root = root.child(stack);
        root
    }
}

fn art_fade() -> Transition {
    if motion_reduced() {
        Transition::none()
    } else {
        Transition::opacity().springs(SpringPair::new(MOTION_ART_FADE, MOTION_OUT))
    }
}

struct Veil {
    edges: Vec<(f32, f32)>,
    tail: f32,
}

impl Veil {
    fn at(&self, y: f32) -> f32 {
        let Some(&(from, first)) = self.edges.first() else {
            return 0.0;
        };
        if y < from {
            return first * (1.0 - (from - y) / LEGIBLE_RAMP).max(0.0);
        }
        self.edges
            .windows(2)
            .find(|pair| y <= pair[1].0)
            .map_or(self.tail, |pair| {
                let share = (y - pair[0].0) / (pair[1].0 - pair[0].0).max(0.001);
                pair[0].1 + share * (pair[1].1 - pair[0].1)
            })
    }

    fn layers(&self, page_h: f32) -> Vec<El> {
        let mut layers = Vec::new();
        let seen = |alpha: f32| alpha > 0.004;
        if !self.edges.iter().any(|&(_, alpha)| seen(alpha)) && !seen(self.tail) {
            return layers;
        }
        if let Some(&(from, _)) = self.edges.first() {
            let top = (from - LEGIBLE_RAMP).max(0.0);
            let height = (page_h - top).max(1.0);
            let stops: Vec<(f32, Color)> = std::iter::once((0.0, BG.alpha(0.0)))
                .chain(
                    self.edges
                        .iter()
                        .map(|&(y, alpha)| (((y - top) / height).min(1.0), BG.alpha(alpha))),
                )
                .collect();
            layers.push(
                el().key("ambient-veil")
                    .pin(Some(0.0), Some(top), Some(0.0), None)
                    .h(height)
                    .linear_gradient(std::f32::consts::PI, stops),
            );
        }
        if seen(self.tail) {
            layers.push(
                el().key("ambient-veil-tail")
                    .pin(Some(0.0), Some(page_h), Some(0.0), Some(0.0))
                    .fill(BG.alpha(self.tail)),
            );
        }
        layers
    }
}

pub fn ambient(key: impl Into<String>, art: Option<&Pixels>, page_h: f32) -> El {
    Ambient::new(key, art).build(page_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::render::KIND_LIQUID_GLASS;
    use rune::{Cx, Env, GlassTier, Runtime, row};

    const FLAG_CURSOR_LIGHT: u32 = 8;

    fn probe(m: &(Material, Ground), _: &mut Cx<(Material, Ground)>) -> El {
        row().w_full().h_full().fill(BG).child(material(
            el().key("probe").size(200.0, 120.0).hit(),
            m.0,
            m.1,
        ))
    }

    #[test]
    fn no_material_carries_liquid_glass_optics() {
        for (m, g) in [
            (Material::Smoke, Ground::Void),
            (Material::Dialog, Ground::Art),
            (Material::Control, Ground::Art),
            (Material::Bar, Ground::Art),
            (Material::Header, Ground::Art),
            (Material::Panel, Ground::Art),
        ] {
            let glass = m.glass(g).expect("blurred material");
            assert!(!glass.is_interactive(), "{m:?}");
            let mut rt = Runtime::new((m, g), probe, (400.0, 200.0), Env::new(true, 1.0));
            rt.set_glass_policy(EXO_GLASS_POLICY);
            rt.frame(0.0);
            rt.pointer_move(60.0, 40.0);
            rt.frame(1.0 / 60.0);
            let frame = rt.liquid_glass_frame();
            assert_eq!(frame.shapes.len(), 1, "{m:?}");
            let sh = frame.shapes[0];
            assert_eq!(
                sh.bend[0..3],
                [sh.bend[0], 0.0, 0.0],
                "{m:?}: no refraction or dispersion"
            );
            assert_eq!(sh.rim[0..3], [0.0, 0.0, 0.0], "{m:?}: no rim");
            assert_eq!(sh.rim_c[3], 0.0, "{m:?}: no specular");
            assert_eq!(sh.inner[3], 0.0, "{m:?}: no sheen");
            assert_eq!(sh.extra[0], 0.0, "{m:?}: no glass drop shadow");
            assert_eq!(sh.glow[3], 0.0, "{m:?}: no pointer touch glow");
            assert_eq!((sh.light[1].round() as u32) & FLAG_CURSOR_LIGHT, 0, "{m:?}");
        }
    }

    #[test]
    fn smoke_is_the_floating_recipe() {
        let glass = Material::Smoke.glass(Ground::Void).expect("smoke");
        let mut rt = Runtime::new(
            (Material::Smoke, Ground::Void),
            probe,
            (400.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);
        let sh = rt.liquid_glass_frame().shapes[0];
        assert!(
            (sh.tone[0] - SMOKE_BACKDROP).abs() < 1e-6,
            "the backdrop dims before the tint"
        );
        assert!((sh.tone[2] - 1.7).abs() < 1e-6, "saturation 1.7");
        assert!((sh.tone[3] - 50.0).abs() < 1e-3, "blur 50");
        assert!((sh.tint[3] - 0.70).abs() < 1e-3, "tint alpha 0.70");
        assert_ne!(glass, LiquidGlass::identity());
        assert_eq!(Material::Smoke.radius(), 16.0);
        assert_eq!(Material::Dialog.radius(), 22.0);
    }

    #[test]
    fn only_floating_layers_blur_over_plain_black() {
        for (m, g) in [
            (Material::Control, Ground::Void),
            (Material::Control, Ground::Raised),
            (Material::Raised, Ground::Void),
            (Material::Bar, Ground::Void),
            (Material::Dialog, Ground::Void),
            (Material::Panel, Ground::Void),
        ] {
            let mut rt = Runtime::new((m, g), probe, (400.0, 200.0), Env::new(true, 1.0));
            rt.set_glass_policy(EXO_GLASS_POLICY);
            rt.frame(0.0);
            let draws = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == KIND_LIQUID_GLASS)
                .count();
            assert_eq!(draws, 0, "{m:?} on {g:?} must not blur");
        }
    }

    #[test]
    fn panel_is_the_glass_panel_over_art() {
        let mut rt = Runtime::new(
            (Material::Panel, Ground::Art),
            probe,
            (400.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);
        let sh = rt.liquid_glass_frame().shapes[0];
        assert!((sh.tone[2] - 1.5).abs() < 1e-6, "saturation 1.5");
        assert!((sh.tone[3] - 50.0).abs() < 1e-3, "blur 50");
        assert!((sh.tint[3] - 0.07).abs() < 1e-3, "white 7%");
        assert_eq!(Material::Panel.radius(), RADIUS_RAISED);
        assert!(!Material::Panel.floats());
    }

    #[test]
    fn contrast_themes_fall_back_to_solid_fills() {
        let mut rt = Runtime::new(
            (Material::Smoke, Ground::Void),
            probe,
            (400.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);
        assert_eq!(rt.liquid_glass_frame().shapes.len(), 1);
        rt.set_system_reduced_transparency(true);
        rt.frame(1.0 / 60.0);
        assert!(rt.glass_on(), "Reduce transparency keeps Smoke");
        rt.set_system_reduced_transparency(false);
        let night_sky = rune::SystemContrast {
            window: Color::BLACK,
            text: Color::BLACK,
            highlight: Color::BLACK,
            highlight_text: Color::BLACK,
            disabled: Color::BLACK,
            button: Color::BLACK,
            button_text: Color::BLACK,
            link: Color::BLACK,
        };
        rt.set_system_contrast(Some(night_sky));
        rt.set_system_increased_contrast(true);
        rt.frame(2.0 / 60.0);
        assert!(!rt.glass_on(), "a contrast theme turns the blur off");
        rt.set_system_contrast(None);
        rt.set_system_increased_contrast(false);
        rt.set_glass_tier_override(Some(GlassTier::Solid));
        rt.frame(3.0 / 60.0);
        assert!(rt.liquid_glass_frame().shapes.is_empty());
    }

    fn shaped_probe(s: &Shaped, _: &mut Cx<Shaped>) -> El {
        row().w_full().h_full().fill(BG).child(material(
            el().key("probe").size(200.0, 120.0).hit(),
            *s,
            Ground::Art,
        ))
    }

    #[test]
    fn the_shape_is_part_of_the_material_and_never_silently_replaced() {
        for (surface, want) in [
            (Shaped::from(Material::Smoke), RADIUS_FLOAT),
            (
                Material::Smoke.shaped(Shape::Radius(RADIUS_RAISED)),
                RADIUS_RAISED,
            ),
            (Material::Control.shaped(Shape::Radius(12.0)), 12.0),
            (Material::Bar.shaped(Shape::Radius(22.0)), 22.0),
            (Material::Dialog.shaped(Shape::Square), 0.0),
        ] {
            let mut rt = Runtime::new(surface, shaped_probe, (400.0, 200.0), Env::new(true, 1.0));
            rt.set_glass_policy(EXO_GLASS_POLICY);
            rt.frame(0.0);
            let sh = rt.liquid_glass_frame().shapes[0];
            assert_eq!(sh.radii, [want; 4], "{surface:?}");
        }
        let flap = Material::Control
            .shaped(Shape::Radius(RADIUS_RAISED))
            .clipped();
        assert!(flap.clips() && !Shaped::from(Material::Control).clips());
        assert!(Shaped::from(Material::Raised).clips());
        assert_eq!(Material::Control.shape(), Shape::Pill);
        assert_eq!(Material::Header.shape(), Shape::Square);
        assert!(Material::Smoke.blurs(Ground::Void));
        assert!(!Material::Dialog.blurs(Ground::Void));
        assert!(Material::Dialog.blurs(Ground::Art));
    }

    fn material_calls(src: &str) -> Vec<(usize, &str, &str)> {
        let bytes = src.as_bytes();
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(found) = src[from..].find("material(") {
            let at = from + found;
            from = at + "material(".len();
            let head = &src[..at];
            let qualified = head.ends_with("exo_kit::") || head.ends_with("material::");
            let prev = head.chars().last().unwrap_or(' ');
            let joined = prev.is_alphanumeric() || prev == '_' || prev == '.';
            if joined || (prev == ':' && !qualified) || head.trim_end().ends_with("fn") {
                continue;
            }
            let (mut depth, mut i, mut comma, mut in_str) = (1i32, from, None, false);
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'\\' if in_str => i += 1,
                    b'"' => in_str = !in_str,
                    b'(' | b'[' | b'{' if !in_str => depth += 1,
                    b')' | b']' | b'}' if !in_str => depth -= 1,
                    b',' if !in_str && depth == 1 && comma.is_none() => comma = Some(i),
                    _ => {}
                }
                i += 1;
            }
            if let Some(c) = comma {
                let line = src[..at].matches('\n').count() + 1;
                out.push((line, &src[from..c], &src[i..]));
            }
        }
        out
    }

    fn shapes_set_by_hand(node: &str, after: &str) -> bool {
        let mut depth = 0i32;
        for (i, c) in node.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '.' if depth == 0 => {
                    let rest = &node[i..];
                    if [".radius(", ".clip_rounded(", ".corners(", ".clip_corners("]
                        .iter()
                        .any(|p| rest.starts_with(p))
                    {
                        return true;
                    }
                }
                _ => {}
            }
        }
        let after = after.trim_start();
        after.starts_with(".radius(") || after.starts_with(".clip_rounded(")
    }

    #[test]
    fn only_the_material_sets_a_surface_shape() {
        let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut offenders = Vec::new();
        let mut seen = 0;
        for dir in [kit.join("src"), kit.join("../exo-cinema-ui/src")] {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let src = std::fs::read_to_string(&path).expect("read source");
                for (line, node, after) in material_calls(&src) {
                    seen += 1;
                    if shapes_set_by_hand(node, after) {
                        offenders.push(format!("{}:{line}", path.display()));
                    }
                }
            }
        }
        assert!(seen > 25, "found {seen} material() calls");
        assert!(
            offenders.is_empty(),
            "give the shape to material() with Material::shaped, not .radius or .clip_rounded:\n{}",
            offenders.join("\n")
        );
        let call = "material";
        let probe = format!("{call}(\n row().radius(4.0).child(el()),\n Material::Smoke,\n g)");
        let calls = material_calls(&probe);
        assert_eq!(calls.len(), 1);
        assert!(shapes_set_by_hand(calls[0].1, calls[0].2));
        let nested = format!("{call}(row().child(el().radius(2.0)), Material::Smoke, g).raise()");
        let calls = material_calls(&nested);
        assert!(!shapes_set_by_hand(calls[0].1, calls[0].2));
        let after = format!("{call}(row(), Material::Smoke, g).radius(3.0)");
        let calls = material_calls(&after);
        assert!(shapes_set_by_hand(calls[0].1, calls[0].2));
    }

    #[test]
    fn controls_and_bars_dim_the_art_under_a_light_veil() {
        for (m, backdrop) in [
            (Material::Control, ON_ART_BACKDROP),
            (Material::Bar, BAR_BACKDROP),
        ] {
            let glass = m.glass(Ground::Art).expect("on-art glass");
            let mut rt = Runtime::new((m, Ground::Art), probe, (400.0, 200.0), Env::new(true, 1.0));
            rt.set_glass_policy(EXO_GLASS_POLICY);
            rt.frame(0.0);
            let sh = rt.liquid_glass_frame().shapes[0];
            assert!((sh.tone[0] - backdrop).abs() < 1e-6, "{m:?}");
            assert_eq!(sh.tint[0..3], [sh.tint[0]; 3], "{m:?}: a neutral veil");
            assert!(sh.tint[3] <= 0.08 + 1e-6, "{m:?}");
            assert_ne!(glass, LiquidGlass::identity());
        }
        let mut rt = Runtime::new(
            (Material::Header, Ground::Art),
            probe,
            (400.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);
        let sh = rt.liquid_glass_frame().shapes[0];
        assert!((sh.tone[0] - HEADER_BACKDROP).abs() < 1e-6);
    }
}
