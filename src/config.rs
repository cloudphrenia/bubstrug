use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use winit::keyboard::KeyCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMode {
    Keyboard,
    Mouse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerBindings {
    pub mode: ControlMode,
    pub left: String,
    pub right: String,
    pub fire: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighScoreEntry {
    pub name: String,
    pub score: u32,
    pub level: u8,
    pub two_player: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub volume: f32, // 0.0..=100.0
    pub sound_enabled: bool,
    pub player1: PlayerBindings,
    pub player2: PlayerBindings,
    pub high_scores: Vec<HighScoreEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        // Matches original SWF defaults:
        // P1: Left (37), Right (39), Space (32)
        // P2: X (88), C (67), W (87)
        Self {
            volume: 100.0,
            sound_enabled: true,
            player1: PlayerBindings {
                mode: ControlMode::Keyboard,
                left: "ArrowLeft".into(),
                right: "ArrowRight".into(),
                fire: "Space".into(),
            },
            player2: PlayerBindings {
                mode: ControlMode::Keyboard,
                left: "KeyX".into(),
                right: "KeyC".into(),
                fire: "KeyW".into(),
            },
            high_scores: vec![
                HighScoreEntry { name: "KRESO".into(), score: 25000, level: 22, two_player: false },
                HighScoreEntry { name: "DEVIL".into(), score: 15000, level: 15, two_player: false },
                HighScoreEntry { name: "BUBBL".into(), score: 8000, level: 10, two_player: false },
                HighScoreEntry { name: "STRUG".into(), score: 4000, level: 5, two_player: false },
                HighScoreEntry { name: "NEWB".into(), score: 1500, level: 2, two_player: false },
            ],
        }
    }
}

impl AppConfig {
    fn config_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        let mut p = PathBuf::from(home);
        p.push("Library");
        p.push("Application Support");
        p.push("BubbleStruggle");
        Some(p.join("config.json"))
    }

    pub fn load() -> Self {
        if let Some(path) = Self::config_path() {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&text) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::config_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = fs::write(path, json);
            }
        }
    }

    pub fn qualifies_high_score(&self, score: u32) -> bool {
        if score == 0 {
            return false;
        }
        self.high_scores.len() < 10 || self.high_scores.iter().any(|e| score > e.score)
    }

    pub fn add_high_score(&mut self, name: String, score: u32, level: u8, two_player: bool) -> usize {
        let clean = if name.trim().is_empty() {
            "PLAYER".to_string()
        } else {
            name.trim().chars().take(12).collect()
        };
        self.high_scores.push(HighScoreEntry {
            name: clean,
            score,
            level,
            two_player,
        });
        self.high_scores.sort_by(|a, b| b.score.cmp(&a.score));
        self.high_scores.truncate(10);
        let rank = self
            .high_scores
            .iter()
            .position(|e| e.score == score)
            .unwrap_or(self.high_scores.len().saturating_sub(1))
            + 1;
        self.save();
        rank
    }
}

pub fn keycode_to_name(code: KeyCode) -> String {
    format!("{:?}", code)
}

pub fn key_display_label(name: &str) -> String {
    match name {
        "ArrowLeft" => "LEFT".into(),
        "ArrowRight" => "RIGHT".into(),
        "ArrowUp" => "UP".into(),
        "ArrowDown" => "DOWN".into(),
        "Space" => "SPACE".into(),
        "ShiftLeft" => "L-SHIFT".into(),
        "ShiftRight" => "R-SHIFT".into(),
        "ControlLeft" => "L-CTRL".into(),
        "ControlRight" => "R-CTRL".into(),
        "AltLeft" => "L-ALT".into(),
        "AltRight" => "R-ALT".into(),
        "Enter" => "ENTER".into(),
        s if s.starts_with("Key") && s.len() == 4 => s[3..].to_string(),
        s if s.starts_with("Digit") && s.len() == 6 => s[5..].to_string(),
        other => other.to_uppercase(),
    }
}

pub fn name_matches_keycode(name: &str, code: KeyCode) -> bool {
    keycode_to_name(code) == name
}
