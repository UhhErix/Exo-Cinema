use crate::tokens::{FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, focus_ring_color, focus_ring_contrast};
use rune::{El, el};

pub fn focus_contrast(radius: f32, offset: f32) -> El {
    let width = offset.clamp(0.0, FOCUS_RING_WIDTH);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(radius)
        .inert()
        .a11y_hidden()
        .focus_ring(width, offset - width, focus_ring_contrast())
}

pub fn focus_rings_at(node: El, radius: f32, offset: f32) -> El {
    node.focus_ring(FOCUS_RING_WIDTH, offset, focus_ring_color())
        .child(focus_contrast(radius, offset))
}

pub fn focus_rings(node: El, radius: f32) -> El {
    focus_rings_at(node, radius, FOCUS_RING_OFFSET)
}

pub fn focus_within_rings(frame: El, field: El, radius: f32) -> El {
    frame
        .radius(radius)
        .focus_visible_within_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .child(field.w_full().radius(radius).focus_visible_within_ring(
            FOCUS_RING_OFFSET.min(FOCUS_RING_WIDTH),
            0.0,
            focus_ring_contrast(),
        ))
}
