#[path = "../../../tests_common/proptest_harness.rs"]
mod prop;

use exo_kit::tokens::{scaled, set_text_scale, text_scale};
use prop::{PropSpec, for_all, shrink_f32};

#[test]
fn prop_text_scale_stays_finite_clamped_and_thread_isolated() {
    for_all(
        PropSpec {
            commit: "dc328fb0 (#165)",
            subsystem: "NativeUI/exo-kit",
            bug_class: "Extreme/NaN DPI text_scale poisoning layout geometry",
            invariant: "set_text_scale(s) always leaves text_scale() finite and within [0.75, 1.5], and scaled(px) finite for finite px across all f32 inputs including NaN/Inf/negative",
        },
        1000,
        0x4B49_5401,
        vec![
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -1.0,
            0.5,
            0.75,
            1.0,
            1.5,
            4.0,
        ],
        |rng| rng.edge_f32(-10.0, 10.0),
        |&s| shrink_f32(s),
        |&s| {
            set_text_scale(s);
            let got = text_scale();
            let out = scaled(14.0);
            // Reset to default so subsequent checks start clean
            set_text_scale(1.0);
            if !got.is_finite() || !(0.75..=1.5).contains(&got) {
                return Err(format!(
                    "set_text_scale({s:?}) left text_scale() = {got:?} outside [0.75, 1.5]"
                ));
            }
            if !out.is_finite() || out <= 0.0 {
                return Err(format!(
                    "scaled(14.0) = {out:?} after set_text_scale({s:?})"
                ));
            }
            Ok(())
        },
    );
}

#[test]
fn prop_text_scale_parallel_threads_never_race() {
    let handles: Vec<_> = [0.75f32, 0.9, 1.0, 1.25, 1.5]
        .into_iter()
        .map(|target| {
            std::thread::spawn(move || {
                set_text_scale(target);
                for _ in 0..500 {
                    assert!(
                        (text_scale() - target).abs() < 1e-6,
                        "thread-local text_scale raced: expected {target}, got {}",
                        text_scale()
                    );
                    std::thread::yield_now();
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
}
