use crate::image_cache::ArtRoom;
use crate::shared_art::{art_piece, synthetic};
use crate::shared_layout::{COPY_MAX, HERO_COPY_MAX, content_w, hero_h};
use crate::shared_shelf::{chip, chips_row};
use crate::shell::resolve_art;
use crate::state::AppState;
use exo_kit::{
    ACTION_GAP, BG, Btn, CONTROL_GAP, FG, Ground, Material, RADIUS_PILL, SPACE_4, SPACE_8,
    SPACE_12, SPACE_16, SPACE_32, fg_on_art, glass_hover_fill, material, on_art_fill, room_gutter,
    type_body, type_display, type_hero_title, type_label, type_page_title, type_section,
};
use rune::{El, SurfaceFit, col, el, row, text};

pub(crate) fn hero_button(
    state: &AppState,
    over_art: bool,
    button: Btn,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let ground = Ground::from_media(over_art && !crate::shell::modal_scrim_active(state));
    let padding = if state.window_width < exo_kit::scaled(720.0) {
        SPACE_12
    } else {
        SPACE_16
    };
    material(
        button.pad_x(padding).ground(ground).on_press(on_press),
        Material::Control,
        ground,
    )
    .hover(glass_hover_fill())
}

pub struct Hero {
    key: String,
    title: String,
    logo: Option<String>,
    kicker: Option<String>,
    subtitle: Option<String>,
    meta: Vec<String>,
    badges: Vec<String>,
    overview: Option<String>,
    progress: Option<(f32, String)>,
    actions: Vec<El>,
    backdrop: Option<String>,
    fallback_backdrop: Option<String>,
    clear_top: Option<f32>,
    min_height: f32,
}

impl Hero {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            logo: None,
            kicker: None,
            subtitle: None,
            meta: Vec::new(),
            badges: Vec::new(),
            overview: None,
            progress: None,
            actions: Vec::new(),
            backdrop: None,
            fallback_backdrop: None,
            clear_top: None,
            min_height: 0.0,
        }
    }

    pub fn logo(mut self, url: Option<String>) -> Self {
        self.logo = url.filter(|u| !u.is_empty());
        self
    }

    pub fn kicker(mut self, words: Option<String>) -> Self {
        self.kicker = words.filter(|w| !w.is_empty());
        self
    }

    pub fn subtitle(mut self, words: Option<String>) -> Self {
        self.subtitle = words.filter(|w| !w.is_empty());
        self
    }

    pub fn meta(mut self, parts: Vec<String>) -> Self {
        self.meta = parts.into_iter().filter(|p| !p.is_empty()).collect();
        self
    }

    pub fn badges(mut self, badges: Vec<String>) -> Self {
        self.badges = badges.into_iter().filter(|b| !b.is_empty()).collect();
        self
    }

    pub fn overview(mut self, words: Option<String>) -> Self {
        self.overview = words.filter(|w| !w.is_empty());
        self
    }

    pub fn progress(mut self, frac: Option<f32>, note: Option<String>) -> Self {
        if let Some(frac) = frac.filter(|f| *f > 0.0) {
            self.progress = Some((frac, note.unwrap_or_default()));
        }
        self
    }

    pub fn backdrop(mut self, url: Option<String>) -> Self {
        self.backdrop = url.filter(|u| !u.is_empty());
        self
    }

    pub fn fallback_backdrop(mut self, url: Option<String>) -> Self {
        self.fallback_backdrop = url.filter(|u| !u.is_empty());
        self
    }

    pub fn clear_top(mut self, px: f32) -> Self {
        self.clear_top = Some(px);
        self
    }

    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height = px;
        self
    }

    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    pub fn build(self, state: &AppState, w: f32, h: f32) -> El {
        let height = hero_h(w, h).max(self.min_height).min(h);
        let tight = height < 340.0;
        let g = room_gutter(w);
        let copy_w = content_w(w).min(HERO_COPY_MAX);
        let layer = match self.backdrop.as_deref() {
            Some(url) => {
                let primary = art_piece(state, Some(url), ArtRoom::Detail, w, 1.0, 0.0, w, height);
                if !primary.blank {
                    primary.layer
                } else if let Some(fb) = self.fallback_backdrop.as_deref()
                    && fb != url
                    && let Some(img) = resolve_art(state, Some(fb), ArtRoom::Detail, 720.0, 1.0)
                {
                    let wash = exo_kit::blurred_wash_pixels(img.pixels(), 1.25);
                    exo_kit::image_fade_in(
                        el().w_full().h_full().pixels_fit(&wash, SurfaceFit::Fill),
                    )
                } else {
                    synthetic(&format!("{}|hero", self.key), 0.0, w, height)
                }
            }
            None => synthetic(&format!("{}|hero", self.key), 0.0, w, height),
        };
        let shade = hero_shade(self.key.as_str());
        let mut top = row()
            .key(format!("{}-top", self.key))
            .gap(SPACE_8)
            .center_y()
            .flex_wrap();
        if let Some(kicker) = self.kicker.clone() {
            top = top.child(
                text(kicker)
                    .font(type_section())
                    .color(FG)
                    .px(SPACE_8)
                    .py(SPACE_4)
                    .radius(RADIUS_PILL)
                    .fill(on_art_fill()),
            );
        }
        if let Some(subtitle) = self.subtitle.clone() {
            top = top.child(text(subtitle).font(type_label()).color(exo_kit::fg_quiet()));
        }

        let mut body = col()
            .w_full()
            .max_w(copy_w)
            .gap(if tight { SPACE_4 } else { SPACE_12 });
        if self.kicker.is_some() || self.subtitle.is_some() {
            body = body.child(top);
        }

        body = body.child(hero_head(state, &self, w, copy_w, height, tight));

        if !self.meta.is_empty() {
            let description = self.meta.join("  ·  ");
            body = body.child(
                row()
                    .key(format!("{}-meta", self.key))
                    .gap(CONTROL_GAP)
                    .center_y()
                    .flex_wrap()
                    .child(
                        text(description.clone())
                            .font(type_label())
                            .color(exo_kit::fg_quiet())
                            .max_w(copy_w)
                            .truncate()
                            .help_when_truncated(description),
                    )
                    .child(chips_row(
                        self.badges.iter().map(|b| chip(b.clone(), true)).collect(),
                    )),
            );
        } else if !self.badges.is_empty() {
            body = body.child(
                chips_row(self.badges.iter().map(|b| chip(b.clone(), true)).collect())
                    .key(format!("{}-badges", self.key)),
            );
        }

        if let Some(ref overview) = self.overview.filter(|_| !tight) {
            body = body.child(
                text(overview.clone())
                    .key(format!("{}-overview", self.key))
                    .font(type_body())
                    .color(fg_on_art())
                    .w_full()
                    .max_w(copy_w.min(COPY_MAX))
                    .max_lines(3)
                    .wrap(),
            );
        }

        if let Some((frac, note)) = self.progress.clone() {
            let mut line = row()
                .key(format!("{}-progress", self.key))
                .w(copy_w.min(320.0))
                .gap(SPACE_8)
                .center_y()
                .child(el().grow(1.0).child(exo_kit::progress_bar_fill(frac)));
            if !note.is_empty() {
                line = line.child(text(note).font(type_label()).color(exo_kit::fg_quiet()));
            }
            body = body.child(line);
        }

        if !self.actions.is_empty() {
            body = body.child(
                row()
                    .key(format!("{}-actions", self.key))
                    .mt(if tight { 0.0 } else { SPACE_4 })
                    .w(content_w(w))
                    .gap(ACTION_GAP)
                    .center_y()
                    .flex_wrap()
                    .children(self.actions),
            );
        }

        col()
            .key(self.key.clone())
            .w_full()
            .min_h(height)
            .justify_end()
            .clip_rounded(0.0)
            .fill(BG)
            .child(layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .linear_gradient(
                        std::f32::consts::FRAC_PI_2,
                        [
                            (0.0, BG.alpha(0.86)),
                            (0.42, BG.alpha(0.42)),
                            (0.72, BG.alpha(0.06)),
                            (1.0, BG.alpha(0.0)),
                        ],
                    ),
            )
            .child(shade)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .linear_gradient(
                        std::f32::consts::PI,
                        [
                            (0.0, BG.alpha(0.12)),
                            (0.45, BG.alpha(0.0)),
                            (0.64, BG.alpha(0.10)),
                            (0.72, BG.alpha(0.28)),
                            (0.79, BG.alpha(0.48)),
                            (0.85, BG.alpha(0.68)),
                            (0.90, BG.alpha(0.86)),
                            (0.95, BG.alpha(0.97)),
                            (1.0, BG),
                        ],
                    ),
            )
            .child(
                col()
                    .w_full()
                    .px(g)
                    .pt(self.clear_top.unwrap_or(exo_kit::TOP_BAR_H + SPACE_8))
                    .pb(if tight && self.clear_top.is_some() {
                        SPACE_16
                    } else {
                        SPACE_32 + SPACE_8
                    })
                    .items_start()
                    .child(body),
            )
    }
}

fn hero_head(state: &AppState, hero: &Hero, w: f32, copy_w: f32, height: f32, tight: bool) -> El {
    if let Some(ref url) = hero.logo
        && !state.demo_art
        && let Some(image) = resolve_art(state, Some(url), ArtRoom::Detail, 720.0, 1.0)
    {
        let logo_h = (height * 0.20).clamp(48.0, 132.0);
        return el()
            .key(format!("{}-logo", hero.key))
            .w(copy_w.min(560.0))
            .h(logo_h)
            .pixels_fit(image.pixels(), SurfaceFit::Fit)
            .surface_anchor(rune::Align::Start, rune::Align::End);
    }
    let style = if tight || w < 700.0 || hero.title.len() > 36 {
        type_page_title()
    } else if height < 460.0 || w < 1280.0 || hero.title.len() > 22 {
        type_hero_title()
    } else {
        type_display()
    };
    let mut heading = text(hero.title.clone())
        .key(format!("{}-title", hero.key))
        .font(style)
        .color(FG)
        .max_w(copy_w)
        .role("heading");
    if tight && w < 700.0 && hero.actions.len() >= 4 {
        heading = heading
            .max_lines(1)
            .truncate()
            .help_when_truncated(hero.title.clone());
    } else {
        heading = heading.max_lines(2).wrap();
    }
    heading
}

fn hero_shade(key: &str) -> El {
    el().key(format!("{key}-shade"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, BG.alpha(0.55)),
                (0.18, BG.alpha(0.10)),
                (0.55, BG.alpha(0.0)),
            ],
        )
        .inert()
        .a11y_hidden()
}
