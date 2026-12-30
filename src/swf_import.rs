use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const CACHE_VERSION: &str = "v1";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LevelCodes {
    pub one_player: Vec<String>,
    pub two_player: Vec<String>,
}

impl LevelCodes {
    pub fn lookup(&self, input: &str) -> Option<(u8, bool)> {
        let lower = input.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return None;
        }
        for (i, c) in self.one_player.iter().enumerate() {
            if c.eq_ignore_ascii_case(&lower) {
                return Some(((i + 1) as u8, false));
            }
        }
        for (i, c) in self.two_player.iter().enumerate() {
            if c.eq_ignore_ascii_case(&lower) {
                return Some(((i + 1) as u8, true));
            }
        }
        None
    }
}

pub fn app_support_dir() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("BubbleStruggle")
}

pub fn cache_dir() -> PathBuf {
    app_support_dir().join("cache")
}

pub fn is_cache_ready(dir: &Path) -> bool {
    let ver_ok = fs::read_to_string(dir.join("cache_version.txt"))
        .map(|s| s.trim() == CACHE_VERSION)
        .unwrap_or(false);
    ver_ok
        && dir.join("swf_vectors.json.z").is_file()
        && dir.join("textures").join("ball_1.rgz").is_file()
        && dir.join("wav").join("pop1.wav").is_file()
}

pub fn load_level_codes(dir: &Path) -> LevelCodes {
    fs::read_to_string(dir.join("level_codes.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Opens the native macOS Finder file chooser dialog for `.swf` files.
pub fn pick_swf_dialog() -> Option<PathBuf> {
    let out = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            r#"POSIX path of (choose file with prompt "Select your bubble_struggle.swf file:" of type {"swf"})"#,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

/// Apply the extracted SWF red ball PNG icon to both the running Dock icon and the `.app` bundle in Finder.
pub fn apply_extracted_app_icon(icon_png: &Path) {
    if !icon_png.is_file() {
        return;
    }
    let Some(icon_str) = icon_png.to_str() else {
        return;
    };

    // 1. Update live running Dock icon via AppKit (safe on main thread via raw ObjC runtime)
    set_live_dock_icon(icon_str);

    // 2. If running from inside a `.app` bundle, set its persistent Finder icon via NSWorkspace!
    //    (Uses a short JXA script calling NSWorkspace.sharedWorkspace.setIconForFileOptions,
    //     which attaches a Finder custom icon without modifying Contents/Resources or breaking codesign.)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(app_bundle) = find_enclosing_app_bundle(&exe) {
            if let Some(app_str) = app_bundle.to_str() {
                let script = r#"
ObjC.import('AppKit');
function run(argv) {
    var img = $.NSImage.alloc.initWithContentsOfFile(argv[0]);
    if (img && !img.isNil()) {
        $.NSWorkspace.sharedWorkspace.setIconForFileOptions(img, argv[1], 0);
    }
}
"#;
                let _ = Command::new("/usr/bin/osascript")
                    .args(["-l", "JavaScript", "-e", script, icon_str, app_str])
                    .output();
            }
        }
    }
}

fn find_enclosing_app_bundle(exe: &Path) -> Option<PathBuf> {
    let mut cur = exe;
    while let Some(parent) = cur.parent() {
        if parent
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("app"))
            .unwrap_or(false)
        {
            return Some(parent.to_path_buf());
        }
        cur = parent;
    }
    None
}

fn set_live_dock_icon(icon_path: &str) {
    use objc2::rc::Retained;
    use objc2::ClassType;
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{MainThreadMarker, NSString};

    if let Some(mtm) = MainThreadMarker::new() {
        let ns_path = NSString::from_str(icon_path);
        let img: Option<Retained<NSImage>> =
            unsafe { NSImage::initWithContentsOfFile(NSImage::alloc(), &ns_path) };
        if let Some(img) = img {
            let app = NSApplication::sharedApplication(mtm);
            unsafe {
                app.setApplicationIconImage(Some(&img));
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Pure-Rust SWF BitReader & Importer
// -----------------------------------------------------------------------------
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], byte_pos: usize) -> Self {
        Self {
            data,
            bit_pos: byte_pos * 8,
        }
    }

    fn read_ub(&mut self, n: usize) -> u32 {
        let mut val = 0u32;
        for _ in 0..n {
            let byte_idx = self.bit_pos >> 3;
            let bit = if byte_idx < self.data.len() {
                (self.data[byte_idx] >> (7 - (self.bit_pos & 7))) & 1
            } else {
                0
            };
            val = (val << 1) | (bit as u32);
            self.bit_pos += 1;
        }
        val
    }

    fn read_sb(&mut self, n: usize) -> i32 {
        let val = self.read_ub(n);
        if n > 0 && (val & (1 << (n - 1))) != 0 {
            (val as i32) - (1 << n)
        } else {
            val as i32
        }
    }

    fn read_fb(&mut self, n: usize) -> f32 {
        self.read_sb(n) as f32 / 65536.0
    }

    fn align(&mut self) {
        if (self.bit_pos & 7) != 0 {
            self.bit_pos = (self.bit_pos + 7) & !7;
        }
    }

    fn byte_pos(&self) -> usize {
        self.bit_pos >> 3
    }
}

fn read_u16(b: &[u8], pos: usize) -> u16 {
    u16::from_le_bytes([b[pos], b[pos + 1]])
}

fn read_u32(b: &[u8], pos: usize) -> u32 {
    u32::from_le_bytes([b[pos], b[pos + 1], b[pos + 2], b[pos + 3]])
}

fn read_cstr(b: &[u8], pos: usize) -> (String, usize) {
    let mut end = pos;
    while end < b.len() && b[end] != 0 {
        end += 1;
    }
    let s: String = b[pos..end].iter().map(|&c| c as char).collect();
    (s, (end + 1).min(b.len()))
}

fn read_rect(br: &mut BitReader) -> [f32; 4] {
    let nb = br.read_ub(5) as usize;
    let xmin = br.read_sb(nb) as f32 / 20.0;
    let xmax = br.read_sb(nb) as f32 / 20.0;
    let ymin = br.read_sb(nb) as f32 / 20.0;
    let ymax = br.read_sb(nb) as f32 / 20.0;
    br.align();
    [round2(xmin), round2(ymin), round2(xmax), round2(ymax)]
}

fn read_matrix(br: &mut BitReader) -> [f32; 6] {
    let mut sx = 1.0f32;
    let mut sy = 1.0f32;
    let mut r0 = 0.0f32;
    let mut r1 = 0.0f32;
    if br.read_ub(1) != 0 {
        let nb = br.read_ub(5) as usize;
        sx = br.read_fb(nb);
        sy = br.read_fb(nb);
    }
    if br.read_ub(1) != 0 {
        let nb = br.read_ub(5) as usize;
        r0 = br.read_fb(nb);
        r1 = br.read_fb(nb);
    }
    let nb = br.read_ub(5) as usize;
    let tx = br.read_sb(nb) as f32 / 20.0;
    let ty = br.read_sb(nb) as f32 / 20.0;
    br.align();
    [sx, r0, r1, sy, round2(tx), round2(ty)]
}

fn read_cxform(br: &mut BitReader, with_alpha: bool) -> [i16; 8] {
    let has_add = br.read_ub(1) != 0;
    let has_mul = br.read_ub(1) != 0;
    let nb = br.read_ub(4) as usize;
    let (mut rm, mut gm, mut bm, mut am) = (256i16, 256i16, 256i16, 256i16);
    let (mut ra, mut ga, mut ba, mut aa) = (0i16, 0i16, 0i16, 0i16);
    if has_mul {
        rm = br.read_sb(nb) as i16;
        gm = br.read_sb(nb) as i16;
        bm = br.read_sb(nb) as i16;
        if with_alpha {
            am = br.read_sb(nb) as i16;
        }
    }
    if has_add {
        ra = br.read_sb(nb) as i16;
        ga = br.read_sb(nb) as i16;
        ba = br.read_sb(nb) as i16;
        if with_alpha {
            aa = br.read_sb(nb) as i16;
        }
    }
    br.align();
    [rm, gm, bm, am, ra, ga, ba, aa]
}

fn read_rgba(br: &mut BitReader, has_alpha: bool) -> [u8; 4] {
    let r = br.read_ub(8) as u8;
    let g = br.read_ub(8) as u8;
    let b = br.read_ub(8) as u8;
    let a = if has_alpha { br.read_ub(8) as u8 } else { 255 };
    [r, g, b, a]
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

// Serialization structs matching `src/swf_render.rs`
#[derive(Serialize)]
struct OutPack {
    shapes: HashMap<String, OutShape>,
    fonts: HashMap<String, Vec<Vec<OutPath>>>,
    texts: HashMap<String, OutText>,
    buttons: HashMap<String, OutButton>,
    sprites: HashMap<String, OutSprite>,
    exports: HashMap<String, u16>,
    root_frames: HashMap<String, Vec<OutDisplayItem>>,
}

#[derive(Serialize)]
struct OutShape {
    b: [f32; 4],
    layers: Vec<OutLayer>,
}

#[derive(Serialize)]
struct OutLayer {
    f: Vec<OutFillGroup>,
    l: Vec<OutLineGroup>,
}

#[derive(Serialize)]
struct OutFillGroup {
    style: OutFillStyle,
    paths: Vec<OutPath>,
}

#[derive(Serialize)]
struct OutLineGroup {
    style: OutLineStyle,
    paths: Vec<OutPath>,
}

#[derive(Clone, Serialize)]
struct OutFillStyle {
    t: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    c: Option<[u8; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    m: Option<[f32; 6]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    s: Option<Vec<[u8; 5]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<u16>,
}

#[derive(Clone, Serialize)]
struct OutLineStyle {
    w: f32,
    c: [u8; 4],
}

#[derive(Serialize)]
struct OutPath {
    x: f32,
    y: f32,
    s: Vec<Vec<f32>>,
}

#[derive(Serialize)]
struct OutText {
    b: [f32; 4],
    m: [f32; 6],
    r: Vec<OutTextRecord>,
}

#[derive(Serialize)]
struct OutTextRecord {
    font: u16,
    c: [u8; 4],
    x: f32,
    y: f32,
    h: f32,
    g: Vec<(usize, f32)>,
}

#[derive(Serialize)]
struct OutButton {
    up: Vec<OutButtonRecord>,
    over: Vec<OutButtonRecord>,
    down: Vec<OutButtonRecord>,
}

#[derive(Serialize)]
struct OutButtonRecord {
    id: u16,
    d: u16,
    m: [f32; 6],
    cx: [i16; 8],
}

#[derive(Serialize)]
struct OutSprite {
    frames: Vec<Vec<OutDisplayItem>>,
    labels: HashMap<String, usize>,
}

#[derive(Clone, Serialize)]
struct OutDisplayItem {
    d: u16,
    id: u16,
    m: [f32; 6],
    #[serde(skip_serializing_if = "Option::is_none")]
    cx: Option<[i16; 8]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clip: Option<u16>,
}

struct Edge {
    x0: i32,
    y0: i32,
    cx: i32,
    cy: i32,
    x1: i32,
    y1: i32,
    is_quad: bool,
}

fn read_fill_styles(br: &mut BitReader, tag_code: u16) -> Result<Vec<OutFillStyle>, String> {
    let has_alpha = tag_code == 32;
    let mut cnt = br.read_ub(8) as usize;
    if cnt == 0xFF && (tag_code == 22 || tag_code == 32) {
        cnt = (br.read_ub(8) | (br.read_ub(8) << 8)) as usize;
    }
    let mut fills = Vec::with_capacity(cnt);
    for _ in 0..cnt {
        let ftype = br.read_ub(8) as u8;
        match ftype {
            0x00 => fills.push(OutFillStyle {
                t: 0,
                c: Some(read_rgba(br, has_alpha)),
                m: None,
                s: None,
                b: None,
            }),
            0x10 | 0x12 => {
                let m = read_matrix(br);
                let ng = (br.read_ub(8) & 0x0F) as usize;
                let mut stops = Vec::with_capacity(ng);
                for _ in 0..ng {
                    let ratio = br.read_ub(8) as u8;
                    let c = read_rgba(br, has_alpha);
                    stops.push([ratio, c[0], c[1], c[2], c[3]]);
                }
                fills.push(OutFillStyle {
                    t: if ftype == 0x10 { 1 } else { 2 },
                    c: None,
                    m: Some(m),
                    s: Some(stops),
                    b: None,
                });
            }
            0x40..=0x43 => {
                let bid = (br.read_ub(8) | (br.read_ub(8) << 8)) as u16;
                let m = read_matrix(br);
                fills.push(OutFillStyle {
                    t: 3,
                    c: None,
                    m: Some(m),
                    s: None,
                    b: Some(bid),
                });
            }
            _ => return Err(format!("Unsupported SWF fill type 0x{:02x}", ftype)),
        }
    }
    Ok(fills)
}

fn read_line_styles(br: &mut BitReader, tag_code: u16) -> Vec<OutLineStyle> {
    let has_alpha = tag_code == 32;
    let mut cnt = br.read_ub(8) as usize;
    if cnt == 0xFF && (tag_code == 22 || tag_code == 32) {
        cnt = (br.read_ub(8) | (br.read_ub(8) << 8)) as usize;
    }
    let mut lines = Vec::with_capacity(cnt);
    for _ in 0..cnt {
        let w = (br.read_ub(8) | (br.read_ub(8) << 8)) as f32 / 20.0;
        let c = read_rgba(br, has_alpha);
        lines.push(OutLineStyle { w: round2(w), c });
    }
    lines
}

fn chain_edges(edges: &[Edge]) -> Vec<OutPath> {
    let mut by_start: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (idx, e) in edges.iter().enumerate() {
        by_start.entry((e.x0, e.y0)).or_default().push(idx);
    }
    let mut used = vec![false; edges.len()];
    let mut paths = Vec::new();
    for start_idx in 0..edges.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let e = &edges[start_idx];
        let (sx, sy) = (e.x0, e.y0);
        let (mut cx, mut cy) = (e.x1, e.y1);
        let mut segs = Vec::new();
        segs.push(edge_to_seg(e));
        while (cx, cy) != (sx, sy) {
            let mut nxt = None;
            if let Some(cands) = by_start.get_mut(&(cx, cy)) {
                while let Some(ci) = cands.pop() {
                    if !used[ci] {
                        nxt = Some(ci);
                        break;
                    }
                }
            }
            let Some(ni) = nxt else { break };
            used[ni] = true;
            let ne = &edges[ni];
            segs.push(edge_to_seg(ne));
            cx = ne.x1;
            cy = ne.y1;
        }
        paths.push(OutPath {
            x: round2(sx as f32 / 20.0),
            y: round2(sy as f32 / 20.0),
            s: segs,
        });
    }
    paths
}

fn edge_to_seg(e: &Edge) -> Vec<f32> {
    if e.is_quad {
        vec![
            1.0,
            round2(e.cx as f32 / 20.0),
            round2(e.cy as f32 / 20.0),
            round2(e.x1 as f32 / 20.0),
            round2(e.y1 as f32 / 20.0),
        ]
    } else {
        vec![0.0, round2(e.x1 as f32 / 20.0), round2(e.y1 as f32 / 20.0)]
    }
}

fn parse_shape_records(
    br: &mut BitReader,
    mut fills: Vec<OutFillStyle>,
    mut lines: Vec<OutLineStyle>,
    tag_code: u16,
    is_glyph: bool,
) -> Result<Vec<OutLayer>, String> {
    let mut fill_bits = br.read_ub(4) as usize;
    let mut line_bits = br.read_ub(4) as usize;
    let (mut cur_x, mut cur_y) = (0i32, 0i32);
    let (mut fill0, mut fill1, mut line) = (0usize, 0usize, 0usize);

    let mut layers = Vec::new();
    let mut fill_edges: HashMap<usize, Vec<Edge>> = HashMap::new();
    let mut line_edges: HashMap<usize, Vec<Edge>> = HashMap::new();

    let flush = |layers: &mut Vec<OutLayer>,
                 fill_edges: &mut HashMap<usize, Vec<Edge>>,
                 line_edges: &mut HashMap<usize, Vec<Edge>>,
                 fills: &[OutFillStyle],
                 lines: &[OutLineStyle]| {
        if fill_edges.is_empty() && line_edges.is_empty() {
            return;
        }
        let mut fkeys: Vec<usize> = fill_edges.keys().copied().collect();
        fkeys.sort_unstable();
        let mut fgroups = Vec::new();
        for fk in fkeys {
            if fk >= 1 && fk <= fills.len() {
                fgroups.push(OutFillGroup {
                    style: fills[fk - 1].clone(),
                    paths: chain_edges(&fill_edges[&fk]),
                });
            }
        }
        let mut lkeys: Vec<usize> = line_edges.keys().copied().collect();
        lkeys.sort_unstable();
        let mut lgroups = Vec::new();
        for lk in lkeys {
            if lk >= 1 && lk <= lines.len() {
                lgroups.push(OutLineGroup {
                    style: lines[lk - 1].clone(),
                    paths: chain_edges(&line_edges[&lk]),
                });
            }
        }
        layers.push(OutLayer {
            f: fgroups,
            l: lgroups,
        });
        fill_edges.clear();
        line_edges.clear();
    };

    loop {
        let type_flag = br.read_ub(1);
        if type_flag == 0 {
            let flags = br.read_ub(5);
            if flags == 0 {
                break;
            }
            if (flags & 0x01) != 0 {
                let mbits = br.read_ub(5) as usize;
                cur_x = br.read_sb(mbits);
                cur_y = br.read_sb(mbits);
            }
            if (flags & 0x02) != 0 {
                fill0 = br.read_ub(fill_bits) as usize;
            }
            if (flags & 0x04) != 0 {
                fill1 = br.read_ub(fill_bits) as usize;
            }
            if (flags & 0x08) != 0 {
                line = br.read_ub(line_bits) as usize;
            }
            if (flags & 0x10) != 0 && !is_glyph {
                flush(&mut layers, &mut fill_edges, &mut line_edges, &fills, &lines);
                br.align();
                fills = read_fill_styles(br, tag_code)?;
                lines = read_line_styles(br, tag_code);
                fill_bits = br.read_ub(4) as usize;
                line_bits = br.read_ub(4) as usize;
                fill0 = 0;
                fill1 = 0;
                line = 0;
            }
        } else {
            let straight = br.read_ub(1) != 0;
            let nbits = br.read_ub(4) as usize + 2;
            let (x0, y0) = (cur_x, cur_y);
            if straight {
                let general = br.read_ub(1) != 0;
                let (dx, dy) = if general {
                    (br.read_sb(nbits), br.read_sb(nbits))
                } else {
                    let vert = br.read_ub(1) != 0;
                    if vert {
                        (0, br.read_sb(nbits))
                    } else {
                        (br.read_sb(nbits), 0)
                    }
                };
                let (x1, y1) = (x0 + dx, y0 + dy);
                cur_x = x1;
                cur_y = y1;
                if fill1 > 0 {
                    fill_edges.entry(fill1).or_default().push(Edge {
                        x0, y0, cx: 0, cy: 0, x1, y1, is_quad: false,
                    });
                }
                if fill0 > 0 {
                    fill_edges.entry(fill0).or_default().push(Edge {
                        x0: x1, y0: y1, cx: 0, cy: 0, x1: x0, y1: y0, is_quad: false,
                    });
                }
                if line > 0 {
                    line_edges.entry(line).or_default().push(Edge {
                        x0, y0, cx: 0, cy: 0, x1, y1, is_quad: false,
                    });
                }
            } else {
                let cdx = br.read_sb(nbits);
                let cdy = br.read_sb(nbits);
                let adx = br.read_sb(nbits);
                let ady = br.read_sb(nbits);
                let (cx, cy) = (x0 + cdx, y0 + cdy);
                let (x1, y1) = (cx + adx, cy + ady);
                cur_x = x1;
                cur_y = y1;
                if fill1 > 0 {
                    fill_edges.entry(fill1).or_default().push(Edge {
                        x0, y0, cx, cy, x1, y1, is_quad: true,
                    });
                }
                if fill0 > 0 {
                    fill_edges.entry(fill0).or_default().push(Edge {
                        x0: x1, y0: y1, cx, cy, x1: x0, y1: y0, is_quad: true,
                    });
                }
                if line > 0 {
                    line_edges.entry(line).or_default().push(Edge {
                        x0, y0, cx, cy, x1, y1, is_quad: true,
                    });
                }
            }
        }
    }

    flush(&mut layers, &mut fill_edges, &mut line_edges, &fills, &lines);
    Ok(layers)
}

fn parse_place_object2(td: &[u8]) -> (u16, bool, Option<u16>, Option<[f32; 6]>, Option<[i16; 8]>, Option<String>, Option<u16>) {
    let flags = td[0];
    let depth = read_u16(td, 1);
    let mut pos = 3;
    let is_move = (flags & 1) != 0;
    let id = if (flags & 0x02) != 0 {
        let v = read_u16(td, pos);
        pos += 2;
        Some(v)
    } else {
        None
    };
    let mat = if (flags & 0x04) != 0 {
        let mut br = BitReader::new(td, pos);
        let m = read_matrix(&mut br);
        pos = br.byte_pos();
        Some(m)
    } else {
        None
    };
    let cx = if (flags & 0x08) != 0 {
        let mut br = BitReader::new(td, pos);
        let c = read_cxform(&mut br, true);
        pos = br.byte_pos();
        Some(c)
    } else {
        None
    };
    if (flags & 0x10) != 0 {
        pos += 2;
    }
    let name = if (flags & 0x20) != 0 {
        let (s, npos) = read_cstr(td, pos);
        pos = npos;
        Some(s)
    } else {
        None
    };
    let clip = if (flags & 0x40) != 0 {
        Some(read_u16(td, pos))
    } else {
        None
    };
    (depth, is_move, id, mat, cx, name, clip)
}

fn apply_place(display: &mut HashMap<u16, OutDisplayItem>, td: &[u8]) {
    let (d, is_move, id, mat, cx, name, clip) = parse_place_object2(td);
    if is_move {
        if let Some(ent) = display.get_mut(&d) {
            if let Some(v) = id { ent.id = v; }
            if let Some(v) = mat { ent.m = v; }
            if let Some(v) = cx { ent.cx = Some(v); }
            if let Some(v) = name { ent.name = Some(v); }
            if let Some(v) = clip { ent.clip = Some(v); }
            return;
        }
    }
    display.insert(
        d,
        OutDisplayItem {
            d,
            id: id.unwrap_or(0),
            m: mat.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            cx,
            name,
            clip,
        },
    );
}

fn sorted_display(display: &HashMap<u16, OutDisplayItem>) -> Vec<OutDisplayItem> {
    let mut keys: Vec<u16> = display.keys().copied().collect();
    keys.sort_unstable();
    keys.into_iter().map(|k| display[&k].clone()).collect()
}

// SWF ADPCM decoder (matches SWF spec v10)
fn decode_swf_adpcm(data: &[u8], stereo: bool, total_samples: usize) -> Vec<i16> {
    const IDX_2: &[i32] = &[-1, 2];
    const IDX_3: &[i32] = &[-1, -1, 2, 4];
    const IDX_4: &[i32] = &[-1, -1, -1, -1, 2, 4, 6, 8];
    const IDX_5: &[i32] = &[-1, -1, -1, -1, -1, -1, -1, -1, 1, 2, 4, 6, 8, 10, 13, 16];
    const STEPS: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60,
        66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371,
        408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878,
        2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845,
        8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086,
        29794, 32767,
    ];
    let mut br = BitReader::new(data, 0);
    let code_size = br.read_ub(2) as usize + 2;
    let idx_table = match code_size {
        2 => IDX_2,
        3 => IDX_3,
        4 => IDX_4,
        _ => IDX_5,
    };
    let sign_mask = 1u32 << (code_size - 1);
    let mag_mask = (sign_mask - 1) as usize;
    let channels = if stereo { 2 } else { 1 };
    let total_bits = data.len() * 8;
    let mut out = Vec::with_capacity(total_samples * channels);
    while out.len() < total_samples * channels && br.bit_pos + 22 * channels <= total_bits {
        let mut preds = [0i32; 2];
        let mut idxs = [0usize; 2];
        for c in 0..channels {
            preds[c] = br.read_sb(16);
            idxs[c] = (br.read_ub(6) as usize).min(88);
            out.push(preds[c] as i16);
        }
        for _ in 0..4095 {
            if out.len() >= total_samples * channels || br.bit_pos + code_size * channels > total_bits {
                break;
            }
            for c in 0..channels {
                let delta = br.read_ub(code_size);
                let step = STEPS[idxs[c]];
                let mut vpdiff = step >> (code_size - 1);
                for b in 0..(code_size - 1) {
                    if (delta & (1 << b)) != 0 {
                        vpdiff += step >> (code_size - 2 - b);
                    }
                }
                if (delta & sign_mask) != 0 {
                    preds[c] -= vpdiff;
                } else {
                    preds[c] += vpdiff;
                }
                preds[c] = preds[c].clamp(-32768, 32767);
                let ni = (idxs[c] as i32 + idx_table[(delta as usize) & mag_mask]).clamp(0, 88);
                idxs[c] = ni as usize;
                out.push(preds[c] as i16);
            }
        }
    }
    out
}

fn write_rgz(path: &Path, w: u32, h: u32, premul_rgba: &[u8]) -> Result<(), String> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    enc.write_all(premul_rgba).map_err(|e| e.to_string())?;
    let comp = enc.finish().map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(8 + comp.len());
    buf.extend_from_slice(&w.to_le_bytes());
    buf.extend_from_slice(&h.to_le_bytes());
    buf.extend_from_slice(&comp);
    fs::write(path, buf).map_err(|e| e.to_string())
}

fn write_png_rgba(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    fn chunk(ctype: &[u8; 4], cdata: &[u8]) -> Vec<u8> {
        let mut crc = flate2::Crc::new();
        crc.update(ctype);
        crc.update(cdata);
        let mut out = Vec::with_capacity(12 + cdata.len());
        out.extend_from_slice(&(cdata.len() as u32).to_be_bytes());
        out.extend_from_slice(ctype);
        out.extend_from_slice(cdata);
        out.extend_from_slice(&crc.sum().to_be_bytes());
        out
    }
    let stride = (w * 4) as usize;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&raw).map_err(|e| e.to_string())?;
    let idat = enc.finish().map_err(|e| e.to_string())?;
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    png.extend_from_slice(&chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&chunk(b"IDAT", &idat));
    png.extend_from_slice(&chunk(b"IEND", &[]));
    fs::write(path, png).map_err(|e| e.to_string())
}

fn strip_swf_jpeg_sep(data: &[u8]) -> Vec<u8> {
    let slice = if data.len() >= 4 && &data[0..4] == b"\xff\xd9\xff\xd8" {
        &data[4..]
    } else {
        data
    };
    let mut out = Vec::with_capacity(slice.len());
    let mut i = 0;
    while i < slice.len() {
        if i + 4 <= slice.len() && &slice[i..i + 4] == b"\xff\xd9\xff\xd8" {
            i += 4;
        } else {
            out.push(slice[i]);
            i += 1;
        }
    }
    out
}

fn jpeg_bytes_to_rgba_via_sips(jpg: &[u8], tmp_dir: &Path, id: u16) -> Result<(u32, u32, Vec<u8>), String> {
    let jpg_p = tmp_dir.join(format!("bmp_{}.jpg", id));
    let bmp_p = tmp_dir.join(format!("bmp_{}.bmp", id));
    fs::write(&jpg_p, jpg).map_err(|e| e.to_string())?;
    let st = Command::new("/usr/bin/sips")
        .args(["-s", "format", "bmp"])
        .arg(&jpg_p)
        .arg("--out")
        .arg(&bmp_p)
        .output()
        .map_err(|e| format!("Failed to run macOS sips: {}", e))?;
    if !st.status.success() {
        return Err(format!("sips failed decoding bitmap {}", id));
    }
    let data = fs::read(&bmp_p).map_err(|e| e.to_string())?;
    let pix_off = read_u32(&data, 10) as usize;
    let w = i32::from_le_bytes([data[18], data[19], data[20], data[21]]) as usize;
    let h_signed = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    let bpp = read_u16(&data, 28) as usize;
    let top_down = h_signed < 0;
    let h = h_signed.unsigned_abs() as usize;
    let bytes_pp = bpp / 8;
    let row_stride = ((w * bytes_pp + 3) / 4) * 4;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y };
        let row_start = pix_off + src_y * row_stride;
        for x in 0..w {
            let o = row_start + x * bytes_pp;
            let b = data[o];
            let g = data[o + 1];
            let r = data[o + 2];
            let a = if bytes_pp == 4 { data[o + 3] } else { 255 };
            let doff = (y * w + x) * 4;
            rgba[doff] = r;
            rgba[doff + 1] = g;
            rgba[doff + 2] = b;
            rgba[doff + 3] = a;
        }
    }
    Ok((w as u32, h as u32, rgba))
}

fn extract_button_652_codes(td: &[u8]) -> Option<LevelCodes> {
    if td.len() < 5 {
        return None;
    }
    let act_off = read_u16(td, 3) as usize;
    if act_off == 0 || 3 + act_off + 4 >= td.len() {
        return None;
    }
    let mut ap = 3 + act_off + 4;
    while ap < td.len() {
        let op = td[ap];
        ap += 1;
        if op == 0 {
            break;
        }
        let al = if op >= 0x80 {
            if ap + 2 > td.len() {
                break;
            }
            let v = read_u16(td, ap) as usize;
            ap += 2;
            v
        } else {
            0
        };
        if ap + al > td.len() {
            break;
        }
        let pl = &td[ap..ap + al];
        ap += al;
        if op == 0x88 && pl.len() >= 2 {
            let cnt = read_u16(pl, 0) as usize;
            let mut strs = Vec::with_capacity(cnt);
            let mut sp = 2;
            for _ in 0..cnt {
                if sp >= pl.len() {
                    break;
                }
                let (s, nsp) = read_cstr(pl, sp);
                strs.push(s);
                sp = nsp;
            }
            if strs.len() >= 45 {
                return Some(LevelCodes {
                    one_player: strs[1..=22].to_vec(),
                    two_player: strs[23..=44].to_vec(),
                });
            }
        }
    }
    None
}

/// Imports a user-supplied `bubble_struggle.swf` into `out_cache_dir`.
pub fn import_swf(swf_path: &Path, out_cache_dir: &Path) -> Result<(), String> {
    let raw = fs::read(swf_path).map_err(|e| format!("Could not read SWF: {}", e))?;
    if raw.len() < 16 {
        return Err("File is too small to be a valid SWF.".into());
    }
    let sig = &raw[0..3];
    let body: Vec<u8> = match sig {
        b"FWS" => raw[8..].to_vec(),
        b"CWS" => {
            let mut dec = ZlibDecoder::new(&raw[8..]);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| format!("Failed to decompress CWS SWF: {}", e))?;
            out
        }
        _ => return Err("Not a valid Shockwave Flash (.swf) file.".into()),
    };

    let mut br = BitReader::new(&body, 0);
    let _stage = read_rect(&mut br);
    let mut p = br.byte_pos() + 4;

    let tex_dir = out_cache_dir.join("textures");
    let wav_dir = out_cache_dir.join("wav");
    let tmp_dir = out_cache_dir.join("tmp_import");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&wav_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

    let mut shapes: HashMap<String, OutShape> = HashMap::new();
    let mut fonts: HashMap<String, Vec<Vec<OutPath>>> = HashMap::new();
    let mut texts: HashMap<String, OutText> = HashMap::new();
    let mut buttons: HashMap<String, OutButton> = HashMap::new();
    let mut sprites: HashMap<String, OutSprite> = HashMap::new();
    let mut exports: HashMap<String, u16> = HashMap::new();
    let mut id_to_export: HashMap<u16, String> = HashMap::new();
    let mut root_display: HashMap<u16, OutDisplayItem> = HashMap::new();
    let mut root_frames: HashMap<String, Vec<OutDisplayItem>> = HashMap::new();
    let mut cur_labels: Vec<String> = Vec::new();
    let mut cur_frame_num: usize = 1;

    let mut jpeg_tables: Vec<u8> = Vec::new();
    let mut raw_sounds: Vec<(u16, u8, u32, bool, u32, Vec<u8>)> = Vec::new();
    let mut level_codes = LevelCodes::default();
    let mut extracted_balls = 0usize;
    let mut extracted_bgs = 0usize;

    const BALL_ID_TO_NAME: &[(u16, &str)] = &[
        (46, "ball_1"),
        (43, "ball_2"),
        (40, "ball_3"),
        (37, "ball_4"),
        (34, "ball_5"),
        (31, "ball_6"),
    ];
    const BG_IDS: &[u16] = &[
        453, 554, 557, 567, 570, 574, 584, 587, 590, 593, 596, 599, 603, 607, 610, 614, 616, 618,
        624, 629, 633,
    ];

    while p + 2 <= body.len() {
        let tc_len = read_u16(&body, p);
        p += 2;
        let tc = tc_len >> 6;
        let mut tl = (tc_len & 0x3F) as usize;
        if tl == 0x3F {
            if p + 4 > body.len() {
                break;
            }
            tl = read_u32(&body, p) as usize;
            p += 4;
        }
        if p + tl > body.len() {
            break;
        }
        let td = &body[p..p + tl];
        p += tl;

        match tc {
            0 => break,
            8 => jpeg_tables = td.to_vec(),
            6 | 21 => {
                let cid = read_u16(td, 0);
                if BG_IDS.contains(&cid) {
                    let jpg = if tc == 6 {
                        let mut jt = jpeg_tables.as_slice();
                        if jt.len() >= 4 && &jt[0..4] == b"\xff\xd9\xff\xd8" {
                            jt = &jt[4..];
                        }
                        if jt.len() >= 2 && &jt[jt.len() - 2..] == b"\xff\xd9" {
                            jt = &jt[..jt.len() - 2];
                        }
                        let mut img = &td[2..];
                        if img.len() >= 2 && &img[0..2] == b"\xff\xd8" {
                            img = &img[2..];
                        }
                        let mut merged = Vec::with_capacity(jt.len() + img.len());
                        merged.extend_from_slice(jt);
                        merged.extend_from_slice(img);
                        merged
                    } else {
                        strip_swf_jpeg_sep(&td[2..])
                    };
                    let (w, h, rgba) = jpeg_bytes_to_rgba_via_sips(&jpg, &tmp_dir, cid)?;
                    write_rgz(&tex_dir.join(format!("bg_{}.rgz", cid)), w, h, &rgba)?;
                    extracted_bgs += 1;
                }
            }
            36 => {
                // DefineBitsLossless2 (transparent balls!)
                let cid = read_u16(td, 0);
                if let Some(&(_, bname)) = BALL_ID_TO_NAME.iter().find(|&&(id, _)| id == cid) {
                    let bfmt = td[2];
                    let w = read_u16(td, 3) as usize;
                    let h = read_u16(td, 5) as usize;
                    let mut premul = vec![0u8; w * h * 4];
                    let mut straight = vec![0u8; w * h * 4];
                    if bfmt == 3 {
                        let ct_size = td[7] as usize + 1;
                        let mut dec = ZlibDecoder::new(&td[8..]);
                        let mut zdata = Vec::new();
                        dec.read_to_end(&mut zdata).map_err(|e| e.to_string())?;
                        let pix_off = ct_size * 4;
                        let row_stride = (w + 3) & !3;
                        for y in 0..h {
                            for x in 0..w {
                                let idx = zdata[pix_off + y * row_stride + x] as usize;
                                let (r, g, b, a) = if idx < ct_size {
                                    (
                                        zdata[idx * 4],
                                        zdata[idx * 4 + 1],
                                        zdata[idx * 4 + 2],
                                        zdata[idx * 4 + 3],
                                    )
                                } else {
                                    (0, 0, 0, 0)
                                };
                                let o = (y * w + x) * 4;
                                premul[o] = r;
                                premul[o + 1] = g;
                                premul[o + 2] = b;
                                premul[o + 3] = a;
                                if a > 0 && a < 255 {
                                    straight[o] = ((r as u32 * 255 / a as u32).min(255)) as u8;
                                    straight[o + 1] = ((g as u32 * 255 / a as u32).min(255)) as u8;
                                    straight[o + 2] = ((b as u32 * 255 / a as u32).min(255)) as u8;
                                } else {
                                    straight[o] = r;
                                    straight[o + 1] = g;
                                    straight[o + 2] = b;
                                }
                                straight[o + 3] = a;
                            }
                        }
                    } else if bfmt == 5 {
                        let mut dec = ZlibDecoder::new(&td[7..]);
                        let mut zdata = Vec::new();
                        dec.read_to_end(&mut zdata).map_err(|e| e.to_string())?;
                        for i in 0..(w * h) {
                            let (a, r, g, b) = (
                                zdata[i * 4],
                                zdata[i * 4 + 1],
                                zdata[i * 4 + 2],
                                zdata[i * 4 + 3],
                            );
                            let o = i * 4;
                            premul[o] = r;
                            premul[o + 1] = g;
                            premul[o + 2] = b;
                            premul[o + 3] = a;
                            if a > 0 && a < 255 {
                                straight[o] = ((r as u32 * 255 / a as u32).min(255)) as u8;
                                straight[o + 1] = ((g as u32 * 255 / a as u32).min(255)) as u8;
                                straight[o + 2] = ((b as u32 * 255 / a as u32).min(255)) as u8;
                            } else {
                                straight[o] = r;
                                straight[o + 1] = g;
                                straight[o + 2] = b;
                            }
                            straight[o + 3] = a;
                        }
                    }
                    write_rgz(&tex_dir.join(format!("{}.rgz", bname)), w as u32, h as u32, &premul)?;
                    // Save original red ball (id=46) as the extracted app icon PNG!
                    if cid == 46 {
                        write_png_rgba(&out_cache_dir.join("app_icon.png"), w as u32, h as u32, &straight)?;
                    }
                    extracted_balls += 1;
                }
            }
            14 => {
                // DefineSound
                let cid = read_u16(td, 0);
                let flags = td[2];
                let fmt = (flags >> 4) & 0xF;
                let rate = [5512u32, 11025, 22050, 44100][((flags >> 2) & 3) as usize];
                let stereo = (flags & 1) != 0;
                let samples = read_u32(td, 3);
                raw_sounds.push((cid, fmt, rate, stereo, samples, td[7..].to_vec()));
            }
            2 | 22 | 32 => {
                let cid = read_u16(td, 0);
                let mut sbr = BitReader::new(td, 2);
                let bounds = read_rect(&mut sbr);
                let fills = read_fill_styles(&mut sbr, tc)?;
                let lines = read_line_styles(&mut sbr, tc);
                let layers = parse_shape_records(&mut sbr, fills, lines, tc, false)?;
                shapes.insert(cid.to_string(), OutShape { b: bounds, layers });
            }
            10 => {
                let cid = read_u16(td, 0);
                let first_off = read_u16(td, 2) as usize;
                let num_glyphs = first_off / 2;
                let dummy = vec![OutFillStyle {
                    t: 0,
                    c: Some([255, 255, 255, 255]),
                    m: None,
                    s: None,
                    b: None,
                }];
                let mut glyphs = Vec::with_capacity(num_glyphs);
                for i in 0..num_glyphs {
                    let off = read_u16(td, 2 + i * 2) as usize;
                    let mut gbr = BitReader::new(td, 2 + off);
                    let layers = parse_shape_records(&mut gbr, dummy.clone(), vec![], 2, true)?;
                    let mut gpaths = Vec::new();
                    for lay in layers {
                        for fg in lay.f {
                            gpaths.extend(fg.paths);
                        }
                    }
                    glyphs.push(gpaths);
                }
                fonts.insert(cid.to_string(), glyphs);
            }
            48 => {
                let cid = read_u16(td, 0);
                let flags = td[2];
                let wide = (flags & 0x08) != 0;
                let name_len = td[4] as usize;
                let mut fpos = 5 + name_len;
                let num_glyphs = read_u16(td, fpos) as usize;
                fpos += 2;
                let table_start = fpos;
                let dummy = vec![OutFillStyle {
                    t: 0,
                    c: Some([255, 255, 255, 255]),
                    m: None,
                    s: None,
                    b: None,
                }];
                let mut glyphs = Vec::with_capacity(num_glyphs);
                for i in 0..num_glyphs {
                    let off = if wide {
                        read_u32(td, fpos + i * 4) as usize
                    } else {
                        read_u16(td, fpos + i * 2) as usize
                    };
                    let mut gbr = BitReader::new(td, table_start + off);
                    let layers = parse_shape_records(&mut gbr, dummy.clone(), vec![], 2, true)?;
                    let mut gpaths = Vec::new();
                    for lay in layers {
                        for fg in lay.f {
                            gpaths.extend(fg.paths);
                        }
                    }
                    glyphs.push(gpaths);
                }
                fonts.insert(cid.to_string(), glyphs);
            }
            11 | 33 => {
                let cid = read_u16(td, 0);
                let mut tbr = BitReader::new(td, 2);
                let bounds = read_rect(&mut tbr);
                let mat = read_matrix(&mut tbr);
                let glyph_bits = tbr.read_ub(8) as usize;
                let adv_bits = tbr.read_ub(8) as usize;
                let mut records = Vec::new();
                let mut cur_font = 0u16;
                let mut cur_color = [0u8, 0, 0, 255];
                let (mut cur_x, mut cur_y, mut cur_h) = (0.0f32, 0.0f32, 12.0f32);
                loop {
                    let hdr = tbr.read_ub(8) as u8;
                    if hdr == 0 {
                        break;
                    }
                    if (hdr & 0x80) != 0 {
                        let has_font = (hdr & 8) != 0;
                        let has_color = (hdr & 4) != 0;
                        let has_y = (hdr & 2) != 0;
                        let has_x = (hdr & 1) != 0;
                        if has_font {
                            cur_font = (tbr.read_ub(8) | (tbr.read_ub(8) << 8)) as u16;
                        }
                        if has_color {
                            cur_color = read_rgba(&mut tbr, tc == 33);
                        }
                        if has_x {
                            let lo = tbr.read_ub(8) as u8;
                            let hi = tbr.read_ub(8) as u8;
                            cur_x = i16::from_le_bytes([lo, hi]) as f32 / 20.0;
                        }
                        if has_y {
                            let lo = tbr.read_ub(8) as u8;
                            let hi = tbr.read_ub(8) as u8;
                            cur_y = i16::from_le_bytes([lo, hi]) as f32 / 20.0;
                        }
                        if has_font {
                            let lo = tbr.read_ub(8) as u8;
                            let hi = tbr.read_ub(8) as u8;
                            cur_h = u16::from_le_bytes([lo, hi]) as f32 / 20.0;
                        }
                    } else {
                        let count = (hdr & 0x7F) as usize;
                        let mut gvec = Vec::with_capacity(count);
                        let mut total_adv = 0.0f32;
                        for _ in 0..count {
                            let gidx = tbr.read_ub(glyph_bits) as usize;
                            let adv = round2(tbr.read_sb(adv_bits) as f32 / 20.0);
                            total_adv += adv;
                            gvec.push((gidx, adv));
                        }
                        tbr.align();
                        records.push(OutTextRecord {
                            font: cur_font,
                            c: cur_color,
                            x: round2(cur_x),
                            y: round2(cur_y),
                            h: round2(cur_h),
                            g: gvec,
                        });
                        cur_x += total_adv;
                    }
                }
                texts.insert(cid.to_string(), OutText { b: bounds, m: mat, r: records });
            }
            34 => {
                let cid = read_u16(td, 0);
                if cid == 652 {
                    if let Some(codes) = extract_button_652_codes(td) {
                        level_codes = codes;
                    }
                }
                let mut pos = 5;
                let (mut up, mut over, mut down) = (Vec::new(), Vec::new(), Vec::new());
                while pos < td.len() {
                    let flags = td[pos];
                    pos += 1;
                    if flags == 0 {
                        break;
                    }
                    let char_id = read_u16(td, pos);
                    pos += 2;
                    let depth = read_u16(td, pos);
                    pos += 2;
                    let mut bbr = BitReader::new(td, pos);
                    let m = read_matrix(&mut bbr);
                    let cx = read_cxform(&mut bbr, true);
                    pos = bbr.byte_pos();
                    let rec = OutButtonRecord {
                        id: char_id,
                        d: depth,
                        m,
                        cx,
                    };
                    if (flags & 1) != 0 {
                        up.push(OutButtonRecord { id: rec.id, d: rec.d, m: rec.m, cx: rec.cx });
                    }
                    if (flags & 2) != 0 {
                        over.push(OutButtonRecord { id: rec.id, d: rec.d, m: rec.m, cx: rec.cx });
                    }
                    if (flags & 4) != 0 {
                        down.push(rec);
                    }
                }
                up.sort_by_key(|r| r.d);
                over.sort_by_key(|r| r.d);
                down.sort_by_key(|r| r.d);
                buttons.insert(cid.to_string(), OutButton { up, over, down });
            }
            56 => {
                let cnt = read_u16(td, 0) as usize;
                let mut ep = 2;
                for _ in 0..cnt {
                    let cid = read_u16(td, ep);
                    ep += 2;
                    let (nm, nep) = read_cstr(td, ep);
                    ep = nep;
                    exports.entry(nm.clone()).or_insert(cid);
                    id_to_export.entry(cid).or_insert(nm);
                }
            }
            39 => {
                let cid = read_u16(td, 0);
                let mut sp = 4;
                let mut sdisp: HashMap<u16, OutDisplayItem> = HashMap::new();
                let mut sframes: Vec<Vec<OutDisplayItem>> = Vec::new();
                let mut slabels: HashMap<String, usize> = HashMap::new();
                let mut cur_sf = 0usize;
                while sp + 2 <= td.len() {
                    let stc_len = read_u16(td, sp);
                    sp += 2;
                    let stc = stc_len >> 6;
                    let mut stl = (stc_len & 0x3F) as usize;
                    if stl == 0x3F {
                        if sp + 4 > td.len() {
                            break;
                        }
                        stl = read_u32(td, sp) as usize;
                        sp += 4;
                    }
                    if sp + stl > td.len() {
                        break;
                    }
                    let std = &td[sp..sp + stl];
                    sp += stl;
                    match stc {
                        0 => break,
                        26 => apply_place(&mut sdisp, std),
                        28 => { sdisp.remove(&read_u16(std, 0)); }
                        43 => {
                            let (lbl, _) = read_cstr(std, 0);
                            slabels.insert(lbl, cur_sf);
                        }
                        1 => {
                            sframes.push(sorted_display(&sdisp));
                            cur_sf += 1;
                        }
                        _ => {}
                    }
                }
                sprites.insert(
                    cid.to_string(),
                    OutSprite {
                        frames: sframes,
                        labels: slabels,
                    },
                );
            }
            26 => apply_place(&mut root_display, td),
            28 => { root_display.remove(&read_u16(td, 0)); }
            43 => {
                let (lbl, _) = read_cstr(td, 0);
                cur_labels.push(lbl);
            }
            1 => {
                if !cur_labels.is_empty() || matches!(cur_frame_num, 5 | 27 | 55 | 288 | 289) {
                    let snap = sorted_display(&root_display);
                    for lbl in &cur_labels {
                        if matches!(
                            lbl.as_str(),
                            "welcome" | "controls" | "start" | "gameover" | "levelcode"
                        ) {
                            root_frames.insert(lbl.clone(), snap.clone());
                        }
                    }
                    if cur_frame_num == 27 {
                        root_frames.insert("controls_open".into(), snap);
                    }
                }
                cur_labels.clear();
                cur_frame_num += 1;
            }
            _ => {}
        }
    }

    if extracted_balls < 6 || extracted_bgs < 18 || !root_frames.contains_key("welcome") {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(
            "This SWF does not look like the 22-level Bubble Struggle (bubble_struggle.swf) file."
                .into(),
        );
    }

    // Convert all sounds to 44.1kHz 16-bit mono WAV via built-in macOS `/usr/bin/afconvert`
    for (cid, fmt, rate, stereo, samples, sdata) in raw_sounds {
        let name = id_to_export
            .get(&cid)
            .cloned()
            .unwrap_or_else(|| format!("sound_{}", cid));
        let dst_wav = wav_dir.join(format!("{}.wav", name));
        if fmt == 2 && sdata.len() > 2 {
            // MP3 (skip 2-byte SeekSamples)
            let tmp_mp3 = tmp_dir.join(format!("{}.mp3", name));
            fs::write(&tmp_mp3, &sdata[2..]).map_err(|e| e.to_string())?;
            let st = Command::new("/usr/bin/afconvert")
                .args(["-f", "WAVE", "-d", "LEI16@44100", "-c", "1"])
                .arg(&tmp_mp3)
                .arg(&dst_wav)
                .output()
                .map_err(|e| format!("Failed to run macOS afconvert: {}", e))?;
            if !st.status.success() {
                return Err(format!("afconvert failed on audio clip '{}'", name));
            }
        } else if fmt == 1 {
            // ADPCM -> WAV via hound, then resample to 44.1kHz mono via afconvert
            let pcm = decode_swf_adpcm(&sdata, stereo, samples as usize);
            let tmp_wav = tmp_dir.join(format!("{}_raw.wav", name));
            let spec = hound::WavSpec {
                channels: if stereo { 2 } else { 1 },
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            {
                let mut writer = hound::WavWriter::create(&tmp_wav, spec).map_err(|e| e.to_string())?;
                for s in pcm {
                    writer.write_sample(s).map_err(|e| e.to_string())?;
                }
                writer.finalize().map_err(|e| e.to_string())?;
            }
            let st = Command::new("/usr/bin/afconvert")
                .args(["-f", "WAVE", "-d", "LEI16@44100", "-c", "1"])
                .arg(&tmp_wav)
                .arg(&dst_wav)
                .output()
                .map_err(|e| format!("Failed to run macOS afconvert: {}", e))?;
            if !st.status.success() {
                return Err(format!("afconvert failed resampling '{}'", name));
            }
        }
    }

    // Write compressed vector pack (`swf_vectors.json.z`)
    let pack = OutPack {
        shapes,
        fonts,
        texts,
        buttons,
        sprites,
        exports,
        root_frames,
    };
    let json_bytes = serde_json::to_vec(&pack).map_err(|e| e.to_string())?;
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&json_bytes).map_err(|e| e.to_string())?;
    let comp = enc.finish().map_err(|e| e.to_string())?;
    fs::write(out_cache_dir.join("swf_vectors.json.z"), comp).map_err(|e| e.to_string())?;

    // Write extracted level codes
    let codes_json = serde_json::to_string_pretty(&level_codes).map_err(|e| e.to_string())?;
    fs::write(out_cache_dir.join("level_codes.json"), codes_json).map_err(|e| e.to_string())?;

    // Clean up temp files & write completion marker atomically last
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::write(out_cache_dir.join("cache_version.txt"), CACHE_VERSION).map_err(|e| e.to_string())?;

    Ok(())
}
