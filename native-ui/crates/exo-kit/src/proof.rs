use crate::tokens::{FONT_FAMILIES, FONTS, install_embedded_fonts};
use rune::color::srgb_encode;
use rune::render::{Gpu, KIND_GLYPH, KIND_RECT, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
use rune::{Color, Cx, El, Env, Runtime};
use std::path::{Path, PathBuf};

pub struct Proof {
    pub gpu: Gpu,
    renderer: Renderer,
}

#[derive(Clone, Debug)]
pub struct TextContrast {
    pub words: String,
    pub path: String,
    pub rect: [f32; 4],
    pub ratio: f32,
    pub needs: f32,
    pub ground: [u8; 3],
}

const LARGE_TEXT: f32 = 24.0;

impl Default for Proof {
    fn default() -> Self {
        Self::new()
    }
}

impl Proof {
    pub fn new() -> Self {
        let gpu = Gpu::headless();
        let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT.remove_srgb_suffix());
        renderer.set_srgb_blend(true);
        Self { gpu, renderer }
    }

    pub fn runtime<S: 'static>(
        state: S,
        view: fn(&S, &mut Cx<S>) -> El,
        size: (f32, f32),
        scale: f32,
    ) -> Runtime<S> {
        install_embedded_fonts();
        let text = rune::text::TextSystem::for_window(FONTS, FONT_FAMILIES);
        let mut rt = Runtime::with_text(state, view, size, Env::new(true, scale), text);
        as_window(&mut rt);
        rt
    }

    pub fn render<S: 'static>(&mut self, rt: &mut Runtime<S>, (w, h): (u32, u32)) -> Vec<u8> {
        let target = self.render_target(w, h);
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.encode(rt, (w, h), &target, &mut enc);
        target.copy(&mut enc);
        self.gpu.queue.submit([enc.finish()]);
        target.read(&self.gpu.device)
    }

    pub fn render_target(&self, w: u32, h: u32) -> Offscreen {
        Offscreen::with_format(&self.gpu.device, w, h, self.renderer.format())
    }

    pub fn encode<S: 'static>(
        &mut self,
        rt: &mut Runtime<S>,
        (w, h): (u32, u32),
        target: &Offscreen,
        enc: &mut rune::wgpu::CommandEncoder,
    ) {
        assert!(
            rt.srgb_blend(),
            "a proof runtime must blend in sRGB like the window: call exo_kit::proof::as_window before its first frame"
        );
        let r = &mut self.renderer;
        r.set_srgb_blend(true);
        r.set_fade_stops(rt.fade_stops());
        r.upload_images(&self.gpu.device, &self.gpu.queue, &mut rt.images);
        r.prepare_surfaces(&self.gpu.device, &self.gpu.queue, &rt.surfaces, (w, h));
        r.prepare(
            &self.gpu.device,
            &self.gpu.queue,
            &mut rt.text.atlas,
            &rt.instances,
            (w, h),
        );
        r.draw(enc, &target.view, rt.clear_color());
    }

    pub fn text_contrasts<S: 'static>(
        &mut self,
        rt: &mut Runtime<S>,
        (w, h): (u32, u32),
        top: f32,
    ) -> Vec<TextContrast> {
        let texts: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.opacity > 0.05)
            .filter(|e| e.text.as_deref().is_some_and(|t| !t.trim().is_empty()))
            .collect();
        let whole = std::mem::take(&mut rt.instances);
        rt.instances = whole
            .iter()
            .filter(|i| {
                let strike = i.params[1] == KIND_RECT
                    && i.rect[3] <= 2.0
                    && texts.iter().any(|e| {
                        let r = e.rect;
                        i.rect[0] >= r[0] - 1.0
                            && i.rect[0] + i.rect[2] <= r[0] + r[2] + 1.0
                            && i.rect[1] >= r[1]
                            && i.rect[1] <= r[1] + r[3]
                    });
                i.params[1] != KIND_GLYPH && !strike
            })
            .copied()
            .collect();
        let pixels = self.render(rt, (w, h));
        let glyphs: Vec<[f32; 4]> = whole
            .iter()
            .filter(|i| i.params[1] == KIND_GLYPH)
            .map(|i| i.rect)
            .collect();
        rt.instances = whole;

        texts
            .into_iter()
            .filter_map(|e| {
                let ink = e.text_color?;
                let style = e.text_style.as_ref()?;
                let [x, y, rw, rh] = e.rect;
                let [left, right] = inked(&glyphs, e.rect).unwrap_or([x, x + rw]);
                let (x0, x1) = (left.max(0.0) as u32, right.min(w as f32) as u32);
                let (y0, y1) = (y.max(0.0) as u32, (y + rh).min(h as f32) as u32);
                if y < top || x1 <= x0 || y1 <= y0 {
                    return None;
                }
                let alpha = ink.a * e.opacity;
                let ink = [ink.r, ink.g, ink.b].map(|v| (srgb_encode(v) * 255.0).round() as u8);
                let (ratio, ground) = (y0..y1)
                    .flat_map(|py| (x0..x1).map(move |px| (px, py)))
                    .map(|(px, py)| {
                        let under = pixel(&pixels, w, px, py);
                        let under = [under[0], under[1], under[2]];
                        (contrast(srgb_over(ink, alpha, under), under), under)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))?;
                Some(TextContrast {
                    words: e.text.unwrap_or_default(),
                    path: e.path,
                    rect: e.rect,
                    ratio,
                    needs: if style.size >= LARGE_TEXT { 3.0 } else { 4.5 },
                    ground,
                })
            })
            .collect()
    }

    pub fn mark_contrast<S: 'static>(
        &mut self,
        rt: &mut Runtime<S>,
        (w, h): (u32, u32),
        [x, y, rw, rh]: [f32; 4],
        ink: Color,
    ) -> Option<(f32, [u8; 3])> {
        let whole = std::mem::take(&mut rt.instances);
        rt.instances = whole
            .iter()
            .filter(|i| {
                let small = i.rect[2] <= rw * 1.15 + 2.0 && i.rect[3] <= rh * 1.15 + 2.0;
                let touches = i.rect[0] < x + rw
                    && i.rect[0] + i.rect[2] > x
                    && i.rect[1] < y + rh
                    && i.rect[1] + i.rect[3] > y;
                !(small && touches)
            })
            .copied()
            .collect();
        let pixels = self.render(rt, (w, h));
        rt.instances = whole;
        let alpha = ink.a;
        let ink = [ink.r, ink.g, ink.b].map(|v| (srgb_encode(v) * 255.0).round() as u8);
        let (x0, x1) = (x.max(0.0) as u32, (x + rw).min(w as f32) as u32);
        let (y0, y1) = (y.max(0.0) as u32, (y + rh).min(h as f32) as u32);
        (y0..y1)
            .flat_map(|py| (x0..x1).map(move |px| (px, py)))
            .map(|(px, py)| {
                let under = pixel(&pixels, w, px, py);
                let under = [under[0], under[1], under[2]];
                (contrast(srgb_over(ink, alpha, under), under), under)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn save<S: 'static>(
        &mut self,
        rt: &mut Runtime<S>,
        size: (u32, u32),
        path: &Path,
    ) -> Vec<u8> {
        let pixels = self.render(rt, size);
        write_png(path, size.0, size.1, &pixels).expect("save proof png");
        pixels
    }
}

fn inked(glyphs: &[[f32; 4]], [x, y, w, h]: [f32; 4]) -> Option<[f32; 2]> {
    glyphs
        .iter()
        .filter(|g| {
            let (cx, cy) = (g[0] + g[2] * 0.5, g[1] + g[3] * 0.5);
            cx >= x && cx <= x + w && cy >= y && cy <= y + h
        })
        .map(|g| [g[0].max(x), (g[0] + g[2]).min(x + w)])
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

pub fn window_renderer(gpu: &Gpu) -> Renderer {
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT.remove_srgb_suffix());
    renderer.set_srgb_blend(true);
    renderer
}

pub fn as_window<S: 'static>(rt: &mut Runtime<S>) {
    rt.set_srgb_blend(true);
}

pub fn backdrop_blurs<S: 'static>(
    rt: &Runtime<S>,
) -> impl Iterator<Item = &rune::render::Instance> {
    rt.instances
        .iter()
        .filter(|i| i.params[1] == rune::render::KIND_BACKDROP_BLUR)
}

pub fn settle<S: 'static>(rt: &mut Runtime<S>) {
    for i in 0..4 {
        rt.frame(f64::from(i) / 60.0);
        rt.settle_all();
    }
}

pub fn out_dir(fallback: &str) -> PathBuf {
    let dir = std::env::var_os("EXO_PROOF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(fallback));
    std::fs::create_dir_all(&dir).expect("create proof dir");
    dir
}

pub fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

pub fn luminance(c: [u8; 3]) -> f32 {
    let lin = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn srgb_over(fg: [u8; 3], alpha: f32, bg: [u8; 3]) -> [u8; 3] {
    std::array::from_fn(|c| {
        (alpha * f32::from(fg[c]) + (1.0 - alpha) * f32::from(bg[c])).round() as u8
    })
}
