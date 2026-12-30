use crate::assets::Assets;
use crate::config::{key_display_label, ControlMode};
use crate::game::{
    DevilMood, Facing, GameState, PlayPhase, RebindTarget, Screen, WeaponKind, STAGE_H, STAGE_W,
};
use crate::levels::{DividerKind, BALL_SCALES};
use crate::swf_render::{ButtonVisualState, Cxform, DrawOverrides, SwfLibrary};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use tiny_skia::{
    Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};

pub const RENDER_SCALE: f32 = 2.0; // Crisp 2x Retina internal resolution (1400x900)
pub const BUF_W: u32 = (STAGE_W * RENDER_SCALE) as u32;
pub const BUF_H: u32 = (STAGE_H * RENDER_SCALE) as u32;

#[derive(Debug, Clone, Copy)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

// Exact original SWF Welcome menu button bounds!
// Order matches original SWF menu top-to-bottom: 1 PLAYER, 2 PLAYERS, LEVEL CODE, CONTROLS
// Plus a matching High Scores button at bottom-left!
pub const WELCOME_BTNS: [UiRect; 5] = [
    UiRect::new(94.7, 162.7, 163.0, 46.8), // 0: 1 PLAYER (SWF btn 330)
    UiRect::new(94.7, 211.9, 163.0, 46.8), // 1: 2 PLAYERS (SWF btn 332)
    UiRect::new(94.7, 261.1, 163.0, 46.8), // 2: LEVEL CODE (SWF btn 336)
    UiRect::new(94.7, 310.3, 163.0, 46.8), // 3: CONTROLS (SWF btn 334)
    UiRect::new(94.7, 376.0, 163.0, 34.0), // 4: HIGH SCORES (native local leaderboard)
];

// Exact original SWF Controls screen (`setcontrols`) button bounds!
pub const CTRL_TAB_P1: UiRect = UiRect::new(84.3, 113.9, 187.3, 53.8);
pub const CTRL_TAB_P2: UiRect = UiRect::new(84.3, 170.9, 187.3, 53.8);
pub const CTRL_MODE_KB: UiRect = UiRect::new(470.6, 37.9, 65.6, 53.8);
pub const CTRL_MODE_MOUSE: UiRect = UiRect::new(543.8, 37.4, 65.6, 53.8);
pub const CTRL_BIND_LEFT: UiRect = UiRect::new(347.6, 211.2, 65.5, 53.8);
pub const CTRL_BIND_FIRE: UiRect = UiRect::new(445.6, 211.2, 65.5, 53.8);
pub const CTRL_BIND_RIGHT: UiRect = UiRect::new(539.6, 211.2, 65.5, 53.8);
pub const CTRL_VOL_BAR: UiRect = UiRect::new(327.8, 356.8, 270.25, 48.4);
pub const CTRL_BACK: UiRect = UiRect::new(97.6, 357.4, 131.1, 48.4);

// Exact original SWF Level Code screen button bounds!
pub const CODE_SUBMIT: UiRect = UiRect::new(265.7, 326.7, 168.6, 43.0);
pub const CODE_BACK: UiRect = UiRect::new(265.7, 388.3, 168.6, 43.0);

pub const HS_BACK: UiRect = UiRect::new(265.7, 388.3, 168.6, 43.0);

// Exact original SWF HUD Quit button (`id=471`)
pub const HUD_QUIT_BTN: UiRect = UiRect::new(229.8, 411.4, 43.9, 29.7);
pub const QUIT_YES_BTN: UiRect = UiRect::new(230.0, 224.0, 108.0, 36.0);
pub const QUIT_NO_BTN: UiRect = UiRect::new(362.0, 224.0, 108.0, 36.0);

// Game Over & Victory buttons
pub const GAMEOVER_SAVE_BTN: UiRect = UiRect::new(520.0, 286.0, 100.0, 34.0);
pub const GAMEOVER_RETRY_BTN: UiRect = UiRect::new(240.0, 363.3, 168.6, 43.0);
pub const GAMEOVER_MENU_BTN: UiRect = UiRect::new(37.6, 363.3, 168.6, 43.0);
pub const VICTORY_FINISH_BTN: UiRect = UiRect::new(260.0, 265.0, 180.0, 42.0);
pub const SETUP_PICK_BTN: UiRect = UiRect::new(205.0, 294.0, 290.0, 44.0);

pub struct Renderer {
    pub pixmap: Pixmap,
    pub swf: Option<SwfLibrary>,
    font: Option<FontVec>,
    font_bold: Option<FontVec>,
}

impl Renderer {
    pub fn new() -> Self {
        let font_bold = load_system_font(&[
            "/System/Library/Fonts/Supplemental/Arial Black.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
            "/System/Library/Fonts/Supplemental/Impact.ttf",
        ]);
        let font = load_system_font(&[
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ]);
        Self {
            pixmap: Pixmap::new(BUF_W, BUF_H).expect("Create render Pixmap"),
            swf: None,
            font,
            font_bold,
        }
    }

    pub fn load_swf_cache(&mut self, cache_dir: &std::path::Path) -> Result<(), String> {
        self.swf = Some(SwfLibrary::load_from_cache(cache_dir)?);
        Ok(())
    }

    fn stage_xf() -> Transform {
        Transform::from_scale(RENDER_SCALE, RENDER_SCALE)
    }

    pub fn render(&mut self, game: &GameState, assets: Option<&Assets>) {
        self.pixmap.fill(Color::from_rgba8(20, 20, 26, 255));
        if game.screen == Screen::Setup || self.swf.is_none() || assets.is_none() {
            self.draw_setup(game);
            return;
        }
        let assets = assets.unwrap();
        match game.screen {
            Screen::Setup => self.draw_setup(game),
            Screen::Welcome => self.draw_welcome(game, assets),
            Screen::Controls => self.draw_controls(game, assets),
            Screen::LevelCode => self.draw_level_code(game, assets),
            Screen::HighScores => self.draw_high_scores(game, assets),
            Screen::Playing => self.draw_playing(game, assets),
            Screen::GameOver => self.draw_game_over(game, assets),
        }
    }

    // -------------------------------------------------------------------------
    // First-Launch SWF Importer Setup Screen (100% asset-free!)
    // -------------------------------------------------------------------------
    fn draw_setup(&mut self, game: &GameState) {
        // Dark architectural slate background
        self.fill_rect(0.0, 0.0, STAGE_W, STAGE_H, [24, 26, 36, 255]);
        // Subtle geometric accent stripes
        self.fill_rect(0.0, 0.0, STAGE_W, 6.0, [225, 70, 50, 255]);
        self.fill_rect(0.0, STAGE_H - 6.0, STAGE_W, 6.0, [225, 70, 50, 255]);

        // Emblem icon (original red/orange bubble + harpoon arrow)
        self.fill_circle(350.0, 62.0, 26.0, [220, 55, 45, 255]);
        self.fill_circle(341.0, 53.0, 7.0, [255, 165, 145, 170]);

        self.draw_text_centered("BUBBLE STRUGGLE", 350.0, 98.0, 28.0, [255, 235, 95, 255], true);
        self.draw_text_centered(
            "NATIVE MACOS ENGINE  •  FIRST-TIME SETUP",
            350.0,
            132.0,
            12.0,
            [175, 185, 205, 255],
            false,
        );

        // Drag-and-drop target zone
        let drop_bg = if game.setup_drag_hover {
            [42, 68, 52, 255]
        } else {
            [32, 36, 50, 255]
        };
        let drop_border = if game.setup_drag_hover {
            [110, 245, 130, 255]
        } else {
            [230, 195, 65, 210]
        };
        self.fill_rect(96.0, 162.0, 508.0, 114.0, drop_bg);
        self.stroke_rect(96.0, 162.0, 508.0, 114.0, drop_border, if game.setup_drag_hover { 3.0 } else { 2.0 });

        let drop_title = if game.setup_drag_hover {
            "DROP bubble_struggle.swf TO IMPORT!"
        } else {
            "Drag & drop your bubble_struggle.swf here"
        };
        self.draw_text_centered(
            drop_title,
            350.0,
            190.0,
            18.0,
            if game.setup_drag_hover { [135, 255, 155, 255] } else { [245, 245, 255, 255] },
            true,
        );
        self.draw_text_centered(
            "Assets, sounds, vectors & icon are extracted locally once into Application Support.",
            350.0,
            224.0,
            12.0,
            [185, 195, 215, 255],
            false,
        );
        self.draw_text_centered(
            "Requires the classic 22-level Shockwave Flash file (bubble_struggle.swf).",
            350.0,
            244.0,
            11.5,
            [150, 160, 180, 255],
            false,
        );

        // Choose File button
        self.draw_button(
            SETUP_PICK_BTN,
            "CHOOSE bubble_struggle.swf...",
            SETUP_PICK_BTN.contains(game.mouse_x, game.mouse_y),
            true,
        );

        if let Some(ref st) = game.setup_status {
            self.draw_text_centered(st, 350.0, 356.0, 14.0, [255, 235, 110, 255], true);
        } else if let Some(ref err) = game.setup_error {
            self.draw_text_centered(err, 350.0, 356.0, 13.0, [255, 105, 95, 255], true);
        }

        self.draw_text_centered(
            "No copyrighted game assets are bundled with this open-source app.",
            350.0,
            412.0,
            11.0,
            [135, 142, 160, 255],
            false,
        );
    }

    // -------------------------------------------------------------------------
    // Welcome Screen — 100% Authentic SWF Frame 5 (`welcome`)!
    // -------------------------------------------------------------------------
    fn draw_welcome(&mut self, game: &GameState, assets: &Assets) {
        let mut ov = DrawOverrides {
            anim_frame: (game.anim_time * 30.0) as usize,
            // Hide the sliding transition shutter (339) and copyright link (321)
            hide_ids: &[339, 321],
            hide_names: if game.devil_mood == DevilMood::TwoPlayer {
                &["vrag"]
            } else {
                &["vrag2"]
            },
            ..DrawOverrides::default()
        };

        // Authentic devil mascot expression (`v6vrag` id=286):
        // 0=miran, 1=misli, 2=grin, 3=pljuca, 4=controls
        let vrag_frame = match game.devil_mood {
            DevilMood::OnePlayer => 3, // pljuca
            DevilMood::LevelCode => 2, // grin
            DevilMood::Controls => 4,  // controls
            _ => 0,                    // miran
        };
        ov.sprite_frames.insert(286, vrag_frame);
        // Keep vrag2 sub-sprites on frame 0 like original SWF
        ov.sprite_frames.insert(323, 0);

        // Authentic SWF button hover states (`330`, `332`, `336`, `334`)
        let btn_ids = [330u16, 332, 336, 334];
        for (i, &bid) in btn_ids.iter().enumerate() {
            if game.menu_hover == Some(i) {
                ov.button_states.insert(bid, ButtonVisualState::Over);
            }
        }

        self.swf
            .as_ref()
            .unwrap()
            .draw_root_frame(&mut self.pixmap, assets, "welcome", Self::stage_xf(), &ov);

        // Native High Scores button styled identically to the yellow/red SWF menu frame
        let hs = WELCOME_BTNS[4];
        let hovered = game.menu_hover == Some(4);
        self.fill_rect(hs.x - 5.0, hs.y - 4.0, hs.w + 10.0, hs.h + 8.0, [215, 195, 20, 255]);
        self.stroke_rect(hs.x - 5.0, hs.y - 4.0, hs.w + 10.0, hs.h + 8.0, [115, 95, 10, 255], 2.0);
        let fill = if hovered { [230, 75, 45, 255] } else { [208, 72, 52, 235] };
        self.fill_rect(hs.x, hs.y, hs.w, hs.h, fill);
        self.stroke_rect(hs.x, hs.y, hs.w, hs.h, [245, 230, 45, 255], 1.5);
        self.draw_text_centered(
            "HIGH SCORES",
            hs.x + hs.w * 0.5,
            hs.y + 8.0,
            16.0,
            [255, 240, 40, 255],
            true,
        );
    }

    // -------------------------------------------------------------------------
    // Controls & Audio Screen — Authentic SWF `controls_open` (`setcontrols`)!
    // -------------------------------------------------------------------------
    fn draw_controls(&mut self, game: &GameState, assets: &Assets) {
        let mut ov = DrawOverrides {
            anim_frame: (game.anim_time * 30.0) as usize,
            // Hide shutter (339), copyright (321), default key sprite (415),
            // space helmets (115), and vol slider knob (445)
            hide_ids: &[339, 321, 415, 445, 115],
            hide_names: &["menu", "tipka", "kaciga"],
            ..DrawOverrides::default()
        };

        let bindings = if game.controls_player_tab == 1 {
            &game.config.player1
        } else {
            &game.config.player2
        };

        // Highlight selected P1/P2, Keyboard/Mouse, and Quality indicators in original SWF sprites
        ov.sprite_frames
            .insert(342, if game.controls_player_tab == 1 { 0 } else { 1 });
        ov.sprite_frames
            .insert(440, if bindings.mode == ControlMode::Keyboard { 1 } else { 0 });
        ov.sprite_frames
            .insert(443, if bindings.mode == ControlMode::Mouse { 1 } else { 0 });
        // Quality checkboxes: always show High selected (Retina native!)
        ov.sprite_frames.insert(428, 0);

        // Button hover states
        let hover_checks: &[(u16, UiRect)] = &[
            (429, CTRL_TAB_P1),
            (430, CTRL_TAB_P2),
            (432, CTRL_MODE_KB),
            (433, CTRL_MODE_MOUSE),
            (431, CTRL_BIND_LEFT),
            (434, CTRL_BIND_FIRE),
            (435, CTRL_BIND_RIGHT),
            (436, CTRL_BACK),
        ];
        for &(bid, rect) in hover_checks {
            if rect.contains(game.mouse_x, game.mouse_y) {
                ov.button_states.insert(bid, ButtonVisualState::Over);
            }
        }

        // Draw authentic SWF stone walls + `setcontrols` yellow beveled panels & devil illustrations!
        self.swf.as_ref().unwrap().draw_root_frame(
            &mut self.pixmap,
            assets,
            "controls_open",
            Self::stage_xf(),
            &ov,
        );

        // Highlight active Player tab border
        let active_tab = if game.controls_player_tab == 1 {
            CTRL_TAB_P1
        } else {
            CTRL_TAB_P2
        };
        self.stroke_rect(active_tab.x, active_tab.y, active_tab.w, active_tab.h, [255, 245, 70, 255], 3.0);

        // Highlight active Keyboard / Mouse mode border
        let active_mode = if bindings.mode == ControlMode::Keyboard {
            CTRL_MODE_KB
        } else {
            CTRL_MODE_MOUSE
        };
        self.stroke_rect(
            active_mode.x,
            active_mode.y,
            active_mode.w,
            active_mode.h,
            [255, 245, 70, 255],
            3.0,
        );

        // Draw live key labels inside the 3 SWF key boxes (Left / Fire / Right)
        let key_slots = [
            (CTRL_BIND_LEFT, RebindTarget::Left, &bindings.left, "M-L"),
            (CTRL_BIND_FIRE, RebindTarget::Fire, &bindings.fire, "CLK"),
            (CTRL_BIND_RIGHT, RebindTarget::Right, &bindings.right, "M-R"),
        ];
        for (rect, target, val, mouse_lbl) in key_slots {
            let is_rebind = game.rebinding == Some(target);
            let txt = if bindings.mode == ControlMode::Mouse {
                mouse_lbl.to_string()
            } else if is_rebind {
                "...".into()
            } else {
                key_display_label(val)
            };
            if is_rebind {
                self.fill_rect(rect.x + 2.0, rect.y + 2.0, rect.w - 4.0, rect.h - 4.0, [240, 80, 30, 220]);
            }
            let sz = if txt.len() > 5 { 11.0 } else { 15.0 };
            self.draw_text_centered(
                &txt,
                rect.x + rect.w * 0.5,
                rect.y + 18.0,
                sz,
                [255, 245, 80, 255],
                true,
            );
        }

        if game.rebinding.is_some() {
            self.fill_rect(355.0, 290.0, 240.0, 36.0, [25, 20, 20, 230]);
            self.stroke_rect(355.0, 290.0, 240.0, 36.0, [255, 225, 60, 255], 2.0);
            self.draw_text_centered(
                "PRESS ANY KEY...",
                475.0,
                300.0,
                15.0,
                [255, 240, 80, 255],
                true,
            );
        }

        // Draw live volume slider bar + knob at exact SWF `volme` / `voljmmtr` position!
        let frac = (game.config.volume / 100.0).clamp(0.0, 1.0);
        let vx = CTRL_VOL_BAR.x;
        let vy = CTRL_VOL_BAR.y + 12.0;
        let vw = CTRL_VOL_BAR.w;
        self.fill_rect(vx, vy, vw, 24.0, [40, 35, 35, 220]);
        let bar_col = if game.config.volume < 10.0 {
            [150, 50, 50, 255]
        } else {
            [235, 190, 35, 255]
        };
        self.fill_rect(vx + 2.0, vy + 2.0, (vw - 4.0) * frac, 20.0, bar_col);
        self.stroke_rect(vx, vy, vw, 24.0, [240, 215, 65, 255], 2.0);
        let knob_x = vx + vw * frac;
        self.fill_rect(knob_x - 8.0, CTRL_VOL_BAR.y + 4.0, 16.0, 40.0, [230, 55, 40, 255]);
        self.stroke_rect(knob_x - 8.0, CTRL_VOL_BAR.y + 4.0, 16.0, 40.0, [255, 235, 90, 255], 2.0);
        let vol_lbl = if game.config.volume < 10.0 {
            "MUTED".into()
        } else {
            format!("VOLUME: {}%", game.config.volume.round() as i32)
        };
        self.draw_text_centered(&vol_lbl, vx + vw * 0.5, vy + 5.0, 13.0, [255, 255, 255, 255], true);
    }

    // -------------------------------------------------------------------------
    // Level Code Screen — Authentic SWF `levelcode` Frame 289!
    // -------------------------------------------------------------------------
    fn draw_level_code(&mut self, game: &GameState, assets: &Assets) {
        let mut ov = DrawOverrides {
            anim_frame: (game.anim_time * 30.0) as usize,
            hide_ids: &[650], // hide sliding transition shutter
            ..DrawOverrides::default()
        };
        if CODE_SUBMIT.contains(game.mouse_x, game.mouse_y) {
            ov.button_states.insert(652, ButtonVisualState::Over);
        }
        if CODE_BACK.contains(game.mouse_x, game.mouse_y) {
            ov.button_states.insert(654, ButtonVisualState::Over);
        }

        self.swf.as_ref().unwrap().draw_root_frame(
            &mut self.pixmap,
            assets,
            "levelcode",
            Self::stage_xf(),
            &ov,
        );

        // Live text input inside SWF EditText box `id=657` at (245.95, 237.55, 209.7, 31.05)
        let cursor = if ((game.anim_time * 2.5) as i32) % 2 == 0 { "_" } else { "" };
        let disp = format!("{}{}", game.code_input, cursor);
        self.draw_text_centered(&disp, 350.0, 240.0, 24.0, [255, 240, 60, 255], true);

        if let Some(ref err) = game.code_error {
            self.fill_rect(210.0, 286.0, 280.0, 26.0, [40, 10, 10, 220]);
            self.draw_text_centered(err, 350.0, 292.0, 13.0, [255, 110, 90, 255], true);
        }
    }

    // -------------------------------------------------------------------------
    // High Scores Screen — Styled with Authentic SWF Stone Wall & Yellow Bevels!
    // -------------------------------------------------------------------------
    fn draw_high_scores(&mut self, game: &GameState, assets: &Assets) {
        let ov = DrawOverrides::default();
        // Draw authentic SWF stone brick wall (`dzid` id=178)
        let wall_xf = Self::stage_xf()
            .pre_concat(Transform::from_translate(347.9, 225.9))
            .pre_concat(Transform::from_scale(1.0, 1.4));
        self.swf.as_ref().unwrap().draw_character(
            &mut self.pixmap,
            assets,
            178,
            wall_xf,
            Cxform::from_swf(&[205, 205, 205, 256, 0, 0, 0, 0]),
            &ov,
        );

        // Authentic SWF yellow beveled panel (`id=327`) stretched cleanly
        self.fill_rect(86.0, 24.0, 528.0, 352.0, [215, 195, 22, 255]);
        self.stroke_rect(86.0, 24.0, 528.0, 352.0, [110, 95, 12, 255], 3.0);
        self.fill_rect(96.0, 34.0, 508.0, 332.0, [165, 52, 38, 242]);
        self.stroke_rect(96.0, 34.0, 508.0, 332.0, [245, 230, 55, 255], 2.0);

        self.draw_text_centered("HIGH SCORES", 350.0, 44.0, 28.0, [255, 240, 50, 255], true);
        self.draw_text("#", 122.0, 84.0, 13.0, [255, 235, 120, 255], true);
        self.draw_text("PLAYER", 160.0, 84.0, 13.0, [255, 235, 120, 255], true);
        self.draw_text("MODE", 325.0, 84.0, 13.0, [255, 235, 120, 255], true);
        self.draw_text("LEVEL", 412.0, 84.0, 13.0, [255, 235, 120, 255], true);
        self.draw_text("SCORE", 495.0, 84.0, 13.0, [255, 235, 120, 255], true);
        self.fill_rect(112.0, 102.0, 476.0, 1.5, [255, 230, 80, 180]);

        for (idx, entry) in game.config.high_scores.iter().take(10).enumerate() {
            let y = 110.0 + (idx as f32) * 25.0;
            let col = if idx == 0 {
                [255, 245, 70, 255]
            } else {
                [255, 250, 225, 255]
            };
            self.draw_text(&format!("{}.", idx + 1), 122.0, y, 14.0, col, true);
            self.draw_text(&entry.name, 160.0, y, 14.0, col, true);
            self.draw_text(if entry.two_player { "2P" } else { "1P" }, 332.0, y, 13.0, col, false);
            self.draw_text(&format!("LV {}", entry.level), 414.0, y, 13.0, col, false);
            self.draw_text(&format!("{}", entry.score), 495.0, y, 14.0, col, true);
        }

        // Authentic SWF Back button (`id=651` frame + `id=654` button + `id=655` label)
        let mut bov = DrawOverrides::default();
        if HS_BACK.contains(game.mouse_x, game.mouse_y) {
            bov.button_states.insert(654, ButtonVisualState::Over);
        }
        let fxf = Self::stage_xf()
            .pre_concat(Transform::from_translate(350.0, 409.8))
            .pre_concat(Transform::from_scale(0.87, 0.205));
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 651, fxf, Cxform::default(), &bov);
        let bxf = Self::stage_xf()
            .pre_concat(Transform::from_translate(289.45, 405.65))
            .pre_concat(Transform::from_scale(0.9, 0.8));
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 654, bxf, Cxform::alpha_only(0.9), &bov);
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 655, Self::stage_xf(), Cxform::default(), &bov);
    }

    // -------------------------------------------------------------------------
    // Playing Screen — Authentic SWF Backgrounds, Sprites, Weapons, Powerups & HUD!
    // -------------------------------------------------------------------------
    fn draw_playing(&mut self, game: &GameState, assets: &Assets) {
        let base_xf = Self::stage_xf();
        let anim_f = (game.anim_time * 30.0) as usize;
        let low_grav = (game.level.gravity - 0.01).abs() < 0.001;

        // 1. Authentic extracted SWF level background JPEG
        if let Some(bg) = assets.backgrounds.get(&game.level.bg_id) {
            let bg_w = bg.width() as f32;
            let bg_h = bg.height() as f32;
            let (dx, dy) = if game.level.bg_id == 629 {
                (153.5, 1.55)
            } else if game.level.bg_id == 567 {
                (3.5, 143.0)
            } else if game.level.bg_id == 607 {
                (3.5, 0.0)
            } else {
                (3.5, 0.0)
            };
            self.draw_pixmap(bg, dx, dy, bg_w, bg_h);
        } else {
            self.fill_rect(0.0, 0.0, STAGE_W, 370.0, [215, 215, 222, 255]);
        }

        // Authentic SWF stone brick walls (`dzid` id=178) for raised floor / narrow arena / low ceiling
        let swf = self.swf.as_ref().unwrap();
        let wall_ov = DrawOverrides::default();
        if game.level.number == 7 {
            let xf = base_xf.pre_concat(Transform::from_translate(348.85, 447.1));
            swf.draw_character(&mut self.pixmap, assets, 178, xf, Cxform::default(), &wall_ov);
            let top_xf = base_xf.pre_concat(Transform::from_translate(348.85, -30.0));
            swf.draw_character(&mut self.pixmap, assets, 178, top_xf, Cxform::default(), &wall_ov);
        } else if game.level.number == 16 {
            let xf = base_xf.pre_concat(Transform::from_translate(349.85, 464.85));
            swf.draw_character(&mut self.pixmap, assets, 178, xf, Cxform::default(), &wall_ov);
        } else if game.level.number == 17 {
            let r_xf = base_xf
                .pre_concat(Transform::from_translate(863.5, 186.35))
                .pre_concat(Transform::from_scale(1.0, 1.15));
            let l_xf = base_xf
                .pre_concat(Transform::from_translate(-169.15, 186.35))
                .pre_concat(Transform::from_scale(1.0, 1.15));
            swf.draw_character(&mut self.pixmap, assets, 178, r_xf, Cxform::default(), &wall_ov);
            swf.draw_character(&mut self.pixmap, assets, 178, l_xf, Cxform::default(), &wall_ov);
            // Torch accents on Lv17 side walls (exact positions from SWF!)
            let t_ov = DrawOverrides { anim_frame: anim_f, ..DrawOverrides::default() };
            let t1 = base_xf.pre_concat(Transform::from_translate(82.65, 312.3)).pre_concat(Transform::from_scale(0.6, 0.6));
            let t2 = base_xf.pre_concat(Transform::from_translate(621.65, 312.3)).pre_concat(Transform::from_scale(0.6, 0.6));
            swf.draw_character(&mut self.pixmap, assets, 314, t1, Cxform::default(), &t_ov);
            swf.draw_character(&mut self.pixmap, assets, 314, t2, Cxform::default(), &t_ov);
        }

        // Matrix slow-mo green tint
        if game.matrix_active {
            self.fill_rect(0.0, 0.0, STAGE_W, game.level.floor_y, [20, 180, 50, 38]);
        }

        // 2. Authentic SWF Doors (`vrata` id=566, 20 frames) & Barriers (`barijera` id=582, 11 frames)
        for d in &game.dividers {
            if d.open_progress >= 1.0 {
                continue;
            }
            let (cid, y_pos) = match d.kind {
                DividerKind::Door => (566u16, 185.0f32),
                DividerKind::Barrier => (582u16, 180.95f32),
            };
            let fc = self.swf.as_ref().unwrap().sprite_frame_count(cid).max(1);
            let fidx = ((d.open_progress * (fc - 1) as f32).round() as usize).min(fc - 1);
            let mut dov = DrawOverrides::default();
            dov.sprite_frames.insert(cid, fidx);
            let xf = base_xf.pre_concat(Transform::from_translate(d.x, y_pos));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, cid, xf, Cxform::default(), &dov);
        }

        // 3. Authentic SWF Shots (`single` id=68, `hook` id=63, `laser` id=66, `mina` id=59)
        for shot in &game.shots {
            match shot.kind {
                WeaponKind::Single | WeaponKind::Hook => {
                    // Draw SWF braided harpoon sprite `68` (or `63` for hook) anchored at tip_y!
                    let cid = if shot.kind == WeaponKind::Hook { 63 } else { 68 };
                    let mut sov = DrawOverrides::default();
                    sov.sprite_frames
                        .insert(cid, if shot.stuck_to_ceiling { 1 } else { 0 });
                    // Shape 68/63 has its tip near y = -138.6 relative to its center (placed at ty=138.6 in parent)
                    let xf = base_xf.pre_concat(Transform::from_translate(shot.x, shot.tip_y + 138.6));
                    self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, cid, xf, Cxform::default(), &sov);
                }
                WeaponKind::Mine => {
                    let xf = base_xf.pre_concat(Transform::from_translate(shot.x, shot.tip_y + 85.4));
                    self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 59, xf, Cxform::default(), &wall_ov);
                }
                WeaponKind::Laser => {
                    let sy = (shot.laser_height / 44.0).clamp(0.5, 8.0);
                    let xf = base_xf
                        .pre_concat(Transform::from_translate(shot.x, shot.tip_y + 10.0))
                        .pre_concat(Transform::from_scale(1.0, sy));
                    self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 66, xf, Cxform::default(), &wall_ov);
                }
            }
        }

        // 4. Authentic SWF Deployed Ground Mines (`minastvar` id=198, 80 frames: 0..64 dig-in, 65..79 vanish)
        for m in &game.mines {
            let fidx = if m.removing {
                (65 + (m.remove_timer * 60.0) as usize).min(79)
            } else {
                ((m.age / 0.65) * 64.0).min(64.0) as usize
            };
            let mut mov = DrawOverrides::default();
            mov.sprite_frames.insert(198, fidx);
            let xf = base_xf.pre_concat(Transform::from_translate(m.x, m.y - 6.0));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 198, xf, Cxform::default(), &mov);
        }

        // 5. Authentic SWF Power-ups (`oruzje0`..`oruzje11`!)
        const POWERUP_IDS: [u16; 12] = [161, 158, 140, 156, 146, 134, 153, 130, 137, 151, 148, 143];
        for p in &game.powerups {
            let alpha = if p.age >= 4.0 {
                if ((p.age * 16.0) as i32) % 2 == 0 { 0.45 } else { 0.85 }
            } else {
                1.0
            };
            let cid = POWERUP_IDS[(p.kind as usize).min(11)];
            let mut pov = DrawOverrides::default();
            pov.sprite_frames.insert(147, 0); // 1-UP mini devil frame 0
            let xf = base_xf.pre_concat(Transform::from_translate(p.x, p.y));
            self.swf.as_ref().unwrap().draw_character(
                &mut self.pixmap,
                assets,
                cid,
                xf,
                Cxform::alpha_only(alpha),
                &pov,
            );
        }

        // 6. Authentic SWF Players (`stojim` id=52, `desnim` id=125, `ljevim` id=127, `smrtnik` id=217, `stit` id=170)
        for i in 0..2 {
            let p = &game.players[i];
            if !p.active {
                continue;
            }
            let cx = if i == 1 {
                Cxform::player2_tint()
            } else {
                Cxform::default()
            };
            let mut pov = DrawOverrides {
                hide_names: if low_grav { &[] } else { &["kaciga"] },
                hide_ids: if low_grav { &[] } else { &[51, 115, 213] },
                ..DrawOverrides::default()
            };
            let cid = match p.facing {
                Facing::Idle => 52,
                Facing::Right => {
                    let walk_f = ((p.walk_phase * 2.5) as usize) % 30;
                    pov.sprite_frames.insert(124, walk_f);
                    125
                }
                Facing::Left => {
                    let walk_f = ((p.walk_phase * 2.5) as usize) % 30;
                    pov.sprite_frames.insert(126, walk_f);
                    127
                }
                Facing::Dead => {
                    let df = ((2.0 - game.phase_timer).max(0.0) * 60.0) as usize;
                    pov.sprite_frames.insert(217, df.min(135));
                    217
                }
            };
            let xf = base_xf.pre_concat(Transform::from_translate(p.x, p.y));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, cid, xf, cx, &pov);

            // Authentic SWF Shield (`stit` id=170)
            if p.shield_active {
                let shield_alpha = if p.shield_breaking {
                    (1.0 - p.shield_fade_timer / 3.5).clamp(0.15, 1.0)
                } else {
                    1.0
                };
                let mut sov = DrawOverrides {
                    anim_frame: anim_f,
                    ..DrawOverrides::default()
                };
                sov.sprite_frames.insert(170, 6);
                self.swf.as_ref().unwrap().draw_character(
                    &mut self.pixmap,
                    assets,
                    170,
                    xf,
                    Cxform::alpha_only(shield_alpha),
                    &sov,
                );
            }
        }

        // Authentic SWF Mouse Reticle (`kontura` id=55)
        let any_mouse = (game.players[0].active && game.config.player1.mode == ControlMode::Mouse)
            || (game.players[1].active && game.config.player2.mode == ControlMode::Mouse);
        if any_mouse && game.mouse_y < 380.0 {
            let rx = game.mouse_x.clamp(game.player_min_x, game.player_max_x);
            let xf = base_xf.pre_concat(Transform::from_translate(rx, game.level.floor_y));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 55, xf, Cxform::default(), &wall_ov);
        }

        // 7. Authentic SWF Balls (102x102 transparent PNG sprites!)
        for b in &game.balls {
            let dia = BALL_SCALES[b.size_idx];
            let sprite = assets.ball(b.color);
            let r = dia * 0.5;
            self.draw_pixmap(sprite, b.x - r, b.y - r, dia, dia);
        }

        // 8. Authentic SWF Spiked Ceiling (`strop1` id=459)
        let strop_xf = base_xf.pre_concat(Transform::from_translate(353.05, game.ceiling_y));
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 459, strop_xf, Cxform::default(), &wall_ov);

        // 9. Pop particles & floating bonus labels
        for pt in &game.particles {
            let a = ((1.0 - pt.age / pt.max_age).clamp(0.0, 1.0) * 255.0) as u8;
            self.fill_circle(pt.x, pt.y, pt.radius, [pt.color[0], pt.color[1], pt.color[2], a]);
        }
        for ft in &game.float_texts {
            let a = ((1.0 - ft.age / ft.max_age).clamp(0.0, 1.0) * 255.0) as u8;
            self.draw_text_centered(&ft.text, ft.x, ft.y, 14.0, [ft.color[0], ft.color[1], ft.color[2], a], true);
        }

        // 10. Authentic SWF Bottom HUD (`cvrsto` id=472 + id=478 + timeleft 546 + lives 550 + dajkod 524)!
        self.draw_swf_hud(game, assets);

        // 11. Phase Overlays (using authentic SWF `gedredi` id=452 & `pauza` id=24!)
        match game.phase {
            PlayPhase::GetReady => {
                let xf = base_xf
                    .pre_concat(Transform::from_translate(350.0, 175.9))
                    .pre_concat(Transform::from_scale(0.75, 0.75));
                self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 452, xf, Cxform::default(), &wall_ov);
            }
            PlayPhase::Paused => {
                self.fill_rect(0.0, 0.0, STAGE_W, 370.0, [0, 0, 0, 110]);
                let xf = base_xf.pre_concat(Transform::from_translate(350.0, 185.0));
                self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 24, xf, Cxform::default(), &wall_ov);
                self.draw_text_centered(
                    "PRESS P, O OR ESC TO RESUME",
                    350.0,
                    258.0,
                    13.0,
                    [255, 240, 100, 255],
                    true,
                );
            }
            PlayPhase::LevelClear => {
                self.fill_rect(210.0, 134.0, 280.0, 74.0, [20, 24, 20, 220]);
                self.stroke_rect(210.0, 134.0, 280.0, 74.0, [245, 220, 50, 255], 2.5);
                self.draw_text_centered("LEVEL COMPLETE!", 350.0, 148.0, 24.0, [255, 240, 65, 255], true);
                self.draw_text_centered("TIME BONUS ADDED", 350.0, 180.0, 13.0, [245, 245, 225, 255], false);
            }
            PlayPhase::PlayerDied => {
                self.fill_rect(225.0, 142.0, 250.0, 58.0, [45, 12, 12, 220]);
                self.stroke_rect(225.0, 142.0, 250.0, 58.0, [245, 220, 55, 255], 2.5);
                self.draw_text_centered("OUCH!", 350.0, 156.0, 28.0, [255, 235, 65, 255], true);
            }
            PlayPhase::TimeOut => {
                self.fill_rect(215.0, 142.0, 270.0, 58.0, [45, 22, 10, 220]);
                self.stroke_rect(215.0, 142.0, 270.0, 58.0, [245, 220, 55, 255], 2.5);
                self.draw_text_centered("TIME IS UP!", 350.0, 156.0, 26.0, [255, 235, 65, 255], true);
            }
            PlayPhase::Victory => {
                self.fill_rect(140.0, 68.0, 420.0, 256.0, [165, 52, 38, 235]);
                self.stroke_rect(140.0, 68.0, 420.0, 256.0, [245, 225, 45, 255], 3.5);
                self.draw_text_centered("CONGRATULATIONS!", 350.0, 90.0, 30.0, [255, 240, 55, 255], true);
                self.draw_text_centered("YOU CONQUERED ALL 22 LEVELS!", 350.0, 136.0, 16.0, [255, 250, 225, 255], true);
                self.draw_text_centered(
                    &format!("P1 SCORE: {}", game.players[0].score),
                    350.0,
                    174.0,
                    18.0,
                    [255, 240, 140, 255],
                    true,
                );
                if game.two_player_session {
                    self.draw_text_centered(
                        &format!("P2 SCORE: {}", game.players[1].score),
                        350.0,
                        204.0,
                        18.0,
                        [180, 225, 255, 255],
                        true,
                    );
                }
                self.draw_button(
                    VICTORY_FINISH_BTN,
                    "FINISH & SAVE",
                    VICTORY_FINISH_BTN.contains(game.mouse_x, game.mouse_y),
                    true,
                );
            }
            PlayPhase::Active => {}
        }

        // Quit confirmation dialog
        if game.quit_confirm_open {
            self.fill_rect(0.0, 0.0, STAGE_W, STAGE_H, [0, 0, 0, 145]);
            self.fill_rect(195.0, 142.0, 310.0, 142.0, [165, 52, 38, 245]);
            self.stroke_rect(195.0, 142.0, 310.0, 142.0, [245, 225, 45, 255], 3.0);
            self.draw_text_centered("QUIT TO MENU?", 350.0, 166.0, 22.0, [255, 240, 60, 255], true);
            self.draw_button(QUIT_YES_BTN, "YES", QUIT_YES_BTN.contains(game.mouse_x, game.mouse_y), true);
            self.draw_button(QUIT_NO_BTN, "CANCEL", QUIT_NO_BTN.contains(game.mouse_x, game.mouse_y), false);
        }
    }

    fn draw_swf_hud(&mut self, game: &GameState, assets: &Assets) {
        let base_xf = Self::stage_xf();
        let mut hov = DrawOverrides::default();
        if HUD_QUIT_BTN.contains(game.mouse_x, game.mouse_y) {
            hov.button_states.insert(471, ButtonVisualState::Over);
        }

        // Authentic SWF bottom frame & border (`cvrsto` id=472 at (-1.25, -0.55) and `id=478` at (0,0))
        let hud_xf = base_xf.pre_concat(Transform::from_translate(-1.25, -0.55));
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 472, hud_xf, Cxform::default(), &hov);
        self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 478, base_xf, Cxform::default(), &hov);

        // Authentic SWF red time bar (`id=546` at (7.3, 383.9), sx = 6.868 * frac)
        let frac = (game.time_left / game.time_total.max(0.01)).clamp(0.0, 1.0);
        if frac > 0.002 {
            let txf = base_xf
                .pre_concat(Transform::from_translate(7.3, 383.9))
                .pre_concat(Transform::from_scale(6.868 * frac, 1.0));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 546, txf, Cxform::default(), &hov);
        }

        // Authentic SWF Player 1 & Player 2 life icons (`id=550`: frame 0=nema, frame 1=ima)
        for life in 0..9 {
            let p1_has = (game.brig_mode == 1 || game.brig_mode == 2) && (life as i32) < game.players[0].lives;
            let mut lov = DrawOverrides::default();
            lov.sprite_frames.insert(550, if p1_has { 1 } else { 0 });
            let xf1 = base_xf.pre_concat(Transform::from_translate(18.85 + (life as f32) * 23.2, 409.5));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 550, xf1, Cxform::default(), &lov);

            let p2_has = (game.brig_mode == 2 || game.brig_mode == 3) && (life as i32) < game.players[1].lives;
            lov.sprite_frames.insert(550, if p2_has { 1 } else { 0 });
            let xf2 = base_xf.pre_concat(Transform::from_translate(496.85 + (life as f32) * 23.2, 409.5));
            self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 550, xf2, Cxform::default(), &lov);
        }

        // Authentic SWF Level Code banner (`dajkod` id=524 at (388.85, 354.85))
        if game.level_num >= 1 && game.level_num <= 22 {
            let lbl = if game.two_player_session {
                format!("dfrat{}", game.level_num)
            } else {
                format!("frat{}", game.level_num)
            };
            if let Some(fidx) = self.swf.as_ref().unwrap().sprite_label_frame(524, &lbl) {
                let mut kov = DrawOverrides::default();
                kov.sprite_frames.insert(524, fidx);
                let kxf = base_xf.pre_concat(Transform::from_translate(388.85, 354.85));
                self.swf.as_ref().unwrap().draw_character(&mut self.pixmap, assets, 524, kxf, Cxform::default(), &kov);
            }
        }

        // Dynamic HUD numbers positioned cleanly inside the SWF grey score boxes & level pedestal:
        self.draw_text_centered(
            &format!("{}", game.players[0].score),
            174.0,
            426.0,
            18.0,
            [25, 25, 32, 255],
            true,
        );
        self.draw_text_centered(
            &format!("{}", game.level_num.min(22)),
            349.0,
            421.0,
            23.0,
            [30, 30, 38, 255],
            true,
        );
        self.draw_text_centered(
            &format!("{}", game.players[1].score),
            524.0,
            426.0,
            18.0,
            [25, 25, 32, 255],
            true,
        );
    }

    // -------------------------------------------------------------------------
    // Game Over Screen — Authentic SWF `gameover` Frame 288 + Local High Score Entry!
    // -------------------------------------------------------------------------
    fn draw_game_over(&mut self, game: &GameState, assets: &Assets) {
        let mut ov = DrawOverrides {
            anim_frame: (game.anim_time * 30.0) as usize,
            hide_ids: &[650, 649], // hide transition shutter & old PHP score form
            ..DrawOverrides::default()
        };
        if GAMEOVER_MENU_BTN.contains(game.mouse_x, game.mouse_y) {
            ov.button_states.insert(638, ButtonVisualState::Over);
        }

        self.swf.as_ref().unwrap().draw_root_frame(
            &mut self.pixmap,
            assets,
            "gameover",
            Self::stage_xf(),
            &ov,
        );

        // Scores in exact SWF EditText positions (`636` at 120.8, 228.7; `637` at 120.8, 285.15)
        self.draw_text(
            &format!("{}", game.players[0].score),
            124.0,
            232.0,
            18.0,
            [255, 240, 70, 255],
            true,
        );
        self.draw_text(
            &format!("{}", game.players[1].score),
            124.0,
            288.0,
            18.0,
            [255, 240, 70, 255],
            true,
        );

        // Right-side panel for local high-score entry (styled in SWF yellow/red!)
        self.fill_rect(310.0, 178.0, 340.0, 162.0, [215, 195, 22, 255]);
        self.stroke_rect(310.0, 178.0, 340.0, 162.0, [110, 95, 12, 255], 2.5);
        self.fill_rect(318.0, 186.0, 324.0, 146.0, [175, 55, 40, 240]);

        let (best_score, best_lvl) = game.best_session_score();
        self.draw_text_centered(
            &format!("GAME OVER  •  LEVEL {}", best_lvl),
            480.0,
            198.0,
            18.0,
            [255, 245, 65, 255],
            true,
        );

        if game.high_score_submitted {
            let msg = match game.high_score_rank {
                Some(r) => format!("HIGH SCORE SAVED! RANK #{}", r),
                None => "HIGH SCORE SAVED!".into(),
            };
            self.draw_text_centered(&msg, 480.0, 254.0, 16.0, [255, 255, 180, 255], true);
        } else if game.config.qualifies_high_score(best_score) {
            self.draw_text_centered("NEW HIGH SCORE! ENTER NAME:", 480.0, 242.0, 13.0, [255, 245, 200, 255], true);
            self.fill_rect(334.0, 286.0, 178.0, 34.0, [30, 18, 18, 255]);
            self.stroke_rect(334.0, 286.0, 178.0, 34.0, [255, 230, 60, 255], 1.8);
            let cursor = if ((game.anim_time * 2.5) as i32) % 2 == 0 { "_" } else { "" };
            let txt = format!("{}{}", game.high_score_name, cursor);
            self.draw_text(&txt, 344.0, 294.0, 17.0, [255, 245, 90, 255], true);
            self.draw_button(
                GAMEOVER_SAVE_BTN,
                "SAVE",
                GAMEOVER_SAVE_BTN.contains(game.mouse_x, game.mouse_y),
                true,
            );
        } else {
            self.draw_text_centered("BETTER LUCK NEXT TIME!", 480.0, 258.0, 16.0, [255, 245, 210, 255], false);
        }

        self.draw_button(
            GAMEOVER_RETRY_BTN,
            "PLAY AGAIN",
            GAMEOVER_RETRY_BTN.contains(game.mouse_x, game.mouse_y),
            true,
        );
    }

    // -------------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------------
    fn draw_pixmap(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
        let sx = (w / src.width() as f32) * RENDER_SCALE;
        let sy = (h / src.height() as f32) * RENDER_SCALE;
        let tx = x * RENDER_SCALE;
        let ty = y * RENDER_SCALE;
        let paint = PixmapPaint {
            opacity: 1.0,
            blend_mode: tiny_skia::BlendMode::SourceOver,
            quality: FilterQuality::Bilinear,
        };
        let xf = Transform::from_scale(sx, sy).post_translate(tx, ty);
        self.pixmap.draw_pixmap(0, 0, src.as_ref(), &paint, xf, None);
    }

    fn draw_button(&mut self, r: UiRect, label: &str, hovered: bool, primary: bool) {
        let fill = if hovered {
            if primary { [235, 78, 45, 255] } else { [95, 95, 108, 255] }
        } else if primary {
            [195, 58, 42, 255]
        } else {
            [62, 62, 72, 255]
        };
        let border = [245, 225, 45, 255];
        self.fill_rect(r.x, r.y, r.w, r.h, fill);
        self.stroke_rect(r.x, r.y, r.w, r.h, border, if hovered { 2.4 } else { 1.6 });
        let font_sz = if r.h < 32.0 { 13.0 } else { 15.0 };
        self.draw_text_centered(
            label,
            r.x + r.w * 0.5,
            r.y + (r.h - font_sz) * 0.45,
            font_sz,
            [255, 245, 70, 255],
            true,
        );
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if let Some(rect) = Rect::from_xywh(
            x * RENDER_SCALE,
            y * RENDER_SCALE,
            w * RENDER_SCALE,
            h * RENDER_SCALE,
        ) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
            self.pixmap.fill_rect(rect, &paint, Transform::identity(), None);
        }
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4], width: f32) {
        if let Some(rect) = Rect::from_xywh(
            x * RENDER_SCALE,
            y * RENDER_SCALE,
            w * RENDER_SCALE,
            h * RENDER_SCALE,
        ) {
            let path = PathBuilder::from_rect(rect);
            let mut paint = Paint::default();
            paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
            paint.anti_alias = true;
            let stroke = Stroke { width: width * RENDER_SCALE, ..Stroke::default() };
            self.pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
        if let Some(path) = PathBuilder::from_circle(cx * RENDER_SCALE, cy * RENDER_SCALE, r * RENDER_SCALE) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
            paint.anti_alias = true;
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, rgba: [u8; 4], bold: bool) {
        let font = if bold {
            self.font_bold.as_ref().or(self.font.as_ref())
        } else {
            self.font.as_ref().or(self.font_bold.as_ref())
        };
        let Some(font) = font else { return };
        let px_scale = PxScale::from(size * RENDER_SCALE);
        let scaled = font.as_scaled(px_scale);

        let mut caret_x = x * RENDER_SCALE;
        let baseline_y = y * RENDER_SCALE + scaled.ascent();
        let buf_w = self.pixmap.width() as i32;
        let buf_h = self.pixmap.height() as i32;
        let data = self.pixmap.data_mut();

        let mut prev_id = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(pid) = prev_id {
                caret_x += scaled.kern(pid, gid);
            }
            prev_id = Some(gid);
            let glyph = gid.with_scale_and_position(px_scale, ab_glyph::point(caret_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let ox = bounds.min.x.floor() as i32;
                let oy = bounds.min.y.floor() as i32;
                outlined.draw(|gx, gy, cov| {
                    let px = ox + gx as i32;
                    let py = oy + gy as i32;
                    if px < 0 || py < 0 || px >= buf_w || py >= buf_h {
                        return;
                    }
                    let a = (cov * (rgba[3] as f32 / 255.0)).clamp(0.0, 1.0);
                    if a <= 0.002 {
                        return;
                    }
                    let idx = ((py as usize) * (buf_w as usize) + (px as usize)) * 4;
                    let inv = 1.0 - a;
                    let sr = rgba[0] as f32 * a;
                    let sg = rgba[1] as f32 * a;
                    let sb = rgba[2] as f32 * a;
                    let sa = 255.0 * a;
                    data[idx] = (sr + data[idx] as f32 * inv).min(255.0) as u8;
                    data[idx + 1] = (sg + data[idx + 1] as f32 * inv).min(255.0) as u8;
                    data[idx + 2] = (sb + data[idx + 2] as f32 * inv).min(255.0) as u8;
                    data[idx + 3] = (sa + data[idx + 3] as f32 * inv).min(255.0) as u8;
                });
            }
            caret_x += scaled.h_advance(gid);
        }
    }

    fn measure_text(&self, text: &str, size: f32, bold: bool) -> f32 {
        let font = if bold {
            self.font_bold.as_ref().or(self.font.as_ref())
        } else {
            self.font.as_ref().or(self.font_bold.as_ref())
        };
        let Some(font) = font else { return 0.0 };
        let scaled = font.as_scaled(PxScale::from(size * RENDER_SCALE));
        let mut w = 0.0f32;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            prev = Some(gid);
            w += scaled.h_advance(gid);
        }
        w / RENDER_SCALE
    }

    fn draw_text_centered(&mut self, text: &str, cx: f32, y: f32, size: f32, rgba: [u8; 4], bold: bool) {
        let w = self.measure_text(text, size, bold);
        self.draw_text(text, cx - w * 0.5, y, size, rgba, bold);
    }
}

fn load_system_font(paths: &[&str]) -> Option<FontVec> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            if let Ok(f) = FontVec::try_from_vec(bytes) {
                return Some(f);
            }
        }
    }
    None
}
