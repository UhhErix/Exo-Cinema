use crate::tokens::{
    BG, border_elevated, control_border, glass_still_control_fill, glass_still_panel_fill,
};
use rune::{Color, El};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassBackdrop {
    Black,
    Media,
}

impl GlassBackdrop {
    pub const fn from_media(over_media: bool) -> Self {
        if over_media { Self::Media } else { Self::Black }
    }

    pub const fn is_media(self) -> bool {
        matches!(self, Self::Media)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExoGlass {
    Bar,
    Menu,
    Popover,
    Panel,
    Sheet,
    Notice,
    Control,
    ClearMedia,
    Tinted(Color),
}

impl ExoGlass {
    pub fn still_fill(self) -> Color {
        match self {
            Self::Menu | Self::Popover | Self::Panel | Self::Sheet | Self::Notice => {
                glass_still_panel_fill()
            }
            Self::Bar | Self::Control | Self::ClearMedia => glass_still_control_fill(),
            Self::Tinted(color) => color.alpha(0.84),
        }
    }

    pub fn amoled_border(self) -> Color {
        match self {
            Self::Bar | Self::Control | Self::ClearMedia => control_border(),
            Self::Menu | Self::Popover | Self::Panel | Self::Sheet | Self::Notice => {
                border_elevated()
            }
            Self::Tinted(color) => color.alpha(0.42),
        }
    }

    pub fn frost(self) -> f32 {
        match self {
            Self::Bar => 10.0,
            Self::Control => 9.5,
            Self::Menu | Self::Popover => 18.0,
            Self::Panel | Self::Sheet | Self::Notice => 20.0,
            Self::ClearMedia => 7.5,
            Self::Tinted(_) => 10.0,
        }
    }

    pub fn saturation(self) -> f32 {
        match self {
            Self::Bar => 1.55,
            Self::Control => 1.52,
            Self::Menu | Self::Popover => 1.48,
            Self::Panel | Self::Sheet | Self::Notice => 1.45,
            Self::ClearMedia => 1.50,
            Self::Tinted(_) => 1.30,
        }
    }

    pub fn tint(self) -> Color {
        match self {
            Self::Bar | Self::Control => BG.alpha(0.46),
            Self::Menu | Self::Popover => BG.alpha(0.54),
            Self::Panel | Self::Sheet | Self::Notice => BG.alpha(0.56),
            Self::ClearMedia => BG.alpha(0.44),
            Self::Tinted(color) => color.alpha(0.52),
        }
    }
}

pub fn apply_glass(el: El, surface: ExoGlass) -> El {
    el.backdrop_blur(surface.frost())
        .backdrop_saturate(surface.saturation())
        .fill(surface.tint())
}

pub fn apply_glass_over(el: El, surface: ExoGlass, backdrop: GlassBackdrop) -> El {
    match backdrop {
        GlassBackdrop::Media => apply_glass(el, surface),
        GlassBackdrop::Black => el.fill(surface.still_fill()),
    }
}

pub fn apply_glass_opt(el: El, surface: ExoGlass, enabled: bool) -> El {
    apply_glass_over(el, surface, GlassBackdrop::from_media(enabled))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::bad;
    use rune::render::KIND_BACKDROP_BLUR;
    use rune::{Cx, Env, Runtime, el, row};

    fn blur_records(rt: &Runtime<impl Sized>) -> Vec<f32> {
        rt.instances
            .iter()
            .filter(|i| i.params[1] == KIND_BACKDROP_BLUR)
            .map(|i| i.params[0])
            .collect()
    }

    #[test]
    fn every_surface_emits_one_backdrop_blur_at_its_frost() {
        let surfaces = [
            ExoGlass::Bar,
            ExoGlass::Menu,
            ExoGlass::Popover,
            ExoGlass::Panel,
            ExoGlass::Sheet,
            ExoGlass::Notice,
            ExoGlass::Control,
            ExoGlass::ClearMedia,
            ExoGlass::Tinted(bad()),
        ];
        for surface in surfaces {
            let view = |s: &ExoGlass, _: &mut Cx<ExoGlass>| {
                apply_glass(el().key("probe").size(160.0, 44.0).hit(), *s)
            };
            let mut rt = Runtime::new(surface, view, (400.0, 200.0), Env::new(true, 1.0));
            rt.frame(0.0);
            rt.pointer_move(80.0, 22.0);
            rt.frame(1.0 / 60.0);
            let records = blur_records(&rt);
            assert_eq!(records.len(), 1, "{surface:?}: {records:?}");
            assert!(
                (records[0] - surface.frost()).abs() < 0.01,
                "{surface:?}: blur sigma {} != frost {}",
                records[0],
                surface.frost()
            );
        }
    }

    #[test]
    fn reduced_transparency_drops_backdrop_blur_records() {
        let view = |_: &(), _: &mut Cx<()>| {
            row()
                .key("bar")
                .size(400.0, 44.0)
                .gap(8.0)
                .child(apply_glass(
                    el().key("pill-a").size(120.0, 36.0).hit(),
                    ExoGlass::Bar,
                ))
                .child(apply_glass(
                    el().key("pill-b").size(120.0, 36.0).hit(),
                    ExoGlass::Bar,
                ))
        };
        let mut rt = Runtime::new((), view, (800.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(blur_records(&rt).len(), 2);
        rt.set_system_reduced_transparency(true);
        rt.frame(1.0 / 60.0);
        assert_eq!(blur_records(&rt).len(), 0);
    }

    #[test]
    fn adaptive_glass_shuts_off_over_black_with_zero_gpu_passes_and_activates_over_media() {
        let view = |over_media: &bool, _: &mut Cx<bool>| {
            let backdrop = GlassBackdrop::from_media(*over_media);
            row()
                .key("adaptive-bar")
                .size(400.0, 44.0)
                .gap(8.0)
                .child(apply_glass_over(
                    el().key("adaptive-pill").size(140.0, 36.0).radius(18.0),
                    ExoGlass::Bar,
                    backdrop,
                ))
                .child(apply_glass_over(
                    el().key("adaptive-sheet").size(200.0, 120.0).radius(18.0),
                    ExoGlass::Sheet,
                    backdrop,
                ))
        };
        let mut rt = Runtime::new(false, view, (800.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(
            blur_records(&rt).len(),
            0,
            "over-black chrome must emit 0 backdrop blur passes"
        );
        let pill_rect = rt.presented("adaptive-pill").expect("adaptive-pill").0;
        let pill_fills: Vec<[f32; 4]> = rt
            .instances
            .iter()
            .filter(|i| {
                (i.rect[0] - pill_rect[0]).abs() < 1.0
                    && (i.rect[1] - pill_rect[1]).abs() < 1.0
                    && (i.rect[2] - pill_rect[2]).abs() < 1.0
                    && (i.rect[3] - pill_rect[3]).abs() < 1.0
            })
            .map(|i| i.fill)
            .collect();
        assert!(
            pill_fills
                .iter()
                .any(|f| f[0] == 0.0 && f[1] == 0.0 && f[2] == 0.0 && f[3] == 1.0),
            "over-black pill must render pure #000000 fill: {pill_fills:?}"
        );
        rt.update(|s, _| *s = true);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            blur_records(&rt).len(),
            2,
            "over-media chrome must emit backdrop blur passes"
        );
    }
}
