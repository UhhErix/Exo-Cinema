use crate::tokens::{
    BG, border_elevated, control_border, glass_still_control_fill, glass_still_panel_fill,
};
use rune::{Color, El, GlassPolicy, LiquidGlass};

pub const EXO_GLASS_POLICY: GlassPolicy = GlassPolicy::Glass;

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

    pub fn to_liquid_glass(self) -> LiquidGlass {
        const LIGHT_ANGLE: f32 = -std::f32::consts::FRAC_PI_4 * 3.0;
        match self {
            Self::Bar => LiquidGlass::clear()
                .frost(10.0)
                .saturation(1.55)
                .refraction(0.55)
                .bevel(5.0)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.18, 0.08, 0.09)
                .sheen(0.0, 0.0)
                .specular(0.42, LIGHT_ANGLE)
                .tint(BG.alpha(0.46))
                .still(self.still_fill())
                .cursor_light(false)
                .shadow(false),
            Self::Control => LiquidGlass::clear()
                .frost(9.5)
                .saturation(1.52)
                .refraction(0.52)
                .bevel(5.0)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.18, 0.08, 0.09)
                .sheen(0.0, 0.0)
                .specular(0.40, LIGHT_ANGLE)
                .tint(BG.alpha(0.46))
                .still(self.still_fill())
                .cursor_light(false)
                .shadow(false),
            Self::Menu | Self::Popover => LiquidGlass::clear()
                .frost(18.0)
                .saturation(1.48)
                .refraction(0.45)
                .bevel(6.0)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.20, 0.09, 0.10)
                .sheen(0.0, 0.0)
                .specular(0.36, LIGHT_ANGLE)
                .tint(BG.alpha(0.54))
                .still(self.still_fill())
                .cursor_light(false)
                .shadow(false),
            Self::Panel | Self::Sheet | Self::Notice => LiquidGlass::clear()
                .frost(20.0)
                .saturation(1.45)
                .refraction(0.42)
                .bevel(6.5)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.20, 0.09, 0.10)
                .sheen(0.0, 0.0)
                .specular(0.34, LIGHT_ANGLE)
                .tint(BG.alpha(0.56))
                .still(self.still_fill())
                .cursor_light(false)
                .shadow(false),
            Self::ClearMedia => LiquidGlass::clear()
                .frost(7.5)
                .saturation(1.50)
                .refraction(0.58)
                .bevel(4.5)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.20, 0.08, 0.09)
                .sheen(0.0, 0.0)
                .specular(0.44, LIGHT_ANGLE)
                .tint(BG.alpha(0.44))
                .still(self.still_fill())
                .cursor_light(false)
                .shadow(false),
            Self::Tinted(color) => LiquidGlass::clear()
                .frost(10.0)
                .saturation(1.30)
                .refraction(0.50)
                .bevel(5.0)
                .dispersion(0.0)
                .rim_width(1.0)
                .rim(0.20, 0.08, 0.09)
                .sheen(0.0, 0.0)
                .specular(0.38, LIGHT_ANGLE)
                .tint(color.alpha(0.52))
                .still(color.alpha(0.84))
                .cursor_light(false)
                .shadow(false),
        }
    }
}

pub fn exo_glass(surface: ExoGlass) -> LiquidGlass {
    surface.to_liquid_glass()
}

pub fn apply_glass(el: El, surface: ExoGlass) -> El {
    el.liquid_glass(exo_glass(surface))
}

pub fn apply_glass_over(el: El, surface: ExoGlass, backdrop: GlassBackdrop) -> El {
    match backdrop {
        GlassBackdrop::Media => apply_glass(el, surface),
        GlassBackdrop::Black => el
            .fill(surface.still_fill())
            .border(1.0, surface.amoled_border()),
    }
}

pub fn apply_glass_opt(el: El, surface: ExoGlass, enabled: bool) -> El {
    apply_glass_over(el, surface, GlassBackdrop::from_media(enabled))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::bad;
    use rune::render::KIND_LIQUID_GLASS;
    use rune::{Cx, Env, GlassTier, Runtime, el, row};

    #[test]
    fn no_surface_follows_the_cursor_or_casts_fake_shadows() {
        const FLAG_CURSOR_LIGHT: u32 = 8;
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
            let glass = surface.to_liquid_glass();
            assert!(!glass.is_interactive(), "{surface:?}");
            assert!(!glass.is_identity(), "{surface:?}");
            let view = |s: &ExoGlass, _: &mut Cx<ExoGlass>| {
                apply_glass(el().key("probe").size(160.0, 44.0).hit(), *s)
            };
            let mut rt = Runtime::new(surface, view, (400.0, 200.0), Env::new(true, 1.0));
            rt.set_glass_policy(EXO_GLASS_POLICY);
            rt.frame(0.0);
            rt.pointer_move(80.0, 22.0);
            rt.frame(1.0 / 60.0);
            let sh = rt
                .liquid_glass_frame()
                .shapes
                .first()
                .unwrap_or_else(|| panic!("{surface:?}: missing shape"));
            let flags = sh.light[1].round() as u32;
            assert_eq!(
                flags & FLAG_CURSOR_LIGHT,
                0,
                "{surface:?}: cursor-following hover shine must be disabled"
            );
            assert_eq!(
                sh.extra[0], 0.0,
                "{surface:?}: fake outer drop shadow must be disabled"
            );
            assert_eq!(
                sh.glow[3], 0.0,
                "{surface:?}: pointer touch glow must be disabled"
            );
            assert_eq!(
                sh.bend[2], 0.0,
                "{surface:?}: rainbow chromatic dispersion must be disabled"
            );
            assert_eq!(
                sh.inner[3], 0.0,
                "{surface:?}: milky top sheen wash must be disabled"
            );
        }
    }

    #[test]
    fn runtime_keeps_glass_without_transparency_effects_and_goes_solid_in_contrast_themes() {
        let view = |_: &(), _: &mut Cx<()>| {
            row()
                .key("bar")
                .size(400.0, 44.0)
                .gap(8.0)
                .glass_container(10.0)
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
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);

        let lg_draws = rt
            .instances
            .iter()
            .filter(|i| i.params[1] == KIND_LIQUID_GLASS)
            .count();
        assert_eq!(lg_draws, 1);
        assert_eq!(rt.liquid_glass_frame().shapes.len(), 2);
        assert!(rt.glass_on());

        rt.set_system_reduced_transparency(true);
        rt.frame(1.0 / 60.0);
        assert!(rt.glass_on());
        assert_eq!(rt.liquid_glass_frame().shapes.len(), 2);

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
        rt.set_system_reduced_transparency(false);
        rt.set_system_contrast(Some(night_sky));
        rt.set_system_increased_contrast(true);
        rt.frame(2.0 / 60.0);
        assert!(!rt.glass_on());

        rt.set_system_contrast(None);
        rt.set_system_increased_contrast(false);
        rt.set_system_reduced_motion(true);
        rt.frame(3.0 / 60.0);
        assert!(rt.glass_on());
        let (px, py) = rt.find("pill-a").expect("pill-a");
        rt.pointer_move(px, py);
        rt.pointer_down(px, py);
        rt.frame(4.0 / 60.0);
        rt.frame(5.0 / 60.0);
        let sh_rm = rt.liquid_glass_frame().shapes[0];
        assert_eq!(sh_rm.glow[3], 0.0);

        rt.pointer_up(px, py);
        rt.set_glass_tier_override(Some(GlassTier::Solid));
        rt.frame(6.0 / 60.0);
        assert_eq!(rt.glass_tier(), GlassTier::Solid);
        assert!(!rt.glass_on());
        assert!(rt.liquid_glass_frame().shapes.is_empty());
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
        rt.set_glass_policy(EXO_GLASS_POLICY);
        rt.frame(0.0);

        let black_draws = rt
            .instances
            .iter()
            .filter(|i| i.params[1] == KIND_LIQUID_GLASS)
            .count();
        assert_eq!(
            black_draws, 0,
            "over-black chrome must emit 0 GPU glass passes"
        );
        assert!(
            rt.liquid_glass_frame().shapes.is_empty(),
            "over-black chrome must register 0 LiquidGlass shapes"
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
        let media_draws = rt
            .instances
            .iter()
            .filter(|i| i.params[1] == KIND_LIQUID_GLASS)
            .count();
        assert!(
            media_draws >= 2,
            "over-media chrome must emit LiquidGlass passes"
        );
        assert_eq!(rt.liquid_glass_frame().shapes.len(), 2);
    }
}
