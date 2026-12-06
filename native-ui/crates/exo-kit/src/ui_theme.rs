use crate::tokens::{
    BG, accent, control_fill, fg, fg_disabled, fg_secondary, fg_tertiary, focus_ring_color,
    hairline, hairline_strong, hover_fill, on_accent, pressed_fill, raised, scrim_fill, type_body,
    type_control, type_detail,
};
use rune_kit::Kit;

pub fn exo_rune_kit() -> Kit {
    let mut k = Kit::neutral(true);
    k.c.page = BG;
    k.c.bg_base = BG;
    k.c.bg_deep = raised();
    k.c.layer_01 = BG;
    k.c.layer_02 = raised();
    k.c.bg_inverse = fg();
    k.c.bg_contrast = fg();
    k.c.bg_button_neutral = control_fill();
    k.c.bg_accent = accent();
    k.c.submit_fg = on_accent();
    k.c.submit_icon = on_accent();
    k.c.text_base = fg();
    k.c.text_muted = fg_secondary();
    k.c.text_faint = fg_tertiary();
    k.c.text_inverse = on_accent();
    k.c.text_accent = fg();
    k.c.icon_base = fg();
    k.c.icon_muted = fg_secondary();
    k.c.icon_faint = fg_tertiary();
    k.c.icon_inverse = on_accent();
    k.c.border_muted = hairline();
    k.c.border_base = hairline();
    k.c.border_strong = hairline_strong();
    k.c.border_focus = focus_ring_color();
    k.c.hover = hover_fill();
    k.c.pressed = pressed_fill();
    k.c.scrim = scrim_fill();
    k.c.surface_base = BG;
    k.c.surface_raised = raised();
    k.c.surface_hover = hover_fill();
    k.c.knob = fg_disabled();
    k.c.knob_on = on_accent();
    k.c.success.icon = fg();
    k.c.success.fg = fg();
    k.c.warning.icon = fg();
    k.c.warning.fg = fg();
    k.c.danger.icon = fg();
    k.c.danger.fg = fg();
    k.ty.ui = type_body();
    k.ty.ui_medium = type_control();
    k.ty.ui_compact = type_body();
    k.ty.small = type_detail();
    k.ty.small_medium = type_detail();
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rune_kit_palette_is_the_stage_palette() {
        let k = exo_rune_kit();
        assert_eq!(k.c.page, BG);
        assert_eq!(k.c.surface_raised, raised());
        assert_eq!(k.c.text_faint, fg_tertiary());
    }
}
