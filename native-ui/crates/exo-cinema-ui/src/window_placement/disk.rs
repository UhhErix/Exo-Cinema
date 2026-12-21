use rune::WindowPlacement;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

const SCHEMA: u8 = 1;
type Frame = ((i32, i32), (u32, u32));

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    schema: u8,
    position: (i32, i32),
    content_size: (u32, u32),
    scale: f64,
    maximized: bool,
    restore: Option<Frame>,
}

impl Saved {
    fn validated(self) -> io::Result<Self> {
        let valid = |((x, y), (w, h)): Frame| {
            x.unsigned_abs() <= 131_072
                && y.unsigned_abs() <= 131_072
                && (320..=16_384).contains(&w)
                && (240..=16_384).contains(&h)
                && w * h <= 64 * 1024 * 1024
        };
        if self.schema != SCHEMA
            || !(0.5..=8.0).contains(&self.scale)
            || !valid((self.position, self.content_size))
            || !self
                .restore
                .is_none_or(|frame| self.maximized && valid(frame))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid window placement",
            ));
        }
        Ok(self)
    }

    pub(super) fn capture(p: WindowPlacement) -> Option<Self> {
        if p.minimized || p.full_screen {
            return None;
        }
        Self {
            schema: SCHEMA,
            position: p.position,
            content_size: p.content_size,
            scale: p.scale,
            maximized: p.maximized,
            restore: p.restore,
        }
        .validated()
        .ok()
    }

    pub(super) fn placement(self) -> WindowPlacement {
        WindowPlacement {
            position: self.position,
            content_size: self.content_size,
            scale: self.scale,
            maximized: self.maximized,
            restore: self.restore,
            ..Default::default()
        }
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(4097).read_to_end(&mut bytes)?;
    if bytes.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "window placement too large",
        ));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) fn load(path: &Path) -> io::Result<(Option<Saved>, Option<WindowPlacement>)> {
    match read_json::<Saved>(path) {
        Ok(saved) => {
            let saved = saved.validated()?;
            Ok((Some(saved), Some(saved.placement())))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok((None, None)),
        Err(err) => Err(err),
    }
}

pub(super) fn write(path: &Path, saved: Saved) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let data = serde_json::to_vec(&saved)?;
    fs::write(&tmp, data)
        .and_then(|()| fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(tmp);
        })
}
