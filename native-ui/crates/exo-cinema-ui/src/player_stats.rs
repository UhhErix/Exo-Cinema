use crate::player::{
    GlassSurfaceKind, clear_glass_slot, player_surface_border, player_surface_fill,
    report_glass_slot,
};
use crate::state::AppState;
use exo_kit::{
    BadgeTone, FG, IconBtn, RADIUS_PANEL, divider, fg_faint, fg_muted, icon_close, status_badge,
    type_label, type_mono, type_section, type_small, warn,
};
use rune::{Cx, El, col, el, row, text};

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
                .color(fg_faint())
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
        format!("{read_ahead:.1} s ahead · {:.1} Mbps", stats.cache_speed_mbps)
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
        status_badge("HDR10 / PQ".into(), BadgeTone::Good)
    } else {
        status_badge("SDR".into(), BadgeTone::Neutral)
    });
    if state.player.rtx_vsr {
        badges = badges.child(status_badge("RTX VSR Active".into(), BadgeTone::Good));
    }
    if state.player.rtx_hdr {
        badges = badges.child(status_badge("RTX Video HDR".into(), BadgeTone::Good));
    }
    if state.player.anime {
        badges = badges.child(status_badge("ArtCNN".into(), BadgeTone::Good));
    }
    if stats.video_glass_ok {
        badges = badges.child(status_badge("GPU Glass".into(), BadgeTone::Neutral));
    }

    let mut rows = col()
        .w_full()
        .gap(7.0)
        .child(reading_row("VIDEO", res_line))
        .child(reading_row("TRANSFER", color_line))
        .child(reading_row("DECODER", decoder_line))
        .child(reading_row("GPU", gpu_adapter_label(&state.tuning_summary)))
        .child(reading_row("FRAME RATE", fps_line))
        .child(reading_row("CACHE", cache_line))
        .child(reading_row("AUDIO", audio_line));

    if !stats.picture_text.is_empty() {
        rows = rows.child(reading_row("PICTURE", stats.picture_text.clone()));
    }
    if !stats.motion_text.is_empty() {
        rows = rows.child(reading_row("MOTION", stats.motion_text.clone()));
    }

    let mut panel = col()
        .key("player-stats-panel")
        .w(376.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .border(1.0, player_surface_border(state, GlassSurfaceKind::Panel))
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "stats", GlassSurfaceKind::Panel, rect, RADIUS_PANEL);
            tx.live_only();
        })
        .child(
            row()
                .w_full()
                .px(16.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .child(text("Playback Readings").font(type_section()).color(FG))
                .child(
                    IconBtn::quiet(
                        "player-stats-close",
                        "Close playback readings",
                        icon_close(14.0, fg_muted()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.stats_open = false;
                        clear_glass_slot(s, "stats");
                    }),
                ),
        )
        .child(divider())
        .child(
            col()
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(12.0)
                .child(badges)
                .child(rows),
        );

    if stats.buffer_slow {
        panel = panel.child(
            el().w_full()
                .px(16.0)
                .pb(12.0)
                .child(
                    text("Slow link detected · buffering ahead")
                        .font(type_small())
                        .color(warn()),
                ),
        );
    }

    el().pin(None, Some(58.0), Some(14.0), None).child(panel)
}
