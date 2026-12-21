#[derive(Clone, Copy, Debug)]
pub struct PropSpec {
    pub commit: &'static str,
    pub subsystem: &'static str,
    pub bug_class: &'static str,
    pub invariant: &'static str,
}

#[derive(Clone, Debug)]
pub struct PropRng {
    state: u64,
}

impl PropRng {
    pub fn new(seed: u64) -> Self {
        let override_mix = std::env::var("EXO_PROPTEST_SEED")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let s = seed ^ override_mix.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        Self {
            state: if s == 0 { 0xD1B5_4A32_D192_ED03 } else { s },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, max_excl: usize) -> usize {
        if max_excl <= 1 {
            return 0;
        }
        (self.next_u64() % (max_excl as u64)) as usize
    }

    pub fn edge_f32(&mut self, lo: f32, hi: f32) -> f32 {
        match self.next_usize(20) {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 0.0,
            4 => -0.0,
            5 => f32::MIN_POSITIVE,
            6 => f32::MAX,
            7 => f32::MIN,
            8 => lo,
            9 => hi,
            _ => {
                let u = ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
                (lo as f64 + (hi as f64 - lo as f64) * u) as f32
            }
        }
    }
}

pub fn shrink_f32(v: f32) -> Vec<f32> {
    if !v.is_finite() || v == 0.0 {
        return Vec::new();
    }
    vec![0.0, v * 0.5, v.trunc()]
        .into_iter()
        .filter(|c| c.to_bits() != v.to_bits())
        .collect()
}

fn eval_case<T, F>(val: &T, check: &mut F) -> Result<(), String>
where
    F: FnMut(&T) -> Result<(), String>,
{
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(val))) {
        Ok(res) => res,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "non-string panic payload".to_string()
            };
            Err(format!("PANIC: {msg}"))
        }
    }
}

pub fn for_all<T, G, S, F>(
    spec: PropSpec,
    trials: usize,
    seed: u64,
    edge_cases: Vec<T>,
    mut generate: G,
    mut shrink: S,
    mut check: F,
) where
    T: Clone + std::fmt::Debug,
    G: FnMut(&mut PropRng) -> T,
    S: FnMut(&T) -> Vec<T>,
    F: FnMut(&T) -> Result<(), String>,
{
    let mut rng = PropRng::new(seed);
    let mut fail_case: Option<(String, T, String)> = None;

    for (idx, val) in edge_cases.into_iter().enumerate() {
        if let Err(reason) = eval_case(&val, &mut check) {
            fail_case = Some((format!("edge#{idx}"), val, reason));
            break;
        }
    }
    if fail_case.is_none() {
        for trial in 0..trials {
            let val = generate(&mut rng);
            if let Err(reason) = eval_case(&val, &mut check) {
                fail_case = Some((format!("trial#{trial}"), val, reason));
                break;
            }
        }
    }
    if let Some((label, orig, orig_reason)) = fail_case {
        let mut best = orig.clone();
        let mut best_reason = orig_reason;
        let mut shrink_steps = 0usize;
        for _ in 0..128 {
            let mut improved = false;
            for cand in shrink(&best) {
                if let Err(reason) = eval_case(&cand, &mut check) {
                    best = cand;
                    best_reason = reason;
                    shrink_steps += 1;
                    improved = true;
                    break;
                }
            }
            if !improved {
                break;
            }
        }
        panic!(
            "\nPROPERTY VIOLATION [commit {}] ({} / {})\nInvariant: {}\nSeed: {} | Case: {} | Shrink steps: {}\nOriginal: {:?}\nMinimal: {:?}\nReason: {}\n",
            spec.commit,
            spec.subsystem,
            spec.bug_class,
            spec.invariant,
            seed,
            label,
            shrink_steps,
            orig,
            best,
            best_reason
        );
    }
}
