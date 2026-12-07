#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct PropSpec {
    pub commit: &'static str,
    pub subsystem: &'static str,
    pub bug_class: &'static str,
    pub invariant: &'static str,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct PropRng {
    state: u64,
}

#[allow(dead_code)]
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

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    pub fn next_u8(&mut self) -> u8 {
        (self.next_u64() >> 56) as u8
    }

    pub fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) != 0
    }

    pub fn next_usize(&mut self, max_excl: usize) -> usize {
        if max_excl <= 1 {
            return 0;
        }
        (self.next_u64() % (max_excl as u64)) as usize
    }

    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if lo >= hi {
            return lo;
        }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        (lo as i64 + (self.next_u64() % span) as i64) as i32
    }

    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if lo >= hi {
            return lo;
        }
        let span = (hi as i128 - lo as i128 + 1) as u128;
        if span >= u64::MAX as u128 {
            return self.next_u64() as i64;
        }
        lo.wrapping_add((self.next_u64() % (span as u64)) as i64)
    }

    pub fn range_u64(&mut self, lo: u64, hi: u64) -> u64 {
        if lo >= hi {
            return lo;
        }
        let span = hi.wrapping_sub(lo);
        if span == u64::MAX {
            return self.next_u64();
        }
        lo.wrapping_add(self.next_u64() % (span + 1))
    }

    pub fn unit_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit_f64()
    }

    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        self.range_f64(lo as f64, hi as f64) as f32
    }

    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.next_usize(items.len())]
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
            _ => self.range_f32(lo, hi),
        }
    }

    pub fn edge_f64(&mut self, lo: f64, hi: f64) -> f64 {
        match self.next_usize(20) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => 0.0,
            4 => -0.0,
            5 => f64::MIN_POSITIVE,
            6 => f64::MAX,
            7 => f64::MIN,
            8 => lo,
            9 => hi,
            _ => self.range_f64(lo, hi),
        }
    }

    pub fn edge_i64(&mut self) -> i64 {
        match self.next_usize(16) {
            0 => 0,
            1 => 1,
            2 => -1,
            3 => i64::MIN,
            4 => i64::MAX,
            5 => i32::MIN as i64,
            6 => i32::MAX as i64,
            7 => 86_400,
            8 => -86_400,
            _ => self.next_u64() as i64,
        }
    }

    pub fn bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.next_usize(max_len + 1);
        (0..len).map(|_| self.next_u8()).collect()
    }

    pub fn ascii_string(&mut self, max_len: usize) -> String {
        let len = self.next_usize(max_len + 1);
        let mut s = String::with_capacity(len);
        for _ in 0..len {
            let b = (0x20 + self.next_usize(95)) as u8;
            s.push(b as char);
        }
        s
    }

    pub fn adversarial_string(&mut self, max_len: usize) -> String {
        const TOKENS: &[&str] = &[
            "",
            " ",
            "\t",
            "\r\n",
            "\0",
            "..",
            "../",
            "..\\",
            "%2e%2e",
            "/",
            "\\",
            ":",
            "@",
            "?",
            "#",
            "'",
            "\"",
            "C:\\Windows\\System32",
            "CON",
            "NUL",
            "AUX",
            "COM1",
            "https://",
            "http://",
            "file://",
            "*",
            "_",
            "~",
            "`",
            "||",
            "<t:0:R>",
            "<t:-9223372036854775808:R>",
            "<@123456789012345678>",
            "<:pepe:123456789012345678>",
            "é",
            "🎮",
            "🇺🇸",
            "日本語",
        ];
        let parts = self.next_usize(max_len.min(12) + 1);
        let mut out = String::new();
        for _ in 0..parts {
            if self.next_bool() {
                out.push_str(self.choose(TOKENS));
            } else {
                let c = (0x20 + self.next_usize(95)) as u8 as char;
                out.push(c);
            }
            if out.len() >= max_len {
                break;
            }
        }
        out
    }
}

#[allow(dead_code)]
pub fn shrink_i32(v: i32) -> Vec<i32> {
    if v == 0 {
        return Vec::new();
    }
    let mut out = vec![0];
    if v < 0 && v != i32::MIN {
        out.push(-v);
    }
    out.push(v / 2);
    if v > 0 {
        out.push(v - 1);
    } else if v < 0 && v != i32::MIN {
        out.push(v + 1);
    }
    out.retain(|&c| c != v);
    out
}

#[allow(dead_code)]
pub fn shrink_i64(v: i64) -> Vec<i64> {
    if v == 0 {
        return Vec::new();
    }
    let mut out = vec![0];
    if v < 0 && v != i64::MIN {
        out.push(-v);
    }
    out.push(v / 2);
    if v > 0 {
        out.push(v - 1);
    } else if v < 0 && v != i64::MIN {
        out.push(v + 1);
    }
    out.retain(|&c| c != v);
    out
}

#[allow(dead_code)]
pub fn shrink_u64(v: u64) -> Vec<u64> {
    if v == 0 {
        return Vec::new();
    }
    let mut out = vec![0, v / 2, v - 1];
    out.retain(|&c| c != v);
    out
}

#[allow(dead_code)]
pub fn shrink_f32(v: f32) -> Vec<f32> {
    if !v.is_finite() || v == 0.0 {
        return Vec::new();
    }
    let mut out = vec![0.0, v * 0.5, v.trunc()];
    if v < 0.0 {
        out.push(-v);
    }
    out.retain(|c| c.to_bits() != v.to_bits());
    out
}

#[allow(dead_code)]
pub fn shrink_f64(v: f64) -> Vec<f64> {
    if !v.is_finite() || v == 0.0 {
        return Vec::new();
    }
    let mut out = vec![0.0, v * 0.5, v.trunc()];
    if v < 0.0 {
        out.push(-v);
    }
    out.retain(|c| c.to_bits() != v.to_bits());
    out
}

#[allow(dead_code)]
pub fn shrink_string(s: &str) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut out = vec![String::new()];
    if n > 1 {
        let mid = n / 2;
        out.push(chars[..mid].iter().collect());
        out.push(chars[mid..].iter().collect());
        let step = (n / 16).max(1);
        for i in (0..n).step_by(step) {
            let mut dropped = String::with_capacity(s.len());
            for (j, &ch) in chars.iter().enumerate() {
                if j != i {
                    dropped.push(ch);
                }
            }
            out.push(dropped);
        }
    }
    out.retain(|c| c != s);
    out
}

#[allow(dead_code)]
pub fn shrink_bytes(b: &[u8]) -> Vec<Vec<u8>> {
    if b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Vec::new()];
    if b.len() > 1 {
        let mid = b.len() / 2;
        out.push(b[..mid].to_vec());
        out.push(b[mid..].to_vec());
        let step = (b.len() / 16).max(1);
        for i in (0..b.len()).step_by(step) {
            let mut dropped = Vec::with_capacity(b.len() - 1);
            dropped.extend_from_slice(&b[..i]);
            dropped.extend_from_slice(&b[i + 1..]);
            out.push(dropped);
        }
    }
    for i in 0..b.len().min(8) {
        if b[i] != 0 {
            let mut zeroed = b.to_vec();
            zeroed[i] = 0;
            out.push(zeroed);
        }
    }
    out.retain(|c| c.as_slice() != b);
    out
}

#[allow(dead_code)]
pub fn shrink_vec<T: Clone>(v: &[T], shrink_elem: impl Fn(&T) -> Vec<T>) -> Vec<Vec<T>> {
    if v.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Vec::new()];
    if v.len() > 1 {
        let mid = v.len() / 2;
        out.push(v[..mid].to_vec());
        out.push(v[mid..].to_vec());
        let step = (v.len() / 16).max(1);
        for i in (0..v.len()).step_by(step) {
            let mut dropped = Vec::with_capacity(v.len() - 1);
            dropped.extend_from_slice(&v[..i]);
            dropped.extend_from_slice(&v[i + 1..]);
            out.push(dropped);
        }
    }
    for (i, elem) in v.iter().enumerate().take(8) {
        for shrunk in shrink_elem(elem).into_iter().take(3) {
            let mut next = v.to_vec();
            next[i] = shrunk;
            out.push(next);
        }
    }
    out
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

#[allow(dead_code)]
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
            let candidates = shrink(&best);
            let mut improved = false;
            for cand in candidates {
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
            "\nPROPERTY VIOLATION [commit {}] ({} / {})\n\
             Invariant: {}\n\
             Seed: {} | Case: {} | Shrink steps: {}\n\
             Original failing input: {:?}\n\
             Minimal counterexample: {:?}\n\
             Reason: {}\n",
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
