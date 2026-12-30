use flate2::read::ZlibDecoder;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use tiny_skia::{IntSize, Pixmap};

pub struct Assets {
    pub balls: [Pixmap; 6],
    pub backgrounds: HashMap<u16, Pixmap>,
}

fn decode_rgz(data: &[u8]) -> Result<Pixmap, String> {
    if data.len() < 8 {
        return Err("Corrupt .rgz texture (too short)".into());
    }
    let w = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let h = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let mut decoder = ZlibDecoder::new(&data[8..]);
    let mut raw = Vec::with_capacity((w * h * 4) as usize);
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("Failed to decompress texture: {}", e))?;
    let size = IntSize::from_wh(w, h).ok_or_else(|| "Invalid texture dimensions".to_string())?;
    Pixmap::from_vec(raw, size).ok_or_else(|| "Failed to build Pixmap".to_string())
}

fn load_rgz_file(path: &Path) -> Result<Pixmap, String> {
    let bytes = fs::read(path).map_err(|e| format!("Missing {}: {}", path.display(), e))?;
    decode_rgz(&bytes)
}

impl Assets {
    pub fn load_from_cache(cache_dir: &Path) -> Result<Self, String> {
        let tex_dir = cache_dir.join("textures");
        let balls = [
            load_rgz_file(&tex_dir.join("ball_1.rgz"))?,
            load_rgz_file(&tex_dir.join("ball_2.rgz"))?,
            load_rgz_file(&tex_dir.join("ball_3.rgz"))?,
            load_rgz_file(&tex_dir.join("ball_4.rgz"))?,
            load_rgz_file(&tex_dir.join("ball_5.rgz"))?,
            load_rgz_file(&tex_dir.join("ball_6.rgz"))?,
        ];

        const BG_IDS: &[u16] = &[
            453, 554, 557, 567, 570, 574, 584, 587, 590, 593, 596, 599, 603, 607, 610, 614, 616,
            618, 624, 629, 633,
        ];
        let mut backgrounds = HashMap::with_capacity(BG_IDS.len());
        for &id in BG_IDS {
            let p = tex_dir.join(format!("bg_{}.rgz", id));
            if p.is_file() {
                backgrounds.insert(id, load_rgz_file(&p)?);
            }
        }

        Ok(Self { balls, backgrounds })
    }

    pub fn ball(&self, color_idx_1based: u8) -> &Pixmap {
        let idx = color_idx_1based.saturating_sub(1).min(5) as usize;
        &self.balls[idx]
    }

    pub fn bitmap_by_id(&self, id: u16) -> Option<&Pixmap> {
        match id {
            46 => Some(&self.balls[0]),
            43 => Some(&self.balls[1]),
            40 => Some(&self.balls[2]),
            37 => Some(&self.balls[3]),
            34 => Some(&self.balls[4]),
            31 => Some(&self.balls[5]),
            other => self.backgrounds.get(&other),
        }
    }
}
