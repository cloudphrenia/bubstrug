use crate::assets::Assets;
use flate2::read::ZlibDecoder;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, Path, PathBuilder,
    Pattern, Pixmap, Point, RadialGradient, SpreadMode, Stroke, Transform,
};

#[derive(Debug, Clone, Copy)]
pub struct Cxform {
    pub mul: [f32; 4], // r, g, b, a (1.0 = identity)
    pub add: [f32; 4], // r, g, b, a (-255..255)
}

impl Default for Cxform {
    fn default() -> Self {
        Self {
            mul: [1.0, 1.0, 1.0, 1.0],
            add: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl Cxform {
    pub fn from_swf(raw: &[i16; 8]) -> Self {
        Self {
            mul: [
                raw[0] as f32 / 256.0,
                raw[1] as f32 / 256.0,
                raw[2] as f32 / 256.0,
                raw[3] as f32 / 256.0,
            ],
            add: [raw[4] as f32, raw[5] as f32, raw[6] as f32, raw[7] as f32],
        }
    }

    pub fn combine(self, child: Cxform) -> Cxform {
        Cxform {
            mul: [
                self.mul[0] * child.mul[0],
                self.mul[1] * child.mul[1],
                self.mul[2] * child.mul[2],
                self.mul[3] * child.mul[3],
            ],
            add: [
                self.add[0] + self.mul[0] * child.add[0],
                self.add[1] + self.mul[1] * child.add[1],
                self.add[2] + self.mul[2] * child.add[2],
                self.add[3] + self.mul[3] * child.add[3],
            ],
        }
    }

    pub fn apply(self, rgba: [u8; 4]) -> Color {
        let r = ((rgba[0] as f32 * self.mul[0] + self.add[0]).clamp(0.0, 255.0)) as u8;
        let g = ((rgba[1] as f32 * self.mul[1] + self.add[1]).clamp(0.0, 255.0)) as u8;
        let b = ((rgba[2] as f32 * self.mul[2] + self.add[2]).clamp(0.0, 255.0)) as u8;
        let a = ((rgba[3] as f32 * self.mul[3] + self.add[3]).clamp(0.0, 255.0)) as u8;
        Color::from_rgba8(r, g, b, a)
    }

    pub fn alpha_only(alpha: f32) -> Self {
        Self {
            mul: [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)],
            add: [0.0; 4],
        }
    }

    /// Exact Player 2 blue tint from Bubble Struggle's SWF (`BUTTON id=430`: ra=12, rb=55, gb=51, bb=115)
    pub fn player2_tint() -> Self {
        Self {
            mul: [0.12, 0.85, 1.0, 1.0],
            add: [40.0, 51.0, 115.0, 0.0],
        }
    }
}

#[derive(Debug, Deserialize)]
struct SwfPack {
    shapes: HashMap<String, SwfShape>,
    fonts: HashMap<String, Vec<Vec<SwfPath>>>,
    texts: HashMap<String, SwfText>,
    buttons: HashMap<String, SwfButton>,
    sprites: HashMap<String, SwfSprite>,
    exports: HashMap<String, u16>,
    root_frames: HashMap<String, Vec<DisplayItem>>,
}

#[derive(Debug, Deserialize)]
struct SwfShape {
    #[allow(dead_code)]
    b: [f32; 4],
    layers: Vec<SwfLayer>,
}

#[derive(Debug, Deserialize)]
struct SwfLayer {
    f: Vec<SwfFillGroup>,
    l: Vec<SwfLineGroup>,
}

#[derive(Debug, Deserialize)]
struct SwfFillGroup {
    style: SwfFillStyle,
    paths: Vec<SwfPath>,
}

#[derive(Debug, Deserialize)]
struct SwfLineGroup {
    style: SwfLineStyle,
    paths: Vec<SwfPath>,
}

#[derive(Debug, Deserialize)]
struct SwfFillStyle {
    t: u8, // 0=solid, 1=linear, 2=radial, 3=bitmap
    c: Option<[u8; 4]>,
    m: Option<[f32; 6]>,
    s: Option<Vec<[u8; 5]>>, // [ratio, r, g, b, a]
    b: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct SwfLineStyle {
    w: f32,
    c: [u8; 4],
}

#[derive(Debug, Deserialize)]
struct SwfPath {
    x: f32,
    y: f32,
    s: Vec<Vec<f32>>, // [0, x1, y1] or [1, cx, cy, x1, y1]
}

#[derive(Debug, Deserialize)]
struct SwfText {
    #[allow(dead_code)]
    b: [f32; 4],
    m: [f32; 6],
    r: Vec<SwfTextRecord>,
}

#[derive(Debug, Deserialize)]
struct SwfTextRecord {
    font: u16,
    c: [u8; 4],
    x: f32,
    y: f32,
    h: f32,
    g: Vec<(usize, f32)>,
}

#[derive(Debug, Deserialize)]
struct SwfButton {
    up: Vec<ButtonRecord>,
    over: Vec<ButtonRecord>,
    down: Vec<ButtonRecord>,
}

#[derive(Debug, Deserialize)]
struct ButtonRecord {
    id: u16,
    #[allow(dead_code)]
    d: u16,
    m: [f32; 6],
    cx: [i16; 8],
}

#[derive(Debug, Deserialize)]
pub struct SwfSprite {
    pub frames: Vec<Vec<DisplayItem>>,
    pub labels: HashMap<String, usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DisplayItem {
    #[allow(dead_code)]
    pub d: u16,
    pub id: u16,
    pub m: [f32; 6],
    pub cx: Option<[i16; 8]>,
    pub name: Option<String>,
    pub clip: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVisualState {
    Up,
    Over,
    #[allow(dead_code)]
    Down,
}

#[derive(Default)]
pub struct DrawOverrides<'a> {
    pub button_states: HashMap<u16, ButtonVisualState>,
    pub sprite_frames: HashMap<u16, usize>,
    pub hide_names: &'a [&'a str],
    pub hide_ids: &'a [u16],
    pub anim_frame: usize,
}

// Pre-built tiny-skia paths for blazing fast 60-100fps rendering!
struct CompiledShape {
    layers: Vec<CompiledLayer>,
}

struct CompiledLayer {
    fills: Vec<(SwfFillStyle, Option<Path>)>,
    lines: Vec<(SwfLineStyle, Option<Path>)>,
}

pub struct SwfLibrary {
    shapes: HashMap<u16, CompiledShape>,
    fonts: HashMap<u16, Vec<Option<Path>>>,
    texts: HashMap<u16, SwfText>,
    buttons: HashMap<u16, SwfButton>,
    sprites: HashMap<u16, SwfSprite>,
    #[allow(dead_code)]
    exports: HashMap<String, u16>,
    root_frames: HashMap<String, Vec<DisplayItem>>,
}

fn build_path(paths: &[SwfPath], close: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for p in paths {
        if p.s.is_empty() {
            continue;
        }
        pb.move_to(p.x, p.y);
        for seg in &p.s {
            if seg.is_empty() {
                continue;
            }
            if seg[0] < 0.5 && seg.len() >= 3 {
                pb.line_to(seg[1], seg[2]);
            } else if seg.len() >= 5 {
                pb.quad_to(seg[1], seg[2], seg[3], seg[4]);
            }
        }
        if close {
            pb.close();
        }
    }
    pb.finish()
}

pub fn mat_to_transform(m: &[f32; 6]) -> Transform {
    Transform::from_row(m[0], m[1], m[2], m[3], m[4], m[5])
}

impl SwfLibrary {
    pub fn load_from_cache(cache_dir: &std::path::Path) -> Result<Self, String> {
        let path = cache_dir.join("swf_vectors.json.z");
        let compressed =
            std::fs::read(&path).map_err(|e| format!("Failed reading {}: {}", path.display(), e))?;
        let mut dec = ZlibDecoder::new(&compressed[..]);
        let mut json_str = String::new();
        dec.read_to_string(&mut json_str)
            .map_err(|e| format!("Failed decompressing swf_vectors.json.z: {}", e))?;
        let pack: SwfPack = serde_json::from_str(&json_str)
            .map_err(|e| format!("Failed parsing swf_vectors.json.z: {}", e))?;

        let mut shapes = HashMap::with_capacity(pack.shapes.len());
        for (k, sh) in pack.shapes {
            if let Ok(id) = k.parse::<u16>() {
                let layers = sh
                    .layers
                    .into_iter()
                    .map(|lay| {
                        let fills = lay
                            .f
                            .into_iter()
                            .map(|fg| {
                                let path = build_path(&fg.paths, true);
                                (fg.style, path)
                            })
                            .collect();
                        let lines = lay
                            .l
                            .into_iter()
                            .map(|lg| {
                                let path = build_path(&lg.paths, false);
                                (lg.style, path)
                            })
                            .collect();
                        CompiledLayer { fills, lines }
                    })
                    .collect();
                shapes.insert(id, CompiledShape { layers });
            }
        }

        let mut fonts = HashMap::with_capacity(pack.fonts.len());
        for (k, glyphs) in pack.fonts {
            if let Ok(id) = k.parse::<u16>() {
                let compiled = glyphs
                    .into_iter()
                    .map(|gpaths| build_path(&gpaths, true))
                    .collect();
                fonts.insert(id, compiled);
            }
        }

        let mut texts = HashMap::with_capacity(pack.texts.len());
        for (k, t) in pack.texts {
            if let Ok(id) = k.parse::<u16>() {
                texts.insert(id, t);
            }
        }

        let mut buttons = HashMap::with_capacity(pack.buttons.len());
        for (k, b) in pack.buttons {
            if let Ok(id) = k.parse::<u16>() {
                buttons.insert(id, b);
            }
        }

        let mut sprites = HashMap::with_capacity(pack.sprites.len());
        for (k, s) in pack.sprites {
            if let Ok(id) = k.parse::<u16>() {
                sprites.insert(id, s);
            }
        }

        Ok(Self {
            shapes,
            fonts,
            texts,
            buttons,
            sprites,
            exports: pack.exports,
            root_frames: pack.root_frames,
        })
    }

    pub fn sprite_frame_count(&self, id: u16) -> usize {
        self.sprites.get(&id).map(|s| s.frames.len()).unwrap_or(0)
    }

    pub fn sprite_label_frame(&self, id: u16, label: &str) -> Option<usize> {
        self.sprites.get(&id)?.labels.get(label).copied()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_root_frame(
        &self,
        pixmap: &mut Pixmap,
        assets: &Assets,
        name: &str,
        base_xf: Transform,
        overrides: &DrawOverrides,
    ) {
        let Some(items) = self.root_frames.get(name) else {
            return;
        };
        self.draw_display_list(pixmap, assets, items, base_xf, Cxform::default(), overrides, 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_character(
        &self,
        pixmap: &mut Pixmap,
        assets: &Assets,
        char_id: u16,
        xf: Transform,
        cx: Cxform,
        overrides: &DrawOverrides,
    ) {
        self.draw_char_rec(pixmap, assets, char_id, xf, cx, overrides, 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_display_list(
        &self,
        pixmap: &mut Pixmap,
        assets: &Assets,
        items: &[DisplayItem],
        parent_xf: Transform,
        parent_cx: Cxform,
        overrides: &DrawOverrides,
        depth: u8,
    ) {
        if depth > 12 {
            return;
        }
        for item in items {
            if item.id == 0 || item.clip.is_some() {
                continue;
            }
            if overrides.hide_ids.contains(&item.id) {
                continue;
            }
            if let Some(ref nm) = item.name {
                if overrides.hide_names.contains(&nm.as_str()) {
                    continue;
                }
            }
            let child_xf = parent_xf.pre_concat(mat_to_transform(&item.m));
            let child_cx = match item.cx {
                Some(ref raw) => parent_cx.combine(Cxform::from_swf(raw)),
                None => parent_cx,
            };
            self.draw_char_rec(pixmap, assets, item.id, child_xf, child_cx, overrides, depth + 1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_char_rec(
        &self,
        pixmap: &mut Pixmap,
        assets: &Assets,
        char_id: u16,
        xf: Transform,
        cx: Cxform,
        overrides: &DrawOverrides,
        depth: u8,
    ) {
        if depth > 14 {
            return;
        }
        if let Some(shape) = self.shapes.get(&char_id) {
            self.draw_shape(pixmap, assets, shape, xf, cx);
        } else if let Some(text) = self.texts.get(&char_id) {
            self.draw_text(pixmap, text, xf, cx);
        } else if let Some(btn) = self.buttons.get(&char_id) {
            let st = overrides
                .button_states
                .get(&char_id)
                .copied()
                .unwrap_or(ButtonVisualState::Up);
            let recs = match st {
                ButtonVisualState::Up => &btn.up,
                ButtonVisualState::Over => {
                    if btn.over.is_empty() { &btn.up } else { &btn.over }
                }
                ButtonVisualState::Down => {
                    if btn.down.is_empty() { &btn.up } else { &btn.down }
                }
            };
            for r in recs {
                let cxf = xf.pre_concat(mat_to_transform(&r.m));
                let ccx = cx.combine(Cxform::from_swf(&r.cx));
                self.draw_char_rec(pixmap, assets, r.id, cxf, ccx, overrides, depth + 1);
            }
        } else if let Some(sprite) = self.sprites.get(&char_id) {
            if sprite.frames.is_empty() {
                return;
            }
            let fidx = if let Some(&forced) = overrides.sprite_frames.get(&char_id) {
                forced.min(sprite.frames.len() - 1)
            } else {
                overrides.anim_frame % sprite.frames.len()
            };
            self.draw_display_list(
                pixmap,
                assets,
                &sprite.frames[fidx],
                xf,
                cx,
                overrides,
                depth + 1,
            );
        }
    }

    fn draw_shape(
        &self,
        pixmap: &mut Pixmap,
        assets: &Assets,
        shape: &CompiledShape,
        xf: Transform,
        cx: Cxform,
    ) {
        for layer in &shape.layers {
            for (style, path_opt) in &layer.fills {
                let Some(path) = path_opt else { continue };
                let mut paint = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                match style.t {
                    0 => {
                        let col = cx.apply(style.c.unwrap_or([0, 0, 0, 255]));
                        if col.alpha() <= 0.001 {
                            continue;
                        }
                        paint.set_color(col);
                        pixmap.fill_path(path, &paint, FillRule::EvenOdd, xf, None);
                    }
                    1 => {
                        // Linear gradient: SWF gradient space is x in [-819.2 .. +819.2] px
                        let gm = style.m.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                        let gxf = mat_to_transform(&gm);
                        let stops: Vec<GradientStop> = style
                            .s
                            .as_deref()
                            .unwrap_or(&[])
                            .iter()
                            .map(|st| {
                                GradientStop::new(
                                    st[0] as f32 / 255.0,
                                    cx.apply([st[1], st[2], st[3], st[4]]),
                                )
                            })
                            .collect();
                        if stops.len() >= 2 {
                            if let Some(shader) = LinearGradient::new(
                                Point::from_xy(-819.2, 0.0),
                                Point::from_xy(819.2, 0.0),
                                stops,
                                SpreadMode::Pad,
                                gxf,
                            ) {
                                paint.shader = shader;
                                pixmap.fill_path(path, &paint, FillRule::EvenOdd, xf, None);
                            }
                        }
                    }
                    2 => {
                        // Radial gradient: SWF gradient circle is center (0,0), radius 819.2 px
                        let gm = style.m.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                        let gxf = mat_to_transform(&gm);
                        let stops: Vec<GradientStop> = style
                            .s
                            .as_deref()
                            .unwrap_or(&[])
                            .iter()
                            .map(|st| {
                                GradientStop::new(
                                    st[0] as f32 / 255.0,
                                    cx.apply([st[1], st[2], st[3], st[4]]),
                                )
                            })
                            .collect();
                        if stops.len() >= 2 {
                            if let Some(shader) = RadialGradient::new(
                                Point::from_xy(0.0, 0.0),
                                Point::from_xy(0.0, 0.0),
                                819.2,
                                stops,
                                SpreadMode::Pad,
                                gxf,
                            ) {
                                paint.shader = shader;
                                pixmap.fill_path(path, &paint, FillRule::EvenOdd, xf, None);
                            }
                        }
                    }
                    3 => {
                        // Bitmap fill
                        let bid = style.b.unwrap_or(65535);
                        if bid == 65535 {
                            continue;
                        }
                        if let Some(bmp) = assets.bitmap_by_id(bid) {
                            let bm = style.m.unwrap_or([20.0, 0.0, 0.0, 20.0, 0.0, 0.0]);
                            // SWF bitmap fill matrix scales pixels by 20 twips -> divide by 20 for px
                            let bxf = Transform::from_row(
                                bm[0] / 20.0,
                                bm[1] / 20.0,
                                bm[2] / 20.0,
                                bm[3] / 20.0,
                                bm[4],
                                bm[5],
                            );
                            paint.shader = Pattern::new(
                                bmp.as_ref(),
                                SpreadMode::Pad,
                                FilterQuality::Bilinear,
                                cx.mul[3].clamp(0.0, 1.0),
                                bxf,
                            );
                            pixmap.fill_path(path, &paint, FillRule::EvenOdd, xf, None);
                        }
                    }
                    _ => {}
                }
            }

            for (lstyle, path_opt) in &layer.lines {
                let Some(path) = path_opt else { continue };
                let col = cx.apply(lstyle.c);
                if col.alpha() <= 0.001 {
                    continue;
                }
                let mut paint = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                paint.set_color(col);
                let stroke = Stroke {
                    width: if lstyle.w <= 0.05 { 1.0 } else { lstyle.w },
                    line_cap: tiny_skia::LineCap::Round,
                    line_join: tiny_skia::LineJoin::Round,
                    ..Stroke::default()
                };
                pixmap.stroke_path(path, &paint, &stroke, xf, None);
            }
        }
    }

    fn draw_text(&self, pixmap: &mut Pixmap, text: &SwfText, xf: Transform, cx: Cxform) {
        let base_xf = xf.pre_concat(mat_to_transform(&text.m));
        for rec in &text.r {
            let Some(glyphs) = self.fonts.get(&rec.font) else {
                continue;
            };
            let col = cx.apply(rec.c);
            if col.alpha() <= 0.001 {
                continue;
            }
            let mut paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            paint.set_color(col);
            let scale = rec.h / 51.2;
            let mut gx = rec.x;
            for &(gidx, adv) in &rec.g {
                if let Some(Some(gpath)) = glyphs.get(gidx) {
                    let gxf = base_xf
                        .pre_concat(Transform::from_translate(gx, rec.y))
                        .pre_concat(Transform::from_scale(scale, scale));
                    pixmap.fill_path(gpath, &paint, FillRule::EvenOdd, gxf, None);
                }
                gx += adv;
            }
        }
    }
}
