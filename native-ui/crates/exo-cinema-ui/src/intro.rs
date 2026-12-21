use crate::state::{AppState, Route};
use exo_kit::PixelsExt;
use exo_kit::intro::{
    self, INTRO_LAND, INTRO_TILE, IntroCue, IntroPhase, Pose, baked, ease, placed,
};
use rune::{Beat, El, Pixels, SurfaceFit};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

const PLATE_PNG: &[u8] = include_bytes!("../assets/intro/plate.png");
const TICKET_PNG: &[u8] = include_bytes!("../assets/intro/ticket.png");
const PUNCH_PNGS: [&[u8]; 5] = [
    include_bytes!("../assets/intro/punch-0.png"),
    include_bytes!("../assets/intro/punch-1.png"),
    include_bytes!("../assets/intro/punch-2.png"),
    include_bytes!("../assets/intro/punch-3.png"),
    include_bytes!("../assets/intro/punch-4.png"),
];
/// Each punch's centre, in tile units, top to bottom along the slanted perforation.
const PUNCHES: [(f32, f32); 5] = [
    (135.06, 64.8),
    (132.03, 80.4),
    (129.00, 96.0),
    (125.97, 111.6),
    (122.94, 127.2),
];
const SLANT: f32 = 11.0 * std::f32::consts::PI / 180.0;
/// How long a slow host may keep the intro breathing before it hands over to the app's own
/// connecting view.
const MAX_HOLD: f64 = 2.5;

struct Art {
    plate: Pixels,
    ticket: Pixels,
    punches: [Pixels; 5],
}

thread_local! {
    static ART: RefCell<Option<Rc<Art>>> = const { RefCell::new(None) };
}

fn decode() -> Option<Art> {
    let punch = |i: usize| Pixels::from_png(PUNCH_PNGS[i]).ok();
    Some(Art {
        plate: Pixels::from_png(PLATE_PNG).ok()?,
        ticket: Pixels::from_png(TICKET_PNG).ok()?,
        punches: [punch(0)?, punch(1)?, punch(2)?, punch(3)?, punch(4)?],
    })
}

fn art() -> Option<Rc<Art>> {
    ART.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = decode().map(Rc::new);
        }
        slot.clone()
    })
}

/// Decodes the intro's layers ahead of its first frame.
pub fn warm() -> bool {
    art().is_some()
}

fn release() {
    ART.with_borrow_mut(|slot| *slot = None);
}

/// The app behind the cover has something to show: sign-in or onboarding, the player, or a
/// library that has started loading, since Home lays out its skeleton until the rows arrive. A
/// slow media server never keeps the intro on screen.
fn settled(s: &AppState) -> bool {
    matches!(s.route, Route::SignIn | Route::Onboarding | Route::Player)
        || s.rpc.is_none()
        || crate::shell::library_load_started()
}

/// Moves the intro on, returning whether the view needs rebuilding.
pub fn tick(s: &mut AppState, now: f64, tx: &mut rune::Tx) -> bool {
    if !s.intro.covers() {
        return false;
    }
    let started = match s.intro {
        IntroPhase::Playing { start } | IntroPhase::Holding { start } => Some(start),
        _ => None,
    };
    let overdue = started.is_some_and(|start| now >= start + INTRO_LAND + MAX_HOLD);
    let ready = (s.host_connected && settled(s)) || overdue;
    s.intro_ready_since = ready.then(|| s.intro_ready_since.unwrap_or(now));
    let cue = IntroCue {
        now,
        ready_since: s.intro_ready_since,
        visible: tx.window_visible(),
        reduced: s.prefs.reduced_motion || s.system_reduced_motion.get(),
        skip: s.intro_skip,
    };
    let (next, wake) = s.intro.step(cue);
    let wake = wake.or(match next {
        IntroPhase::Holding { start } => Some(start + INTRO_LAND + MAX_HOLD),
        _ => None,
    });
    exo_kit::sync_motion_wake(tx, intro::INTRO_WAKE, &mut s.intro_wake, wake);
    s.intro_held |= matches!(next, IntroPhase::Holding { .. });
    let changed = next != s.intro;
    s.intro = next;
    if changed && next == IntroPhase::Done {
        release();
    }
    changed
}

fn ticket_pose(t: f64) -> Pose {
    let fly = ease::at(ease::FLIGHT, t, 0.035, 0.30);
    let settle = ease::at(ease::SOFT, t, 0.335, 0.18);
    let y = if fly < 1.0 {
        ease::mix(90.0, -3.0, fly)
    } else {
        ease::mix(-3.0, 0.0, settle)
    };
    Pose {
        opacity: ease::at(ease::QUICK, t, 0.035, 0.13),
        scale: ease::mix(0.96, 1.0, fly),
        x: -y * SLANT.tan(),
        y,
        rotate: -0.08 * (1.0 - fly),
    }
}

fn punch_pose(i: usize, t: f64) -> Pose {
    let p = 0.26 + 0.04 * i as f64;
    let out = ease::at(ease::QUICK, t, p, 0.15);
    Pose {
        opacity: 1.0 - ease::at(ease::SOFT, t, p + 0.01, 0.11),
        scale: ease::mix(1.0, 1.15, out),
        x: 5.0 * out,
        y: -3.0 * out,
        rotate: 0.25 * out,
    }
}

fn punch_track(i: usize) -> rune::Sequence {
    static SEQ: [OnceLock<Box<[Beat]>>; 5] = [const { OnceLock::new() }; 5];
    rune::Sequence::new(SEQ[i].get_or_init(|| intro::bake(INTRO_LAND, |t| punch_pose(i, t))))
}

fn punch(i: usize, art: &Art) -> El {
    let (x, y) = PUNCHES[i];
    let corner = |v: f32| (v * 2.0).round() * 0.5 - 6.0;
    placed(corner(x), corner(y), 12.0, 12.0)
        .key(format!("intro-punch-{i}"))
        .pixels_fit(&art.punches[i], SurfaceFit::Fill)
        .sequence(punch_track(i))
}

fn ticket(art: &Art, pushing: bool) -> El {
    static SEQ: OnceLock<Box<[Beat]>> = OnceLock::new();
    let mut group = placed(0.0, 0.0, INTRO_TILE, INTRO_TILE)
        .key("intro-ticket")
        .sequence(if pushing {
            intro::glyph_push()
        } else {
            baked(&SEQ, INTRO_LAND, ticket_pose)
        })
        .child(
            placed(0.0, 0.0, INTRO_TILE, INTRO_TILE)
                .key("intro-ticket-art")
                .pixels_fit(&art.ticket, SurfaceFit::Fill),
        );
    if !pushing {
        for i in 0..PUNCHES.len() {
            group = group.child(punch(i, art));
        }
    }
    group
}

fn plate(art: &Art, pushing: bool) -> El {
    static SEQ: OnceLock<Box<[Beat]>> = OnceLock::new();
    let seq = if pushing {
        intro::plate_push()
    } else {
        baked(&SEQ, INTRO_LAND, |t| intro::plate_pose(t, (0.0, 8.0)))
    };
    intro::plate(&art.plate, seq)
}

/// The intro over the window from its first black frame until it has handed over to the app.
pub fn overlay(s: &AppState, window: (f32, f32)) -> Option<El> {
    if !s.intro.covers() {
        return None;
    }
    let root = intro::intro_root("cinema-intro", "Starting Exo Cinema", s.intro);
    let root = if s.intro.holds_input() {
        root.hit().on_press(|s: &mut AppState| s.intro_skip = true)
    } else {
        root
    };
    let Some(art) = art().filter(|_| s.intro.plays()) else {
        return Some(root.child(intro::intro_cover(s.intro, 1.0, false, None)));
    };
    let pushing = matches!(s.intro, IntroPhase::Pushing { .. });
    let holding = matches!(s.intro, IntroPhase::Holding { .. });
    let breathing = holding || (pushing && s.intro_held);
    let scale = intro::intro_scale(window);
    let feed = -std::f32::consts::FRAC_PI_2;
    let mut parts = vec![plate(&art, pushing), ticket(&art, pushing)];
    if holding {
        parts.push(intro::face_scan(feed, SLANT));
    }
    let tile = intro::intro_tile(s.intro, parts);
    Some(
        root.child(intro::intro_cover(
            s.intro,
            scale,
            breathing,
            Some(&art.plate),
        ))
        .child(intro::intro_stage("intro-stage", scale, [tile])),
    )
}

#[cfg(test)]
mod frames {
    use crate::state::AppState;
    use exo_kit::intro::{INTRO_LAND, INTRO_PUSH, INTRO_SETTLE, IntroPhase};
    use exo_kit::proof::Proof;

    /// Seconds the host stays unconnected past the landing, to review the hold (EXO_INTRO_HOLD).
    fn hold() -> f64 {
        std::env::var("EXO_INTRO_HOLD")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0)
    }

    #[test]
    #[ignore = "writes the startup intro's frames to EXO_PROOF_DIR"]
    fn render_intro_frames() {
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(render_intro_frames_inner)
            .expect("spawn")
            .join()
            .expect("render");
    }

    fn render_intro_frames_inner() {
        let dir = exo_kit::proof::out_dir("exo-cinema-intro-frames");
        let fps: f64 = std::env::var("EXO_INTRO_FPS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30.0);
        let sizes: Vec<(u32, u32)> = match std::env::var("EXO_INTRO_SIZES").ok().as_deref() {
            Some("all") => vec![(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440)],
            Some("big") => vec![(2560, 1440)],
            _ => vec![(1280, 720)],
        };
        let mut proof = Proof::new();
        for (w, h) in sizes {
            let mut s = AppState::demo_fixture("home");
            s.intro = IntroPhase::Waiting(0);
            s.host_connected = hold() <= 0.0;
            let mut rt = Proof::runtime(s, crate::shell::view, (w as f32, h as f32), 1.0);
            rt.poll = Some(|s: &mut AppState, now, tx| {
                let start = match s.intro {
                    IntroPhase::Playing { start } | IntroPhase::Holding { start } => Some(start),
                    _ => None,
                };
                if start.is_some_and(|start| now >= start + INTRO_LAND + hold()) {
                    s.host_connected = true;
                }
                super::tick(s, now, tx)
            });
            let mut waited = 0.0;
            while !matches!(rt.state.intro, IntroPhase::Playing { .. }) {
                rt.frame(1.0 / 60.0);
                waited += 1.0 / 60.0;
                assert!(waited < 1.0, "the intro never started");
            }
            let held = if hold() > 0.0 {
                hold() + INTRO_SETTLE
            } else {
                0.0
            };
            let frames = ((INTRO_LAND + held + INTRO_PUSH + 0.2) * fps).ceil() as usize;
            for k in 0..=frames {
                rt.frame(if k == 0 { 0.0 } else { 1.0 / fps });
                let ms = (k as f64 / fps * 1000.0).round() as u32;
                proof.save(&mut rt, (w, h), &dir.join(format!("{w}x{h}-{ms:04}.png")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::state::AppState;
    use exo_kit::intro::{INTRO_LAND, INTRO_SETTLE, IntroPhase};

    fn runtime(s: AppState) -> rune::Runtime<AppState> {
        let mut rt = rune::Runtime::new(
            s,
            crate::shell::view,
            (1280.0, 720.0),
            rune::Env::new(true, 1.0),
        );
        rt.poll = Some(|s: &mut AppState, now, tx| super::tick(s, now, tx));
        rt
    }

    fn run_until(rt: &mut rune::Runtime<AppState>, t: f64) {
        while rt.clock() < t {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn ticket_is_complete_at_handover_and_uses_cropped_holes() {
        assert_eq!(super::ticket_pose(INTRO_LAND), super::Pose::REST);
        let art = super::decode().unwrap();
        let (width, _, ticket) = art.ticket.to_rgba().unwrap();
        for (index, punch) in art.punches.iter().enumerate() {
            assert_eq!(super::punch_pose(index, INTRO_LAND).opacity, 0.0);
            let (w, h, rgba) = punch.to_rgba().unwrap();
            assert_eq!((w, h), (24, 24));
            let (x, y) = super::PUNCHES[index];
            let cx = (2.0 * x).round() as usize;
            let cy = (2.0 * y).round() as usize;
            let alpha = |u: usize, v: usize| ticket[(v * width as usize + u) * 4 + 3] as u32;
            assert_eq!(alpha(cx, cy), 0);
            for j in 0..24 {
                for i in 0..24 {
                    let under = alpha(cx + i - 12, cy + j - 12);
                    let over = rgba[4 * (j * 24 + i) + 3] as u32;
                    assert!(over + under * (255 - over) / 255 >= 254);
                }
            }
        }
    }

    #[test]
    fn a_library_still_loading_never_holds_the_intro() {
        let mut s = AppState::demo_fixture("home");
        s.library.loading = true;
        s.intro = IntroPhase::Playing { start: 0.0 };
        let mut rt = runtime(s);
        run_until(&mut rt, INTRO_LAND + 0.02);
        assert!(
            matches!(rt.state.intro, IntroPhase::Pushing { .. }),
            "Home shows its skeleton, so the intro lets go on time: {:?}",
            rt.state.intro
        );
        assert!(!rt.state.intro_held);
    }

    #[test]
    fn a_host_still_connecting_holds_the_intro_with_its_light_moving() {
        let mut s = AppState::demo_fixture("home");
        s.host_connected = false;
        s.intro = IntroPhase::Playing { start: 0.0 };
        let mut rt = runtime(s);
        run_until(&mut rt, INTRO_LAND + 0.4);
        assert!(matches!(rt.state.intro, IntroPhase::Holding { .. }));
        assert_eq!(rt.state.intro_wake, Some(INTRO_LAND + super::MAX_HOLD));
        assert!(rt.find("intro-breath").is_some());
        assert!(
            rt.find("intro-scan").is_some(),
            "light keeps crossing the face while it waits"
        );
        rt.state.host_connected = true;
        run_until(&mut rt, INTRO_LAND + 0.4 + INTRO_SETTLE + 0.05);
        assert!(matches!(rt.state.intro, IntroPhase::Pushing { .. }));
        assert!(
            rt.find("intro-scan").is_none(),
            "the scan stays on the face instead of riding the tile past the viewer"
        );
    }
}
