mod assets;
mod audio;
mod config;
mod game;
mod gpu;
mod levels;
mod render;
mod swf_import;
mod swf_render;

use assets::Assets;
use audio::AudioEngine;
use config::{keycode_to_name, AppConfig, ControlMode};
use game::{DevilMood, GameState, PlayPhase, RebindTarget, Screen, STAGE_H, STAGE_W};
use gpu::MetalPresenter;
use render::{
    Renderer, CODE_BACK, CODE_SUBMIT, CTRL_BACK, CTRL_BIND_FIRE, CTRL_BIND_LEFT, CTRL_BIND_RIGHT,
    CTRL_MODE_KB, CTRL_MODE_MOUSE, CTRL_TAB_P1, CTRL_TAB_P2, CTRL_VOL_BAR, GAMEOVER_MENU_BTN,
    GAMEOVER_RETRY_BTN, GAMEOVER_SAVE_BTN, HS_BACK, HUD_QUIT_BTN, QUIT_NO_BTN, QUIT_YES_BTN,
    SETUP_PICK_BTN, VICTORY_FINISH_BTN, WELCOME_BTNS,
};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

struct App {
    window: Option<Arc<Window>>,
    presenter: Option<MetalPresenter>,
    modifiers: ModifiersState,
    assets: Option<Assets>,
    audio: AudioEngine,
    game: GameState,
    renderer: Renderer,
    last_frame: Instant,
    accumulator: f32,
}

impl App {
    fn new() -> Self {
        let cfg = AppConfig::load();
        let mut audio = AudioEngine::new(cfg.volume, cfg.sound_enabled);
        let mut renderer = Renderer::new();
        let mut assets = None;
        let mut initial_screen = Screen::Setup;
        let mut level_codes = swf_import::LevelCodes::default();

        let cache = swf_import::cache_dir();
        if swf_import::is_cache_ready(&cache) {
            if let (Ok(loaded_assets), Ok(())) = (
                Assets::load_from_cache(&cache),
                renderer.load_swf_cache(&cache),
            ) {
                audio.load_from_cache(&cache);
                level_codes = swf_import::load_level_codes(&cache);
                assets = Some(loaded_assets);
                initial_screen = Screen::Welcome;
            }
        }

        let mut game = GameState::new(cfg, initial_screen);
        game.level_codes = level_codes;

        Self {
            window: None,
            presenter: None,
            modifiers: ModifiersState::empty(),
            assets,
            audio,
            game,
            renderer,
            last_frame: Instant::now(),
            accumulator: 0.0,
        }
    }

    fn import_swf_from_path(&mut self, swf_path: &Path) {
        self.game.setup_error = None;
        self.game.setup_drag_hover = false;
        self.game.setup_status = Some("Importing SWF assets...".into());
        self.renderer.render(&self.game, self.assets.as_ref());
        self.present();

        let cache = swf_import::cache_dir();
        match swf_import::import_swf(swf_path, &cache) {
            Ok(()) => match (
                Assets::load_from_cache(&cache),
                self.renderer.load_swf_cache(&cache),
            ) {
                (Ok(loaded_assets), Ok(())) => {
                    self.audio.load_from_cache(&cache);
                    self.game.level_codes = swf_import::load_level_codes(&cache);
                    self.assets = Some(loaded_assets);
                    self.game.setup_status = None;
                    self.game.setup_error = None;
                    // Replace the placeholder icon with the authentic SWF icon (Dock + Finder .app bundle!)
                    swf_import::apply_extracted_app_icon(&cache.join("app_icon.png"));
                    self.audio.play("bong");
                    self.game.screen = Screen::Welcome;
                }
                (Err(e), _) | (_, Err(e)) => {
                    self.game.setup_status = None;
                    self.game.setup_error = Some(format!("Cache load error: {}", e));
                }
            },
            Err(e) => {
                self.game.setup_status = None;
                self.game.setup_error = Some(e);
            }
        }
    }

    fn toggle_fullscreen(&self) {
        if let Some(win) = self.window.as_ref() {
            if win.fullscreen().is_some() {
                win.set_fullscreen(None);
            } else {
                // Uses native macOS full-screen Space (triggers Apple Silicon Game Mode!)
                win.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
    }

    fn window_to_stage(&self, px: f64, py: f64) -> (f32, f32) {
        let Some(win) = self.window.as_ref() else {
            return (0.0, 0.0);
        };
        let sz = win.inner_size();
        let ww = sz.width.max(1) as f32;
        let wh = sz.height.max(1) as f32;
        let (dx, dy, dw, dh) = aspect_fit_rect(ww, wh);
        let sx = ((px as f32 - dx) / dw) * STAGE_W;
        let sy = ((py as f32 - dy) / dh) * STAGE_H;
        (sx, sy)
    }

    fn handle_mouse_move(&mut self, sx: f32, sy: f32) {
        self.game.mouse_x = sx;
        self.game.mouse_y = sy;

        if self.game.screen == Screen::Welcome {
            let prev = self.game.menu_hover;
            self.game.menu_hover = WELCOME_BTNS.iter().position(|r| r.contains(sx, sy));
            self.game.devil_mood = match self.game.menu_hover {
                Some(0) => DevilMood::OnePlayer,
                Some(1) => DevilMood::TwoPlayer,
                Some(2) => DevilMood::LevelCode,
                Some(3) => DevilMood::Controls,
                _ => DevilMood::Idle,
            };
            if prev != self.game.menu_hover {
                match self.game.menu_hover {
                    Some(0) => self.audio.play("puni1"),
                    Some(1) => self.audio.play("puni2"),
                    Some(2) => self.audio.play("pop_roof"),
                    Some(3) => self.audio.play("swoosh"),
                    Some(4) => self.audio.play("option"),
                    _ => {}
                }
            }
        } else if self.game.screen == Screen::Controls && self.game.dragging_volume {
            self.update_volume_from_x(sx);
        }
    }

    fn update_volume_from_x(&mut self, sx: f32) {
        let frac = ((sx - CTRL_VOL_BAR.x) / CTRL_VOL_BAR.w).clamp(0.0, 1.0);
        self.game.config.volume = (frac * 100.0).round();
        self.audio
            .set_volume(self.game.config.volume, self.game.config.sound_enabled);
    }

    fn handle_left_click(&mut self, sx: f32, sy: f32, _event_loop: &ActiveEventLoop) {
        match self.game.screen {
            Screen::Setup => {
                if SETUP_PICK_BTN.contains(sx, sy) {
                    if let Some(path) = swf_import::pick_swf_dialog() {
                        self.import_swf_from_path(&path);
                    }
                }
            }
            Screen::Welcome => {
                if WELCOME_BTNS[0].contains(sx, sy) {
                    self.audio.play("option");
                    self.game.start_new_game(false, 1, &self.audio);
                } else if WELCOME_BTNS[1].contains(sx, sy) {
                    self.audio.play("option");
                    self.game.start_new_game(true, 1, &self.audio);
                } else if WELCOME_BTNS[2].contains(sx, sy) {
                    self.audio.play("option");
                    self.game.code_input.clear();
                    self.game.code_error = None;
                    self.game.screen = Screen::LevelCode;
                } else if WELCOME_BTNS[3].contains(sx, sy) {
                    self.audio.play("option");
                    self.audio.play("slide1");
                    self.game.rebinding = None;
                    self.game.screen = Screen::Controls;
                } else if WELCOME_BTNS[4].contains(sx, sy) {
                    self.audio.play("option");
                    self.game.screen = Screen::HighScores;
                }
            }
            Screen::Controls => {
                if CTRL_TAB_P1.contains(sx, sy) {
                    self.game.controls_player_tab = 1;
                    self.game.rebinding = None;
                    self.audio.play("option");
                } else if CTRL_TAB_P2.contains(sx, sy) {
                    self.game.controls_player_tab = 2;
                    self.game.rebinding = None;
                    self.audio.play("option");
                } else if CTRL_MODE_KB.contains(sx, sy) {
                    self.set_control_mode(ControlMode::Keyboard);
                    self.audio.play("option");
                } else if CTRL_MODE_MOUSE.contains(sx, sy) {
                    // Only one player can use mouse at a time (matches original SWF)
                    let other_uses_mouse = if self.game.controls_player_tab == 1 {
                        self.game.config.player2.mode == ControlMode::Mouse
                    } else {
                        self.game.config.player1.mode == ControlMode::Mouse
                    };
                    if !other_uses_mouse {
                        self.set_control_mode(ControlMode::Mouse);
                        self.audio.play("option");
                    } else {
                        self.audio.play("death");
                    }
                } else if CTRL_BIND_LEFT.contains(sx, sy) {
                    self.begin_rebind(RebindTarget::Left);
                } else if CTRL_BIND_RIGHT.contains(sx, sy) {
                    self.begin_rebind(RebindTarget::Right);
                } else if CTRL_BIND_FIRE.contains(sx, sy) {
                    self.begin_rebind(RebindTarget::Fire);
                } else if CTRL_VOL_BAR.contains(sx, sy) {
                    self.game.dragging_volume = true;
                    self.update_volume_from_x(sx);
                } else if CTRL_BACK.contains(sx, sy) {
                    self.game.rebinding = None;
                    self.game.config.save();
                    self.audio.play("option");
                    self.game.screen = Screen::Welcome;
                }
            }
            Screen::LevelCode => {
                if CODE_SUBMIT.contains(sx, sy) {
                    self.game.submit_level_code(&self.audio);
                } else if CODE_BACK.contains(sx, sy) {
                    self.audio.play("option");
                    self.game.screen = Screen::Welcome;
                }
            }
            Screen::HighScores => {
                if HS_BACK.contains(sx, sy) {
                    self.audio.play("option");
                    self.game.screen = Screen::Welcome;
                }
            }
            Screen::Playing => {
                if self.game.quit_confirm_open {
                    if QUIT_YES_BTN.contains(sx, sy) {
                        self.game.quit_confirm_open = false;
                        self.audio.stop_all();
                        self.audio.play("option");
                        self.game.screen = Screen::Welcome;
                    } else if QUIT_NO_BTN.contains(sx, sy) {
                        self.game.quit_confirm_open = false;
                        self.audio.play("option");
                    }
                } else if self.game.phase == PlayPhase::Victory && VICTORY_FINISH_BTN.contains(sx, sy) {
                    self.game.enter_game_over(&self.audio);
                } else if HUD_QUIT_BTN.contains(sx, sy) {
                    self.game.quit_confirm_open = true;
                    self.audio.play("option");
                }
            }
            Screen::GameOver => {
                if !self.game.high_score_submitted && GAMEOVER_SAVE_BTN.contains(sx, sy) {
                    self.save_high_score();
                } else if GAMEOVER_RETRY_BTN.contains(sx, sy) {
                    self.audio.play("option");
                    let two_p = self.game.two_player_session;
                    self.game.start_new_game(two_p, 1, &self.audio);
                } else if GAMEOVER_MENU_BTN.contains(sx, sy) {
                    self.audio.play("option");
                    self.game.screen = Screen::Welcome;
                }
            }
        }
    }

    fn set_control_mode(&mut self, mode: ControlMode) {
        if self.game.controls_player_tab == 1 {
            self.game.config.player1.mode = mode;
        } else {
            self.game.config.player2.mode = mode;
        }
        self.game.rebinding = None;
        self.game.config.save();
    }

    fn begin_rebind(&mut self, target: RebindTarget) {
        let mode = if self.game.controls_player_tab == 1 {
            self.game.config.player1.mode
        } else {
            self.game.config.player2.mode
        };
        if mode == ControlMode::Keyboard {
            self.game.rebinding = Some(target);
            self.audio.play("option");
        }
    }

    fn save_high_score(&mut self) {
        let (score, lvl) = self.game.best_session_score();
        if self.game.config.qualifies_high_score(score) {
            let name = self.game.high_score_name.clone();
            let rank = self
                .game
                .config
                .add_high_score(name, score, lvl, self.game.two_player_session);
            self.game.high_score_submitted = true;
            self.game.high_score_rank = Some(rank);
            self.audio.play("bong");
        }
    }

    fn handle_key(&mut self, event: KeyEvent) {
        let pressed = event.state == ElementState::Pressed;
        if let PhysicalKey::Code(code) = event.physical_key {
            if pressed {
                self.game.keys_down.insert(code);
            } else {
                self.game.keys_down.remove(&code);
            }

            if !pressed {
                return;
            }

            // Native macOS full-screen toggle: Ctrl+Cmd+F (⌃⌘F) or F11
            let is_ctrl_cmd_f = code == KeyCode::KeyF
                && self.modifiers.control_key()
                && self.modifiers.super_key();
            if is_ctrl_cmd_f || code == KeyCode::F11 {
                self.toggle_fullscreen();
                return;
            }

            // Rebinding in Controls menu
            if self.game.screen == Screen::Controls {
                if let Some(target) = self.game.rebinding.take() {
                    if code != KeyCode::Escape {
                        let name = keycode_to_name(code);
                        let p = if self.game.controls_player_tab == 1 {
                            &mut self.game.config.player1
                        } else {
                            &mut self.game.config.player2
                        };
                        match target {
                            RebindTarget::Left => p.left = name,
                            RebindTarget::Right => p.right = name,
                            RebindTarget::Fire => p.fire = name,
                        }
                        self.game.config.save();
                        self.audio.play("pop1");
                    }
                    return;
                } else if code == KeyCode::Escape {
                    self.game.config.save();
                    self.game.screen = Screen::Welcome;
                    return;
                }
            }

            // Global screen shortcuts
            match self.game.screen {
                Screen::Setup => {
                    if code == KeyCode::Enter || code == KeyCode::Space {
                        if let Some(path) = swf_import::pick_swf_dialog() {
                            self.import_swf_from_path(&path);
                        }
                    }
                }
                Screen::Welcome => {
                    if code == KeyCode::Enter || code == KeyCode::Space {
                        self.audio.play("option");
                        self.game.start_new_game(false, 1, &self.audio);
                    }
                }
                Screen::HighScores => {
                    if code == KeyCode::Escape || code == KeyCode::Enter {
                        self.game.screen = Screen::Welcome;
                    }
                }
                Screen::LevelCode => {
                    if code == KeyCode::Escape {
                        self.game.screen = Screen::Welcome;
                    } else if code == KeyCode::Enter {
                        self.game.submit_level_code(&self.audio);
                    } else if code == KeyCode::Backspace {
                        self.game.code_input.pop();
                    } else if let Key::Character(ref s) = event.logical_key {
                        for ch in s.chars() {
                            if !ch.is_control() && self.game.code_input.len() < 8 {
                                self.game.code_input.push(ch);
                            }
                        }
                    }
                }
                Screen::GameOver => {
                    let (best, _) = self.game.best_session_score();
                    let entering = !self.game.high_score_submitted && self.game.config.qualifies_high_score(best);
                    if entering {
                        if code == KeyCode::Enter {
                            self.save_high_score();
                        } else if code == KeyCode::Backspace {
                            self.game.high_score_name.pop();
                        } else if let Key::Character(ref s) = event.logical_key {
                            for ch in s.chars() {
                                if !ch.is_control() && self.game.high_score_name.len() < 12 {
                                    self.game.high_score_name.push(ch.to_ascii_uppercase());
                                }
                            }
                        }
                    } else if code == KeyCode::Enter {
                        let two_p = self.game.two_player_session;
                        self.game.start_new_game(two_p, 1, &self.audio);
                    } else if code == KeyCode::Escape {
                        self.game.screen = Screen::Welcome;
                    }
                }
                Screen::Playing => {
                    if code == KeyCode::Escape {
                        if self.game.quit_confirm_open {
                            self.game.quit_confirm_open = false;
                        } else if self.game.phase == PlayPhase::Paused {
                            self.game.phase = PlayPhase::Active;
                        } else if self.game.phase == PlayPhase::Active {
                            self.game.phase = PlayPhase::Paused;
                        }
                    } else if code == KeyCode::KeyP {
                        if self.game.phase == PlayPhase::Active {
                            self.game.phase = PlayPhase::Paused;
                        } else if self.game.phase == PlayPhase::Paused {
                            self.game.phase = PlayPhase::Active;
                        }
                    } else if code == KeyCode::KeyO && self.game.phase == PlayPhase::Paused {
                        self.game.phase = PlayPhase::Active;
                    } else if matches!(event.logical_key, Key::Named(NamedKey::Enter))
                        && self.game.phase == PlayPhase::Victory
                    {
                        self.game.enter_game_over(&self.audio);
                    }
                }
                Screen::Controls => {}
            }
        }
    }

    fn present(&mut self) {
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.present(&self.renderer.pixmap);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Bubble Struggle")
            .with_inner_size(LogicalSize::new(980.0, 630.0))
            .with_min_inner_size(LogicalSize::new(700.0, 450.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("Create macOS window"));
        let presenter = MetalPresenter::new(Arc::clone(&window));
        self.window = Some(window);
        self.presenter = Some(presenter);
        self.last_frame = Instant::now();
        // If user already imported their SWF previously, apply the extracted SWF icon to Dock immediately!
        let icon_path = swf_import::cache_dir().join("app_icon.png");
        if icon_path.is_file() {
            swf_import::apply_extracted_app_icon(&icon_path);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                self.game.config.save();
                event_loop.exit();
            }
            WindowEvent::HoveredFile(_) => {
                if self.game.screen == Screen::Setup {
                    self.game.setup_drag_hover = true;
                }
            }
            WindowEvent::HoveredFileCancelled => {
                self.game.setup_drag_hover = false;
            }
            WindowEvent::DroppedFile(path) => {
                if self.game.screen == Screen::Setup || self.assets.is_none() {
                    self.import_swf_from_path(&path);
                }
            }
            WindowEvent::Resized(new_size) => {
                if let Some(presenter) = self.presenter.as_mut() {
                    presenter.resize(new_size.width, new_size.height);
                }
            }
            WindowEvent::ModifiersChanged(new_mods) => {
                self.modifiers = new_mods.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (sx, sy) = self.window_to_stage(position.x, position.y);
                self.handle_mouse_move(sx, sy);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.game.mouse_down = state == ElementState::Pressed;
                if state == ElementState::Pressed {
                    let sx = self.game.mouse_x;
                    let sy = self.game.mouse_y;
                    self.handle_left_click(sx, sy, event_loop);
                } else if self.game.dragging_volume {
                    self.game.dragging_volume = false;
                    self.game.config.save();
                    self.audio.play("pop1");
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_key(event);
            }
            WindowEvent::RedrawRequested => {
                // Fixed 100 Hz simulation timestep matching original SWF's 100 FPS
                let now = Instant::now();
                let elapsed = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                self.accumulator += elapsed;
                const FIXED_DT: f32 = 0.01;
                while self.accumulator >= FIXED_DT {
                    self.game.tick(FIXED_DT, &self.audio);
                    self.accumulator -= FIXED_DT;
                }
                self.renderer.render(&self.game, self.assets.as_ref());
                self.present();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(win) = self.window.as_ref() {
            win.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(8),
        ));
    }
}

fn aspect_fit_rect(ww: f32, wh: f32) -> (f32, f32, f32, f32) {
    let target = STAGE_W / STAGE_H;
    let cur = ww / wh.max(1.0);
    if cur > target {
        let dh = wh;
        let dw = dh * target;
        ((ww - dw) * 0.5, 0.0, dw, dh)
    } else {
        let dw = ww;
        let dh = dw / target;
        (0.0, (wh - dh) * 0.5, dw, dh)
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("Create winit EventLoop");
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Run Bubble Struggle");
}
