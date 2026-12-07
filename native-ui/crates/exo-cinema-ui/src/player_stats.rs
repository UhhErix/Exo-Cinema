use crate::player::{GlassSurfaceKind, clear_glass_slot, player_surface_fill, report_glass_slot};
use crate::state::AppState;
use exo_kit::{
    ExoScrollBar, FG, IconBtn, RADIUS_RAISED, TOP_BAR_H, Tone, divider, fg_secondary, fg_tertiary,
    icon_close, status_text, type_label, type_mono, type_section, warn,
};
use rune::{Cx, El, ScrollSpec, col, el, row, text};

pub fn gpu_adapter_label(tuning: &str) -> String {
    let trimmed = tuning.trim();
    if trimmed.is_empty() {
        return "Hardware GPU".into();
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
        && let Some(gpu) = val.get("gpu").and_then(serde_json::Value::as_str)
        && !gpu.trim().is_empty()
    {
        return gpu.trim().to_string();
    }
    trimmed.to_string()
}

fn reading_row(label: &'static str, value: String) -> El {
    row()
        .w_full()
        .gap(12.0)
        .justify_between()
        .center_y()
        .child(
            text(label)
                .font(type_label())
                .color(fg_tertiary())
                .min_w(94.0),
        )
        .child(
            text(value)
                .font(type_mono())
                .color(FG)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let stats = &state.player.stats;
    let res_line = if stats.width > 0 && stats.height > 0 {
        format!(
            "{}×{} · {}",
            stats.width,
            stats.height,
            if stats.video_codec.is_empty() {
                "video"
            } else {
                stats.video_codec.as_str()
            }
        )
    } else if !stats.video_codec.is_empty() {
        stats.video_codec.clone()
    } else {
        "—".into()
    };

    let color_line = {
        let mut parts = Vec::new();
        if !stats.gamma.is_empty() {
            let g = match stats.gamma.as_str() {
                "pq" => "HDR10 / PQ",
                "hlg" => "HLG",
                other => other,
            };
            parts.push(g.to_string());
        }
        if !stats.primaries.is_empty() {
            parts.push(stats.primaries.to_uppercase());
        }
        if !stats.pixel_format.is_empty() {
            parts.push(stats.pixel_format.clone());
        }
        if parts.is_empty() {
            "SDR · BT.709".into()
        } else {
            parts.join(" · ")
        }
    };

    let decoder_line = if stats.hwdec.is_empty() || stats.hwdec == "no" {
        if stats.pixel_format.is_empty() {
            "Software".into()
        } else {
            format!("Software · {}", stats.pixel_format)
        }
    } else {
        format!("Hardware · {}", stats.hwdec)
    };

    let fps_line = if stats.fps > 0.0 {
        format!("{:.3} fps · 0 dropped", stats.fps)
    } else {
        "— · 0 dropped".into()
    };

    let read_ahead = (state.player.buffered - state.player.position).max(0.0);
    let cache_line = if stats.cache_speed_mbps > 0.0 {
        format!(
            "{read_ahead:.1} s ahead · {:.1} Mbps",
            stats.cache_speed_mbps
        )
    } else {
        format!("{read_ahead:.1} s ahead")
    };

    let passthrough = stats.audio_out_format.starts_with("spdif-");
    let audio_line = {
        let mut parts = Vec::new();
        if !stats.audio_codec.is_empty() {
            parts.push(stats.audio_codec.clone());
        }
        if !stats.audio_channels.is_empty() {
            parts.push(stats.audio_channels.clone());
        }
        if passthrough {
            parts.push("HDMI passthrough".into());
        } else if !stats.audio_out_format.is_empty() {
            parts.push(stats.audio_out_format.clone());
        }
        if parts.is_empty() {
            "—".into()
        } else {
            parts.join(" · ")
        }
    };

    let mut badges = row().w_full().gap(6.0).flex_wrap().center_y();
    badges = badges.child(if state.player.hdr {
        status_text("HDR10 / PQ".into(), Tone::Good)
    } else {
        status_text("SDR".into(), Tone::Neutral)
    });
    if state.player.rtx_vsr {
        badges = badges.child(status_text("RTX VSR Active".into(), Tone::Good));
    }
    if state.player.rtx_hdr {
        badges = badges.child(status_text("RTX Video HDR".into(), Tone::Good));
    }
    if state.player.anime {
        badges = badges.child(status_text("ArtCNN".into(), Tone::Good));
    }
    if stats.video_glass_ok {
        badges = badges.child(status_text("GPU Glass".into(), Tone::Neutral));
    }

    let mut rows = col()
        .w_full()
        .gap(7.0)
        .child(reading_row("Video", res_line))
        .child(reading_row("Transfer", color_line))
        .child(reading_row("Decoder", decoder_line))
        .child(reading_row("GPU", gpu_adapter_label(&state.tuning_summary)))
        .child(reading_row("Frame rate", fps_line))
        .child(reading_row("Cache", cache_line))
        .child(reading_row("Audio", audio_line));

    if !stats.picture_text.is_empty() {
        rows = rows.child(reading_row("Picture", stats.picture_text.clone()));
    }
    if !stats.motion_text.is_empty() {
        rows = rows.child(reading_row("Motion", stats.motion_text.clone()));
    }

    let panel_h = 560.0_f32.min((state.window_height - 196.0).max(180.0));
    let mut panel = col()
        .key("player-stats-panel")
        .w(376.0_f32.min((state.window_width - 28.0).max(240.0)))
        .max_h(panel_h)
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .clip_rounded(RADIUS_RAISED)
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "stats", GlassSurfaceKind::Panel, rect, RADIUS_RAISED);
            tx.live_only();
        })
        .child(
            row()
                .w_full()
                .px(16.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .child(text("Playback readings").font(type_section()).color(FG))
                .child(
                    IconBtn::quiet(
                        "player-stats-close",
                        "Close playback readings",
                        icon_close(14.0, fg_secondary()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.stats_open = false;
                        clear_glass_slot(s, "stats");
                    }),
                ),
        )
        .child(divider());

    let mut body = col()
        .w_full()
        .px(16.0)
        .py(14.0)
        .gap(12.0)
        .child(badges)
        .child(rows);
    if stats.buffer_slow {
        body = body.child(
            text("Slow link — buffering ahead")
                .font(type_label())
                .color(warn()),
        );
    }
    panel = panel.child(
        col()
            .key("player-stats-scroll")
            .w_full()
            .shrink()
            .min_h(0.0)
            .max_h((panel_h - 49.0).max(120.0))
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(body)
            .exo_scroll_bar(),
    );

    el().pin(Some(TOP_BAR_H + 12.0), Some(58.0), None, None)
        .child(panel)
}
