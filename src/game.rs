use crate::audio::AudioEngine;
use crate::config::{name_matches_keycode, AppConfig, ControlMode};
use crate::levels::{get_level, DividerKind, LevelDef, BALL_SCALES};
use crate::swf_import::LevelCodes;
use std::collections::HashSet;
use winit::keyboard::KeyCode;

pub const STAGE_W: f32 = 700.0;
pub const STAGE_H: f32 = 450.0;
pub const PLAYER_W: f32 = 30.0;
pub const PLAYER_H: f32 = 42.0;
pub const PLAYER_SPEED: f32 = 120.0;
pub const SPIKE_BOTTOM_OFFSET: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Setup,
    Welcome,
    Controls,
    LevelCode,
    HighScores,
    Playing,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayPhase {
    GetReady,
    Active,
    Paused,
    LevelClear,
    PlayerDied,
    TimeOut,
    Victory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponKind {
    Single, // pucanjvrsta[0]
    Hook,   // pucanjvrsta[1]
    Mine,   // pucanjvrsta[2]
    Laser,  // pucanjvrsta[3]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Idle,
    Left,
    Right,
    Dead,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub lives: i32,
    pub score: u32,
    pub reached_level: u8,
    pub weapon: WeaponKind,
    pub facing: Facing,
    pub walk_phase: f32,
    pub shield_active: bool,
    pub shield_breaking: bool,
    pub shield_fade_timer: f32, // counts up to 3.5s
    pub shot_recoil_timer: f32, // 0.1s movement lock on shot
    pub shot_cooldown: f32,
    pub mine_ready: bool,
    pub mine_pickup_lock: f32,
    pub fire_held_prev: bool,
    pub rose_done: bool,
}

impl Player {
    pub fn new(active: bool, lives: i32) -> Self {
        Self {
            active,
            x: 350.0,
            y: 347.05,
            lives,
            score: 0,
            reached_level: 1,
            weapon: WeaponKind::Single,
            facing: Facing::Idle,
            walk_phase: 0.0,
            shield_active: false,
            shield_breaking: false,
            shield_fade_timer: 0.0,
            shot_recoil_timer: 0.0,
            shot_cooldown: 0.0,
            mine_ready: false,
            mine_pickup_lock: 0.0,
            fire_held_prev: false,
            rose_done: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub owner: u8, // 1 or 2
    pub kind: WeaponKind,
    pub x: f32,
    pub base_y: f32,
    pub tip_y: f32,
    pub stuck_to_ceiling: bool,
    pub stuck_time: f32,
    pub laser_accel: f32,
    pub laser_height: f32,
}

#[derive(Debug, Clone)]
pub struct GroundMine {
    pub owner: u8,
    pub x: f32,
    pub y: f32,
    pub age: f32, // armed at >= 0.65s, pickable at >= 1.5s
    pub removing: bool,
    pub remove_timer: f32,
}

#[derive(Debug, Clone)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub dir_x: f32, // -1 moves RIGHT, +1 moves LEFT, 0 vertical
    pub vy: f32,
    pub size_idx: usize, // 0..=5
    pub room: usize,
    pub color: u8, // 1..=6
    pub crazy: bool,
    pub room_lock_timer: Option<f32>, // Lv21 'ljrb' — switches to room 0 after 1.5s
}

#[derive(Debug, Clone)]
pub struct PowerUp {
    pub kind: u8, // 0..=11 (oruzje0..oruzje11)
    pub x: f32,
    pub y: f32,
    pub age: f32, // fades at 4.0s, disappears at 4.5s
}

#[derive(Debug, Clone)]
pub struct DividerState {
    pub index: usize,
    pub kind: DividerKind,
    pub x: f32,
    pub creeping: bool,
    pub open_progress: f32, // 0.0 closed .. 1.0 open/shattered
    pub opening: bool,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub color: [u8; 4],
    pub age: f32,
    pub max_age: f32,
}

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: [u8; 4],
    pub age: f32,
    pub max_age: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevilMood {
    Idle,
    OnePlayer,
    TwoPlayer,
    Controls,
    LevelCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebindTarget {
    Left,
    Right,
    Fire,
}

pub struct GameState {
    pub screen: Screen,
    pub config: AppConfig,
    pub level_codes: LevelCodes,

    // First-launch SWF Setup screen state
    pub setup_error: Option<String>,
    pub setup_drag_hover: bool,
    pub setup_status: Option<String>,

    // Welcome menu state
    pub menu_hover: Option<usize>,
    pub devil_mood: DevilMood,
    pub title_ball_y: f32,
    pub title_ball_vy: f32,

    // Controls menu state
    pub controls_player_tab: u8, // 1 or 2
    pub rebinding: Option<RebindTarget>,
    pub dragging_volume: bool,

    // Level code screen state
    pub code_input: String,
    pub code_error: Option<String>,

    // Game over / High score entry state
    pub high_score_name: String,
    pub high_score_submitted: bool,
    pub high_score_rank: Option<usize>,

    // Active play state
    pub two_player_session: bool,
    pub brig_mode: u8, // 1 = P1 only, 2 = both, 3 = P2 only (matching SWF _root.brigraca)
    pub phase: PlayPhase,
    pub phase_timer: f32,
    pub quit_confirm_open: bool,

    pub level_num: u8,
    pub level: LevelDef,
    pub rooms: Vec<(f32, f32)>,
    pub player_min_x: f32,
    pub player_max_x: f32,
    pub dividers: Vec<DividerState>,
    pub vrat_count: usize,
    pub bar_count: usize,
    pub ceiling_y: f32,

    pub time_total: f32,
    pub time_left: f32,
    pub level_clear_bonus_remaining: i32,

    pub speed_x: f32,
    pub speed_y: f32,
    pub matrix_active: bool,
    pub matrix_timer: f32,

    // Lv21 survival wave spawner state
    pub lv21_timeout: f32,
    pub lv21_chaos: i32,
    pub lv21_timers: [f32; 4],

    pub players: [Player; 2],
    pub shots: Vec<Shot>,
    pub mines: Vec<GroundMine>,
    pub balls: Vec<Ball>,
    pub powerups: Vec<PowerUp>,
    pub particles: Vec<Particle>,
    pub float_texts: Vec<FloatingText>,

    // Input state
    pub keys_down: HashSet<KeyCode>,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub mouse_down: bool,
    pub anim_time: f32,
}

impl GameState {
    pub fn new(config: AppConfig, initial_screen: Screen) -> Self {
        let level = get_level(1);
        Self {
            screen: initial_screen,
            config,
            level_codes: LevelCodes::default(),
            setup_error: None,
            setup_drag_hover: false,
            setup_status: None,
            menu_hover: None,
            devil_mood: DevilMood::Idle,
            title_ball_y: 60.0,
            title_ball_vy: 0.0,
            controls_player_tab: 1,
            rebinding: None,
            dragging_volume: false,
            code_input: String::new(),
            code_error: None,
            high_score_name: String::new(),
            high_score_submitted: false,
            high_score_rank: None,
            two_player_session: false,
            brig_mode: 1,
            phase: PlayPhase::GetReady,
            phase_timer: 0.0,
            quit_confirm_open: false,
            level_num: 1,
            level,
            rooms: vec![(7.3, 694.1)],
            player_min_x: 7.3 + PLAYER_W / 2.0,
            player_max_x: 694.1 - PLAYER_W / 2.0,
            dividers: Vec::new(),
            vrat_count: 0,
            bar_count: 0,
            ceiling_y: -12.85,
            time_total: 40.0,
            time_left: 40.0,
            level_clear_bonus_remaining: 0,
            speed_x: 70.0,
            speed_y: 85.0,
            matrix_active: false,
            matrix_timer: 0.0,
            lv21_timeout: 12.0,
            lv21_chaos: 0,
            lv21_timers: [0.0; 4],
            players: [Player::new(true, 5), Player::new(false, 0)],
            shots: Vec::new(),
            mines: Vec::new(),
            balls: Vec::new(),
            powerups: Vec::new(),
            particles: Vec::new(),
            float_texts: Vec::new(),
            keys_down: HashSet::new(),
            mouse_x: 350.0,
            mouse_y: 225.0,
            mouse_down: false,
            anim_time: 0.0,
        }
    }

    pub fn start_new_game(&mut self, two_player: bool, start_level: u8, audio: &AudioEngine) {
        self.two_player_session = two_player;
        self.brig_mode = if two_player { 2 } else { 1 };
        self.players = [
            Player::new(true, 5),
            Player::new(two_player, if two_player { 5 } else { 0 }),
        ];
        self.quit_confirm_open = false;
        self.high_score_submitted = false;
        self.high_score_rank = None;
        self.screen = Screen::Playing;
        self.load_level(start_level.clamp(1, 23), audio);
    }

    pub fn load_level(&mut self, num: u8, audio: &AudioEngine) {
        self.level_num = num;
        self.level = get_level(num);
        self.rooms = self.level.rooms.clone();
        self.player_min_x = self.rooms[0].0 + PLAYER_W / 2.0;
        self.player_max_x = self.rooms[0].1 - PLAYER_W / 2.0;
        self.vrat_count = self.level.initial_vrat;
        self.bar_count = self.level.initial_bar;
        self.ceiling_y = self.level.ceiling_y;

        self.dividers = self
            .level
            .dividers
            .iter()
            .map(|d| DividerState {
                index: d.index,
                kind: d.kind,
                x: d.x,
                creeping: d.creeping,
                open_progress: 0.0,
                opening: false,
            })
            .collect();

        self.time_total = if self.brig_mode == 2 {
            self.level.time_2p
        } else {
            self.level.time_1p
        };
        self.time_left = self.time_total;
        self.level_clear_bonus_remaining = 0;

        self.speed_x = 70.0;
        self.speed_y = 85.0;
        self.matrix_active = false;
        self.matrix_timer = 0.0;

        self.shots.clear();
        self.mines.clear();
        self.balls.clear();
        self.powerups.clear();
        self.particles.clear();
        self.float_texts.clear();

        // Position players
        let p1_active = self.brig_mode == 1 || self.brig_mode == 2;
        let p2_active = self.brig_mode == 2 || self.brig_mode == 3;
        let spawns = [self.level.p1_spawn, self.level.p2_spawn];
        let actives = [p1_active, p2_active];
        for i in 0..2 {
            let p = &mut self.players[i];
            p.active = actives[i] && p.lives > 0;
            p.x = spawns[i].0;
            p.y = spawns[i].1;
            p.weapon = WeaponKind::Single;
            p.facing = Facing::Idle;
            p.walk_phase = 0.0;
            p.shield_active = false;
            p.shield_breaking = false;
            p.shield_fade_timer = 0.0;
            p.shot_recoil_timer = 0.0;
            p.shot_cooldown = 0.0;
            p.mine_ready = false;
            p.mine_pickup_lock = 0.0;
            p.rose_done = !self.level.rise_entry;
            if p.active {
                p.reached_level = self.level_num;
            }
        }

        // Spawn balls
        let spawns_list = self.level.balls.clone();
        for sp in &spawns_list {
            self.spawn_ball(
                sp.x,
                sp.y,
                sp.dir_x,
                sp.dir_y,
                sp.size_idx,
                sp.room,
                sp.color,
                sp.crazy,
                false,
            );
        }

        // Level 21 survival wave spawner
        if self.level.survival_mode {
            self.lv21_timeout = 12.0;
            self.lv21_chaos = 0;
            self.lv21_timers = [0.0; 4];
            self.spawn_lv21_ball(-35.95, 217.85, -1.0, 3);
            self.spawn_lv21_ball(730.45, 214.0, 1.0, 4);
        }

        // Level 13 auto-opens all 5 doors for player roaming
        if self.level.auto_open_all_doors {
            for idx in 1..=5 {
                self.open_door(idx, audio);
            }
        }

        if self.level_num >= 23 {
            self.phase = PlayPhase::Victory;
            self.phase_timer = 0.0;
            audio.play("bong");
        } else {
            self.phase = PlayPhase::GetReady;
            self.phase_timer = 1.5;
            audio.play("slide1");
        }
    }

    fn max_vy_for(&self, size_idx: usize) -> f32 {
        let idx = size_idx.min(5);
        let scale = BALL_SCALES[idx];
        let h = (self.level.floor_y - self.level.max_heights[idx] - scale * 0.5).max(1.0);
        (2.0 * self.level.gravity * h).sqrt()
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_ball(
        &mut self,
        x: f32,
        y: f32,
        dir_x: f32,
        dir_y: f32,
        size_idx: usize,
        room: usize,
        color: u8,
        crazy: bool,
        with_room_lock: bool,
    ) {
        let idx = size_idx.min(5);
        let max_h = self.level.max_heights[idx];
        let start_y = y - dir_y;
        let dy = (max_h - start_y).abs();
        let vy = dir_y * (2.0 * self.level.gravity * dy).sqrt();
        self.balls.push(Ball {
            x,
            y,
            dir_x,
            vy,
            size_idx: idx,
            room: room.min(self.rooms.len().saturating_sub(1)),
            color,
            crazy,
            room_lock_timer: if with_room_lock { Some(1.5) } else { None },
        });
    }

    fn spawn_lv21_ball(&mut self, x: f32, y: f32, dir_x: f32, room: usize) {
        let raw_size = (fastrand::i32(0..3) + 2 - self.lv21_chaos).clamp(0, 5) as usize;
        let color = fastrand::u8(1..=6);
        self.spawn_ball(x, y, dir_x, -1.0, raw_size, room, color, false, true);
    }

    pub fn tick(&mut self, dt: f32, audio: &AudioEngine) {
        self.anim_time += dt;
        match self.screen {
            Screen::Welcome => {
                // Bouncing preview ball like original Frame 1 primitivnibauns()
                self.title_ball_vy += 0.0425 * (dt * 100.0);
                self.title_ball_y += self.title_ball_vy * 0.85 * (dt * 100.0);
                if self.title_ball_y + 30.0 > 400.0 {
                    self.title_ball_y = 370.0;
                    self.title_ball_vy = -5.0;
                }
            }
            Screen::Playing => self.tick_playing(dt, audio),
            _ => {}
        }
    }

    fn tick_playing(&mut self, dt: f32, audio: &AudioEngine) {
        if self.quit_confirm_open {
            return;
        }

        // Update particles & floating texts even during transitions
        self.update_effects(dt);

        match self.phase {
            PlayPhase::Paused => return,
            PlayPhase::GetReady => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.phase = PlayPhase::Active;
                }
                return;
            }
            PlayPhase::LevelClear => {
                self.phase_timer += dt;
                // Drain remaining time bar rapidly into score (gotov_ani)
                let drain = (dt * 200.0 / 686.8) * self.time_total;
                if self.time_left > 0.0 {
                    self.time_left = (self.time_left - drain).max(0.0);
                    let chunk = 7.min(self.level_clear_bonus_remaining);
                    if chunk > 0 {
                        self.level_clear_bonus_remaining -= chunk;
                        if self.brig_mode == 1 || self.brig_mode == 2 {
                            self.players[0].score += chunk as u32;
                        }
                        if self.brig_mode == 2 || self.brig_mode == 3 {
                            self.players[1].score += chunk as u32;
                        }
                    }
                }
                if self.time_left <= 0.0 && self.phase_timer >= 1.5 {
                    // Grant any leftover bonus points cleanly
                    if self.level_clear_bonus_remaining > 0 {
                        let rem = self.level_clear_bonus_remaining as u32;
                        self.level_clear_bonus_remaining = 0;
                        if self.brig_mode == 1 || self.brig_mode == 2 {
                            self.players[0].score += rem;
                        }
                        if self.brig_mode == 2 || self.brig_mode == 3 {
                            self.players[1].score += rem;
                        }
                    }
                    self.load_level(self.level_num + 1, audio);
                }
                return;
            }
            PlayPhase::PlayerDied | PlayPhase::TimeOut => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.resolve_round_failure(audio);
                }
                return;
            }
            PlayPhase::Victory => {
                // Player can still walk around and celebrate, or press Enter/Click to finish
                self.update_players(dt, audio);
                return;
            }
            PlayPhase::Active => {}
        }

        // --- Active Gameplay Tick ---

        // 1. Timer countdown
        self.time_left -= dt;
        if self.time_left <= 0.0 {
            self.time_left = 0.0;
            if self.level.survival_mode {
                self.trigger_level_clear(audio);
                return;
            } else {
                self.trigger_timeout(audio);
                return;
            }
        }

        // 2. Slow-mo Matrix timer recovery
        if self.matrix_active {
            self.matrix_timer -= dt;
            if self.matrix_timer <= 0.0 {
                self.speed_y += dt * 20.0;
                self.speed_x += dt * 20.0;
                if self.speed_y >= 85.0 {
                    self.speed_y = 85.0;
                    self.speed_x = 70.0;
                    self.matrix_active = false;
                }
            }
        }

        // 3. Descending ceiling (Lv6)
        if self.level.ceiling_descend_accel > 0.0 && self.ceiling_y < self.level.floor_y + 250.0 {
            let accel = if self.ceiling_y >= self.level.floor_y - 120.0 {
                35.0
            } else {
                self.level.ceiling_descend_accel
            };
            let mult = if self.brig_mode == 2 { 7.5 } else { 5.0 };
            self.ceiling_y += dt * mult * accel;
            let spike_bottom = self.ceiling_y + SPIKE_BOTTOM_OFFSET;
            for i in 0..2 {
                if self.players[i].active && spike_bottom >= self.players[i].y - PLAYER_H * 0.45 {
                    self.trigger_player_death(i, audio);
                    return;
                }
            }
        }

        // 4. Creeping barrier (Lv20) & opening divider animations
        for d in &mut self.dividers {
            if d.opening && d.open_progress < 1.0 {
                d.open_progress = (d.open_progress + dt * 3.5).min(1.0);
            }
            if d.creeping && self.bar_count < 1 && d.x >= 240.0 {
                d.x -= 6.0 * dt;
                self.rooms[0].1 = d.x - 3.7;
                self.player_max_x = self.rooms[0].1 - PLAYER_W * 0.5;
                for p in &mut self.players {
                    if p.active && p.x >= self.player_max_x {
                        p.x = (p.x - 4.0 * dt).min(self.player_max_x);
                    }
                }
            }
        }

        // 5. Level 21 survival wave spawner
        if self.level.survival_mode {
            if self.lv21_timeout <= 3.5 {
                if self.lv21_chaos < 3 {
                    self.lv21_chaos += 1;
                    self.lv21_timeout += 7.0;
                } else {
                    self.lv21_timeout += 15.0;
                }
            }
            for t in &mut self.lv21_timers {
                *t += dt;
            }
            let thresholds = [
                self.lv21_timeout,
                self.lv21_timeout + 2.5,
                self.lv21_timeout + 4.85,
                self.lv21_timeout + 13.3,
            ];
            let emitters = [
                (-35.95, 217.85, -1.0, 3),
                (730.45, 214.0, 1.0, 4),
                (735.45, 145.0, 1.0, 5),
                (-27.5, 175.0, -1.0, 5),
            ];
            for idx in 0..4 {
                if self.lv21_timers[idx] >= thresholds[idx] {
                    self.lv21_timers[idx] = 0.0;
                    self.lv21_timeout = (self.lv21_timeout - 0.05).max(1.5);
                    let (ex, ey, dx, rm) = emitters[idx];
                    self.spawn_lv21_ball(ex, ey, dx, rm);
                }
            }
        }

        // 6. Update players, mines, shots, powerups, and balls
        self.update_players(dt, audio);
        self.update_mines(dt, audio);
        self.update_shots(dt, audio);
        self.update_powerups(dt, audio);
        if self.update_balls(dt, audio) {
            return; // player died
        }

        // 7. Check doors, barriers, and level completion
        self.check_doors_and_completion(audio);
    }

    fn update_players(&mut self, dt: f32, audio: &AudioEngine) {
        let floor_y = self.level.floor_y;
        for i in 0..2 {
            if !self.players[i].active {
                continue;
            }
            let pid = (i + 1) as u8;
            let bindings = if i == 0 {
                self.config.player1.clone()
            } else {
                self.config.player2.clone()
            };

            // Lv22 rise-from-floor entry
            if !self.players[i].rose_done {
                let target_y = floor_y - PLAYER_H * 0.5;
                if self.players[i].y > target_y {
                    self.players[i].y = (self.players[i].y - 3.0 * dt).max(target_y);
                } else {
                    self.players[i].rose_done = true;
                }
            }

            if self.players[i].shot_recoil_timer > 0.0 {
                self.players[i].shot_recoil_timer = (self.players[i].shot_recoil_timer - dt).max(0.0);
            }
            if self.players[i].shot_cooldown > 0.0 {
                self.players[i].shot_cooldown = (self.players[i].shot_cooldown - dt).max(0.0);
            }
            if self.players[i].mine_pickup_lock > 0.0 {
                self.players[i].mine_pickup_lock = (self.players[i].mine_pickup_lock - dt).max(0.0);
            }

            // Shield fade-out after absorbing hit
            if self.players[i].shield_breaking {
                self.players[i].shield_fade_timer += dt;
                if self.players[i].shield_fade_timer >= 3.5 {
                    self.players[i].shield_active = false;
                    self.players[i].shield_breaking = false;
                    self.players[i].shield_fade_timer = 0.0;
                }
            }

            let mut move_left = false;
            let mut move_right = false;
            let fire_down: bool;

            match bindings.mode {
                ControlMode::Keyboard => {
                    move_left = self
                        .keys_down
                        .iter()
                        .any(|&k| name_matches_keycode(&bindings.left, k));
                    move_right = self
                        .keys_down
                        .iter()
                        .any(|&k| name_matches_keycode(&bindings.right, k));
                    fire_down = self
                        .keys_down
                        .iter()
                        .any(|&k| name_matches_keycode(&bindings.fire, k));
                }
                ControlMode::Mouse => {
                    if self.mouse_x + 2.0 < self.players[i].x {
                        move_left = true;
                    } else if self.mouse_x - 2.0 > self.players[i].x {
                        move_right = true;
                    }
                    fire_down = self.mouse_down && self.mouse_y < 380.0;
                }
            }

            let can_move = self.players[i].shot_recoil_timer <= 0.0;
            if move_left && !move_right && can_move {
                self.players[i].x = (self.players[i].x - dt * PLAYER_SPEED).max(self.player_min_x);
                self.players[i].facing = Facing::Left;
                self.players[i].walk_phase += dt * 12.0;
            } else if move_right && !move_left && can_move {
                self.players[i].x = (self.players[i].x + dt * PLAYER_SPEED).min(self.player_max_x);
                self.players[i].facing = Facing::Right;
                self.players[i].walk_phase += dt * 12.0;
            } else {
                self.players[i].facing = Facing::Idle;
            }

            self.players[i].x = self.players[i].x.clamp(self.player_min_x, self.player_max_x);

            let fire_pressed_edge = fire_down && !self.players[i].fire_held_prev;
            self.players[i].fire_held_prev = fire_down;

            if fire_down {
                self.try_fire_player(pid, fire_pressed_edge, audio);
            }
        }
    }

    fn try_fire_player(&mut self, pid: u8, edge: bool, audio: &AudioEngine) {
        let idx = (pid - 1) as usize;

        // If player has a hook stuck on ceiling and presses fire again, release it!
        if let Some(pos) = self
            .shots
            .iter()
            .position(|s| s.owner == pid && s.kind == WeaponKind::Hook && s.stuck_to_ceiling)
        {
            if edge || self.shots[pos].stuck_time > 0.25 {
                self.shots.remove(pos);
                self.players[idx].shot_cooldown = 0.07;
            }
            return;
        }

        // Check if standing on an armed mine (>1.5s old) to pick it up
        if let Some(mpos) = self.mines.iter().position(|m| {
            m.owner == pid
                && !m.removing
                && m.age >= 1.5
                && (m.x - self.players[idx].x).abs() < 22.0
        }) {
            if edge {
                self.mines.remove(mpos);
                self.shots.retain(|s| s.owner != pid);
                self.players[idx].mine_ready = true;
                self.players[idx].mine_pickup_lock = 0.2;
                audio.play("option");
                return;
            }
        }

        // Only 1 active shot per player at a time
        if self.shots.iter().any(|s| s.owner == pid) || self.players[idx].shot_cooldown > 0.0 {
            return;
        }

        let weapon = self.players[idx].weapon;
        let px = self.players[idx].x;
        let py = self.players[idx].y;
        let floor_y = self.level.floor_y;

        match weapon {
            WeaponKind::Single | WeaponKind::Hook | WeaponKind::Laser => {
                // If an old mine was left out, fade it away
                for m in &mut self.mines {
                    if m.owner == pid && !m.removing {
                        m.removing = true;
                    }
                }
                self.players[idx].facing = Facing::Idle;
                self.players[idx].shot_recoil_timer = 0.10;
                let base_y = floor_y;
                let tip_y = if weapon == WeaponKind::Laser {
                    py - 22.0
                } else {
                    floor_y - 16.0
                };
                self.shots.push(Shot {
                    owner: pid,
                    kind: weapon,
                    x: px,
                    base_y,
                    tip_y,
                    stuck_to_ceiling: false,
                    stuck_time: 0.0,
                    laser_accel: 1.0,
                    laser_height: 24.0,
                });
                match weapon {
                    WeaponKind::Laser => audio.play("lejz"),
                    _ => audio.play("twirl"),
                }
            }
            WeaponKind::Mine => {
                if let Some(m) = self.mines.iter().find(|m| m.owner == pid && !m.removing) {
                    // Detonate armed mine!
                    if m.age >= 0.65 {
                        let mx = m.x;
                        let my = m.y;
                        self.shots.push(Shot {
                            owner: pid,
                            kind: WeaponKind::Mine,
                            x: mx,
                            base_y: my,
                            tip_y: my - 18.0,
                            stuck_to_ceiling: false,
                            stuck_time: 0.0,
                            laser_accel: 1.0,
                            laser_height: 18.0,
                        });
                        audio.play("majnn");
                    }
                } else if self.players[idx].mine_ready && self.players[idx].mine_pickup_lock <= 0.0 {
                    // Plant new mine
                    self.players[idx].facing = Facing::Idle;
                    self.players[idx].mine_ready = false;
                    self.mines.push(GroundMine {
                        owner: pid,
                        x: px,
                        y: floor_y,
                        age: 0.0,
                        removing: false,
                        remove_timer: 0.0,
                    });
                    audio.play("digin");
                }
            }
        }
    }

    fn update_mines(&mut self, dt: f32, _audio: &AudioEngine) {
        let mut i = 0;
        while i < self.mines.len() {
            let m = &mut self.mines[i];
            m.age += dt;
            if m.removing {
                m.remove_timer += dt;
                if m.remove_timer >= 0.25 {
                    self.mines.swap_remove(i);
                    continue;
                }
            }
            i += 1;
        }
    }

    fn update_shots(&mut self, dt: f32, audio: &AudioEngine) {
        let ceil_bottom = self.ceiling_y + SPIKE_BOTTOM_OFFSET;
        let mut i = 0;
        while i < self.shots.len() {
            let mut remove = false;
            let owner_idx = (self.shots[i].owner - 1) as usize;
            match self.shots[i].kind {
                WeaponKind::Single => {
                    self.shots[i].tip_y -= dt * 265.0;
                    if self.shots[i].tip_y <= ceil_bottom {
                        remove = true;
                        self.players[owner_idx].shot_cooldown = 0.07;
                    }
                }
                WeaponKind::Hook => {
                    if !self.shots[i].stuck_to_ceiling {
                        self.shots[i].tip_y -= dt * 265.0;
                        if self.shots[i].tip_y <= ceil_bottom {
                            self.shots[i].tip_y = ceil_bottom;
                            self.shots[i].stuck_to_ceiling = true;
                            self.shots[i].stuck_time = 0.0;
                            audio.play("huk");
                        }
                    } else {
                        self.shots[i].stuck_time += dt;
                    }
                }
                WeaponKind::Mine => {
                    self.shots[i].tip_y -= dt * 750.0;
                    if self.shots[i].tip_y <= ceil_bottom {
                        remove = true;
                        self.players[owner_idx].shot_cooldown = 0.50;
                    }
                }
                WeaponKind::Laser => {
                    self.shots[i].laser_accel += 0.1 * (dt * 100.0);
                    self.shots[i].tip_y -= dt * 350.0 * self.shots[i].laser_accel;
                    self.shots[i].laser_height += dt * 300.0;
                    if self.shots[i].tip_y <= ceil_bottom {
                        remove = true;
                        self.players[owner_idx].shot_cooldown = 0.0;
                    }
                }
            }
            if remove {
                self.shots.remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn update_powerups(&mut self, dt: f32, audio: &AudioEngine) {
        let floor_y = self.level.floor_y;
        let mut i = 0;
        while i < self.powerups.len() {
            let p = &mut self.powerups[i];
            p.age += dt;
            if p.y < floor_y {
                p.y = (p.y + dt * 100.0).min(floor_y);
            }
            if p.age >= 4.5 {
                self.powerups.swap_remove(i);
                continue;
            }

            // Check pickup by player 1 or 2
            let mut picked_by: Option<usize> = None;
            for pidx in 0..2 {
                let pl = &self.players[pidx];
                if !pl.active {
                    continue;
                }
                if (p.x - pl.x).abs() < 24.0 && (p.y - pl.y).abs() < 34.0 {
                    picked_by = Some(pidx);
                    break;
                }
            }

            if let Some(pidx) = picked_by {
                let kind = self.powerups[i].kind;
                let px = self.powerups[i].x;
                let py = self.powerups[i].y;
                self.powerups.swap_remove(i);
                self.apply_powerup(pidx, kind, px, py, audio);
                continue;
            }
            i += 1;
        }
    }

    fn apply_powerup(&mut self, pidx: usize, kind: u8, x: f32, y: f32, audio: &AudioEngine) {
        let mut label: Option<(&'static str, [u8; 4])> = None;
        match kind {
            0 => {
                self.players[pidx].weapon = WeaponKind::Single;
                label = Some(("HARPOON", [220, 220, 255, 255]));
                audio.play("option");
            }
            1 => {
                self.players[pidx].score += 300;
                label = Some(("+300", [255, 230, 80, 255]));
                audio.play("option");
            }
            2 => {
                self.players[pidx].weapon = WeaponKind::Hook;
                label = Some(("STICKY HOOK", [180, 240, 255, 255]));
                audio.play("option");
            }
            3 => {
                self.players[pidx].score += 600;
                label = Some(("+600", [255, 230, 80, 255]));
                audio.play("option");
            }
            4 => {
                self.time_left = (self.time_left + 5.0).min(self.time_total);
                label = Some(("+5 SEC", [255, 210, 50, 255]));
                audio.play("option");
            }
            5 => {
                self.players[pidx].weapon = WeaponKind::Laser;
                label = Some(("LASER!", [255, 255, 110, 255]));
                audio.play("option");
            }
            6 => {
                self.players[pidx].score += 1000;
                label = Some(("+1000", [100, 255, 120, 255]));
                audio.play("option");
            }
            7 => {
                if !self.players[pidx].shield_active || self.players[pidx].shield_breaking {
                    self.players[pidx].shield_active = true;
                    self.players[pidx].shield_breaking = false;
                    self.players[pidx].shield_fade_timer = 0.0;
                    audio.play("stit_pali");
                }
                label = Some(("SHIELD!", [120, 230, 255, 255]));
            }
            8 => {
                self.players[pidx].weapon = WeaponKind::Mine;
                self.players[pidx].mine_ready = true;
                label = Some(("MINE!", [120, 255, 100, 255]));
                audio.play("option");
            }
            9 => {
                self.players[pidx].score += 1500;
                label = Some(("+1500", [80, 255, 140, 255]));
                audio.play("option");
            }
            10 => {
                self.players[pidx].lives = (self.players[pidx].lives + 1).min(9);
                label = Some(("1 UP!", [255, 90, 90, 255]));
                audio.play("bong");
            }
            11 => {
                // Matrix slow-motion!
                self.speed_y = 14.1;
                self.speed_x = 11.6;
                if self.matrix_active {
                    self.matrix_timer += 5.0;
                } else {
                    self.matrix_active = true;
                    self.matrix_timer = 5.0;
                }
                label = Some(("SLOW-MO!", [110, 255, 110, 255]));
                audio.play("swoosh");
            }
            _ => {}
        }
        if let Some((txt, col)) = label {
            self.float_texts.push(FloatingText {
                x,
                y: y - 18.0,
                text: txt.into(),
                color: col,
                age: 0.0,
                max_age: 1.0,
            });
        }
    }

    fn maybe_drop_powerup(&mut self, x: f32, y: f32) {
        let chance_mod = self.level.drop_chance_mod;
        if chance_mod > 1 && fastrand::u32(0..chance_mod) != 0 {
            return;
        }
        if !self.level.allowed_items.iter().any(|&a| a) {
            return;
        }
        // Exact SWF weights (sansaza[0..12])
        const WEIGHTS: [u32; 12] = [6, 7, 7, 7, 6, 6, 6, 5, 7, 5, 2, 3];
        for _ in 0..64 {
            let pick = fastrand::usize(0..12);
            let roll = 10 - fastrand::u32(0..10); // 1..=10
            if self.level.allowed_items[pick] && WEIGHTS[pick] >= roll {
                self.powerups.push(PowerUp {
                    kind: pick as u8,
                    x,
                    y,
                    age: 0.0,
                });
                return;
            }
        }
    }

    fn update_balls(&mut self, dt: f32, audio: &AudioEngine) -> bool {
        let floor_y = self.level.floor_y;
        let ceil_bottom = self.ceiling_y + SPIKE_BOTTOM_OFFSET;

        let mut i = 0;
        while i < self.balls.len() {
            // Lv21 room lock timer ('ljrb') -> moves ball into main arena room 0 after 1.5s
            if let Some(ref mut t) = self.balls[i].room_lock_timer {
                *t -= dt;
                if *t <= 0.0 {
                    self.balls[i].room = 0;
                    self.balls[i].room_lock_timer = None;
                }
            }

            let scale = BALL_SCALES[self.balls[i].size_idx];
            let radius = scale * 0.5;

            // Out-of-bounds safeguard
            if self.balls[i].x < -300.0 || self.balls[i].x > 1200.0 {
                self.balls.remove(i);
                continue;
            }

            // 1. Player collision (matches SWF 3-point lower arc + center check)
            let bx = self.balls[i].x;
            let by = self.balls[i].y;
            let sidx = self.balls[i].size_idx;
            for pidx in 0..2 {
                if !self.players[pidx].active {
                    continue;
                }
                let px = self.players[pidx].x;
                let py = self.players[pidx].y;
                let hit = if sidx < 5 {
                    let pts = [
                        (bx + scale / 2.5, by + scale / 3.0),
                        (bx - scale / 2.5, by + scale / 3.0),
                        (bx, by + radius - 2.0),
                    ];
                    pts.iter().any(|&(tx, ty)| {
                        tx >= px - PLAYER_W * 0.45
                            && tx <= px + PLAYER_W * 0.45
                            && ty >= py - PLAYER_H * 0.46
                            && ty <= py + PLAYER_H * 0.48
                    })
                } else {
                    bx >= px - PLAYER_W * 0.48
                        && bx <= px + PLAYER_W * 0.48
                        && by >= py - PLAYER_H * 0.48
                        && by <= py + PLAYER_H * 0.48
                };

                if hit {
                    if self.players[pidx].shield_active {
                        if !self.players[pidx].shield_breaking {
                            self.players[pidx].shield_breaking = true;
                            self.players[pidx].shield_fade_timer = 0.0;
                            audio.play("swoosh");
                        }
                    } else {
                        self.trigger_player_death(pidx, audio);
                        return true;
                    }
                }
            }

            // 2. Shot collision
            let mut hit_by_shot: Option<usize> = None;
            for (si, shot) in self.shots.iter().enumerate() {
                let half_w = match shot.kind {
                    WeaponKind::Laser => 6.0,
                    WeaponKind::Mine => 5.0,
                    _ => 4.0,
                };
                let top_y = shot.tip_y;
                let bot_y = match shot.kind {
                    WeaponKind::Laser => (shot.tip_y + shot.laser_height).min(shot.base_y),
                    _ => shot.base_y,
                };
                // Closest point on shot rectangle to ball center
                let cx = bx.clamp(shot.x - half_w, shot.x + half_w);
                let cy = by.clamp(top_y, bot_y);
                let dx = bx - cx;
                let dy = by - cy;
                if dx * dx + dy * dy <= radius * radius {
                    hit_by_shot = Some(si);
                    break;
                }
            }

            if let Some(si) = hit_by_shot {
                let shot = self.shots.remove(si);
                let owner_idx = (shot.owner - 1) as usize;
                self.players[owner_idx].shot_cooldown = match shot.kind {
                    WeaponKind::Single | WeaponKind::Hook => 0.07,
                    WeaponKind::Mine => 0.50,
                    WeaponKind::Laser => 0.0,
                };
                let ball = self.balls.remove(i);
                let pts = score_for_size(ball.size_idx);
                self.players[owner_idx].score += pts;
                self.split_ball(ball, audio);
                continue;
            }

            // 3. Ceiling spike collision (pops without splitting + 250 bonus!)
            if by - radius <= ceil_bottom {
                let ball = self.balls.remove(i);
                if self.brig_mode == 1 || self.brig_mode == 2 {
                    self.players[0].score += 250;
                }
                if self.brig_mode == 2 || self.brig_mode == 3 {
                    self.players[1].score += 250;
                }
                self.spawn_pop_particles(ball.x, ball.y, ball.color, 10);
                self.float_texts.push(FloatingText {
                    x: ball.x,
                    y: ball.y + 10.0,
                    text: "+250".into(),
                    color: [255, 240, 90, 255],
                    age: 0.0,
                    max_age: 0.9,
                });
                audio.play("pop_roof");
                continue;
            }

            // 4. Integrate horizontal & vertical motion (exact SWF bauns math)
            let room_idx = self.balls[i].room.min(self.rooms.len() - 1);
            let (left_wall, right_wall) = self.rooms[room_idx];
            let max_vy = self.max_vy_for(self.balls[i].size_idx);

            let b = &mut self.balls[i];
            let dx = dt * b.dir_x * self.speed_x;
            let mut next_x = b.x - dx;
            if next_x + radius > right_wall {
                b.dir_x = -b.dir_x;
                next_x = right_wall - radius;
            } else if next_x - radius < left_wall {
                b.dir_x = -b.dir_x;
                next_x = left_wall + radius;
            }
            b.x = next_x;

            b.vy += self.level.gravity * dt * self.speed_y;
            b.y += b.vy * dt * self.speed_y;
            if b.y + radius > floor_y {
                b.y = floor_y - radius;
                b.vy = -max_vy;
            }

            i += 1;
        }
        false
    }

    fn split_ball(&mut self, ball: Ball, audio: &AudioEngine) {
        if ball.size_idx >= 5 {
            // Smallest size: destroyed completely!
            self.spawn_pop_particles(ball.x, ball.y, ball.color, 12);
            audio.play("pop1");
            return;
        }

        let new_size_idx = ball.size_idx + 1;
        let new_scale = BALL_SCALES[new_size_idx];
        let room = if self.level.survival_mode { 0 } else { ball.room };

        self.maybe_drop_powerup(ball.x, ball.y);
        audio.play("pop2");
        self.spawn_pop_particles(ball.x, ball.y, ball.color, 16);

        let niy = -(1.0 - new_scale / 180.0);
        let offset = new_scale / 5.0;

        // Right-moving child (dir_x = -1)
        self.spawn_ball(
            ball.x + offset,
            ball.y,
            -1.0,
            niy,
            new_size_idx,
            room,
            ball.color,
            ball.crazy,
            false,
        );
        // Left-moving child (dir_x = +1)
        self.spawn_ball(
            ball.x - offset,
            ball.y,
            1.0,
            niy,
            new_size_idx,
            room,
            ball.color,
            ball.crazy,
            false,
        );
        // Lv22 'luda' crazy ball spawns a 3rd vertical child!
        if ball.crazy {
            self.spawn_ball(
                ball.x - offset,
                ball.y,
                0.0,
                niy,
                new_size_idx,
                room,
                ball.color,
                ball.crazy,
                false,
            );
        }
    }

    fn room_ball_count(&self, room: usize) -> usize {
        self.balls.iter().filter(|b| b.room == room).count()
    }

    fn check_doors_and_completion(&mut self, audio: &AudioEngine) {
        if self.level.survival_mode {
            return;
        }

        // Open doors (`otvori_vrata`) when current room is cleared
        for r in 0..5 {
            if self.vrat_count == r && r + 1 < self.rooms.len() && self.room_ball_count(r) == 0 {
                self.open_door(r + 1, audio);
            }
        }

        // Shatter barriers (`barijeranje`) when current room is cleared
        for r in 0..5 {
            if self.bar_count == r && r + 1 < self.rooms.len() && self.room_ball_count(r) == 0 {
                self.break_barrier(r + 1, audio);
                // Lv15 special: clearing center room 0 breaks BOTH barrier 1 and barrier 2!
                if self.level.double_barrier_collapse && self.bar_count == 1 && self.rooms.len() >= 3 {
                    self.break_barrier(2, audio);
                    self.open_door(2, audio);
                    self.rooms[1].1 = self.rooms[2].1;
                }
            }
        }

        // Level clear when all balls in all rooms are gone!
        if self.balls.is_empty() {
            self.trigger_level_clear(audio);
        }
    }

    fn open_door(&mut self, door_idx: usize, audio: &AudioEngine) {
        self.vrat_count += 1;
        let mut played = false;
        for d in &mut self.dividers {
            if d.kind == DividerKind::Door && d.index == door_idx && !d.opening {
                d.opening = true;
                played = true;
            }
        }
        if played {
            audio.play("slide5");
        }
        if door_idx < self.rooms.len() {
            let new_l = self.rooms[door_idx].0 + PLAYER_W * 0.5;
            let new_r = self.rooms[door_idx].1 - PLAYER_W * 0.5;
            if new_l < self.player_min_x {
                self.player_min_x = new_l;
            }
            if new_r > self.player_max_x {
                self.player_max_x = new_r;
            }
        }
    }

    fn break_barrier(&mut self, barrier_idx: usize, audio: &AudioEngine) {
        self.bar_count += 1;
        let mut played = false;
        for d in &mut self.dividers {
            if d.kind == DividerKind::Barrier && d.index == barrier_idx && !d.opening {
                d.opening = true;
                played = true;
            }
        }
        if played {
            audio.play("slide4");
        }
        if barrier_idx < self.rooms.len() {
            if self.rooms[barrier_idx - 1].0 < self.rooms[barrier_idx].0 {
                self.rooms[barrier_idx].0 = self.rooms[barrier_idx - 1].0;
            }
            if self.rooms[barrier_idx].1 < self.rooms[barrier_idx - 1].1 {
                self.rooms[barrier_idx].1 = self.rooms[barrier_idx - 1].1;
            }
            // Also widen player bounds across broken barrier
            let new_l = self.rooms[barrier_idx].0 + PLAYER_W * 0.5;
            let new_r = self.rooms[barrier_idx].1 - PLAYER_W * 0.5;
            if new_l < self.player_min_x {
                self.player_min_x = new_l;
            }
            if new_r > self.player_max_x {
                self.player_max_x = new_r;
            }
        }
    }

    fn trigger_level_clear(&mut self, audio: &AudioEngine) {
        if self.phase != PlayPhase::Active {
            return;
        }
        self.phase = PlayPhase::LevelClear;
        self.phase_timer = 0.0;
        let time_bar_scale = (self.time_left / self.time_total.max(0.01)) * 686.8;
        self.level_clear_bonus_remaining = (time_bar_scale * 4.0).round() as i32;
        self.shots.clear();
        self.powerups.clear();
        audio.play("bong");
    }

    fn trigger_player_death(&mut self, pidx: usize, audio: &AudioEngine) {
        self.players[pidx].facing = Facing::Dead;
        self.players[pidx].lives -= 1;
        if self.players[pidx].lives < 1 {
            self.players[pidx].reached_level = self.level_num;
        }
        self.phase = PlayPhase::PlayerDied;
        self.phase_timer = 2.0;
        self.shots.clear();
        audio.stop_all();
        audio.play("death");
    }

    fn trigger_timeout(&mut self, audio: &AudioEngine) {
        if self.brig_mode == 1 || self.brig_mode == 2 {
            self.players[0].lives -= 1;
        }
        if self.brig_mode == 2 || self.brig_mode == 3 {
            self.players[1].lives -= 1;
        }
        self.phase = PlayPhase::TimeOut;
        self.phase_timer = 2.5;
        self.shots.clear();
        audio.stop_all();
        audio.play("timedead");
    }

    fn resolve_round_failure(&mut self, audio: &AudioEngine) {
        let game_over = match self.brig_mode {
            1 => self.players[0].lives < 1,
            3 => self.players[1].lives < 1,
            2 => {
                if self.players[0].lives < 1 && self.players[1].lives < 1 {
                    true
                } else {
                    if self.players[0].lives < 1 {
                        self.brig_mode = 3;
                    } else if self.players[1].lives < 1 {
                        self.brig_mode = 1;
                    }
                    false
                }
            }
            _ => true,
        };

        if game_over {
            self.enter_game_over(audio);
        } else {
            self.load_level(self.level_num, audio);
        }
    }

    pub fn enter_game_over(&mut self, audio: &AudioEngine) {
        self.screen = Screen::GameOver;
        self.high_score_name.clear();
        self.high_score_submitted = false;
        self.high_score_rank = None;
        audio.play("slide1");
    }

    pub fn best_session_score(&self) -> (u32, u8) {
        if self.two_player_session {
            if self.players[1].score > self.players[0].score {
                (self.players[1].score, self.players[1].reached_level)
            } else {
                (self.players[0].score, self.players[0].reached_level)
            }
        } else {
            (self.players[0].score, self.players[0].reached_level)
        }
    }

    pub fn submit_level_code(&mut self, audio: &AudioEngine) {
        if let Some((lvl, two_p)) = self.level_codes.lookup(&self.code_input) {
            self.code_error = None;
            audio.play("option");
            self.start_new_game(two_p, lvl, audio);
        } else {
            self.code_error = Some("INVALID CODE — TRY AGAIN".into());
            audio.play("death");
        }
    }

    fn spawn_pop_particles(&mut self, x: f32, y: f32, color_idx: u8, count: usize) {
        let rgba = ball_tint(color_idx);
        for _ in 0..count {
            let ang = fastrand::f32() * std::f32::consts::TAU;
            let spd = 50.0 + fastrand::f32() * 160.0;
            self.particles.push(Particle {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd - 40.0,
                radius: 2.5 + fastrand::f32() * 4.5,
                color: rgba,
                age: 0.0,
                max_age: 0.35 + fastrand::f32() * 0.25,
            });
        }
    }

    fn update_effects(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 320.0 * dt;
            if p.age >= p.max_age {
                self.particles.swap_remove(i);
            } else {
                i += 1;
            }
        }
        let mut j = 0;
        while j < self.float_texts.len() {
            let ft = &mut self.float_texts[j];
            ft.age += dt;
            ft.y -= 35.0 * dt;
            if ft.age >= ft.max_age {
                self.float_texts.swap_remove(j);
            } else {
                j += 1;
            }
        }
    }
}

fn score_for_size(size_idx: usize) -> u32 {
    match size_idx {
        0 => 50,
        1 => 100,
        2 => 150,
        3 => 200,
        4 => 250,
        _ => 300,
    }
}

pub fn ball_tint(color_idx: u8) -> [u8; 4] {
    match color_idx {
        1 => [235, 55, 55, 255],
        2 => [55, 195, 75, 255],
        3 => [65, 130, 240, 255],
        4 => [245, 200, 45, 255],
        5 => [185, 70, 235, 255],
        _ => [55, 220, 225, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Assets;
    use crate::render::Renderer;
    use crate::swf_import;
    use std::path::Path;

    #[test]
    fn runtime_swf_import_and_all_23_levels_work() {
        let swf_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("bubble_struggle.swf");
        if !swf_path.is_file() {
            // In clean asset-free CI environments without the proprietary SWF, just test setup screen rendering
            let mut game = GameState::new(AppConfig::default(), Screen::Setup);
            let mut renderer = Renderer::new();
            renderer.render(&game, None);
            game.setup_drag_hover = true;
            renderer.render(&game, None);
            return;
        }

        let tmp_cache = std::env::temp_dir().join("bubstrug_test_cache");
        let _ = std::fs::remove_dir_all(&tmp_cache);
        swf_import::import_swf(&swf_path, &tmp_cache).expect("Pure-Rust SWF import succeeded");
        assert!(swf_import::is_cache_ready(&tmp_cache));
        assert!(tmp_cache.join("app_icon.png").is_file());

        let codes = swf_import::load_level_codes(&tmp_cache);
        assert_eq!(codes.one_player.len(), 22);
        assert_eq!(codes.two_player.len(), 22);
        for lvl in 1..=22u8 {
            assert_eq!(codes.lookup(&codes.one_player[(lvl - 1) as usize]), Some((lvl, false)));
            assert_eq!(codes.lookup(&codes.two_player[(lvl - 1) as usize]), Some((lvl, true)));
        }
        assert_eq!(codes.lookup("bogus1"), None);

        let assets = Assets::load_from_cache(&tmp_cache).expect("Load cached textures");
        assert_eq!(assets.balls.len(), 6);
        assert_eq!(assets.backgrounds.len(), 21);

        let mut audio = AudioEngine::new(0.0, false);
        audio.load_from_cache(&tmp_cache);

        let mut game = GameState::new(AppConfig::default(), Screen::Welcome);
        game.level_codes = codes;
        let mut renderer = Renderer::new();
        renderer.load_swf_cache(&tmp_cache).expect("Load cached SWF vectors");

        renderer.render(&game, Some(&assets));
        game.screen = Screen::Controls;
        renderer.render(&game, Some(&assets));
        game.screen = Screen::LevelCode;
        renderer.render(&game, Some(&assets));

        for lvl in 1..=23 {
            game.start_new_game(false, lvl, &audio);
            assert_eq!(game.level_num, lvl);
            assert!(assets.backgrounds.contains_key(&game.level.bg_id));
            game.phase = if lvl >= 23 { PlayPhase::Victory } else { PlayPhase::Active };
            for _ in 0..10 {
                game.tick(0.01, &audio);
            }
            renderer.render(&game, Some(&assets));
        }

        let _ = std::fs::remove_dir_all(&tmp_cache);
    }

    #[test]
    fn ball_splitting_and_lv22_triple_split() {
        let audio = AudioEngine::new(0.0, false);
        let mut game = GameState::new(AppConfig::default(), Screen::Welcome);
        game.start_new_game(false, 22, &audio);
        game.phase = PlayPhase::Active;
        assert_eq!(game.balls.len(), 1);
        assert!(game.balls[0].crazy);

        let b = game.balls.remove(0);
        game.split_ball(b, &audio);
        assert_eq!(game.balls.len(), 3);
        assert!(game.balls.iter().all(|c| c.size_idx == 1 && c.crazy));
    }

    #[test]
    fn door_and_barrier_progression() {
        let audio = AudioEngine::new(0.0, false);
        let mut game = GameState::new(AppConfig::default(), Screen::Welcome);
        game.start_new_game(false, 5, &audio);
        game.phase = PlayPhase::Active;
        assert!(game.player_max_x < 340.0);

        game.balls.retain(|b| b.room != 0);
        game.check_doors_and_completion(&audio);
        assert!(game.player_max_x > 650.0);
        assert!(game.dividers[0].opening);
    }
}

