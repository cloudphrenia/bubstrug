#[derive(Debug, Clone)]
pub struct BallSpawn {
    pub x: f32,
    pub y: f32,
    pub dir_x: f32, // Note: in original SWF, x -= rate * dir_x * speed_x, so -1 moves RIGHT, +1 moves LEFT
    pub dir_y: f32,
    pub size_idx: usize, // 0=100, 1=80, 2=60, 3=40, 4=20, 5=10
    pub room: usize,
    pub color: u8, // 1..=6 (kegl1..kegl6)
    pub crazy: bool, // 'luda' — splits into 3 balls (Lv22)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerKind {
    Door,    // vrata (slides up, opens player bounds only)
    Barrier, // barijera (shatters, merges room bounds for both balls & players)
}

#[derive(Debug, Clone)]
pub struct DividerDef {
    pub index: usize, // 1-based (vrata1..5, barijera1..2)
    pub kind: DividerKind,
    pub x: f32,
    pub creeping: bool, // Lv20 barrier creeps left to x=240
}

#[derive(Debug, Clone)]
pub struct LevelDef {
    pub number: u8, // 1..=23 (23 = Victory)
    pub bg_id: u16,
    pub time_1p: f32,
    pub time_2p: f32,
    pub floor_y: f32,
    pub ceiling_y: f32,
    pub ceiling_descend_accel: f32, // >0 on Lv6
    pub gravity: f32,               // 0.05 normal, 0.01 low-gravity space
    pub max_heights: [f32; 6],
    pub rooms: Vec<(f32, f32)>,
    pub dividers: Vec<DividerDef>,
    pub initial_vrat: usize,
    pub initial_bar: usize,
    pub auto_open_all_doors: bool,     // Lv13
    pub double_barrier_collapse: bool, // Lv15
    pub survival_mode: bool,           // Lv21
    pub rise_entry: bool,              // Lv22
    pub p1_spawn: (f32, f32),
    pub p2_spawn: (f32, f32),
    pub balls: Vec<BallSpawn>,
    pub allowed_items: [bool; 12],
    pub drop_chance_mod: u32, // random(mod) == 0; 0 or 1 means 100%
}

const DEFAULT_MAX_HEIGHTS: [f32; 6] = [65.0, 110.0, 150.0, 190.0, 230.0, 300.0];
pub const BALL_SCALES: [f32; 6] = [100.0, 80.0, 60.0, 40.0, 20.0, 10.0];

fn items_from_str(s: &str) -> [bool; 12] {
    let mut arr = [false; 12];
    for (i, ch) in s.chars().enumerate().take(12) {
        arr[i] = ch == 'x';
    }
    arr
}

fn default_level(number: u8, bg_id: u16, time_1p: f32, time_2p: f32) -> LevelDef {
    LevelDef {
        number,
        bg_id,
        time_1p,
        time_2p,
        floor_y: 369.0,
        ceiling_y: -12.85,
        ceiling_descend_accel: 0.0,
        gravity: 0.05,
        max_heights: DEFAULT_MAX_HEIGHTS,
        rooms: vec![(7.3, 694.1)],
        dividers: Vec::new(),
        initial_vrat: 0,
        initial_bar: 0,
        auto_open_all_doors: false,
        double_barrier_collapse: false,
        survival_mode: false,
        rise_entry: false,
        p1_spawn: (314.6, 347.05),
        p2_spawn: (351.4, 347.05),
        balls: Vec::new(),
        allowed_items: [true; 12],
        drop_chance_mod: 2,
    }
}

pub fn get_level(num: u8) -> LevelDef {
    match num {
        1 => {
            let mut l = default_level(1, 453, 40.0, 25.0);
            l.p1_spawn = (299.6, 347.05);
            l.p2_spawn = (357.4, 347.05);
            l.allowed_items = items_from_str("xxxoxooooooo");
            l.balls = vec![BallSpawn {
                x: 46.35, y: 247.2, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 3, crazy: false,
            }];
            l
        }
        2 => {
            let mut l = default_level(2, 616, 40.0, 25.0);
            l.allowed_items = items_from_str("xxxxoooooooo");
            l.balls = vec![BallSpawn {
                x: 54.35, y: 151.2, dir_x: -1.0, dir_y: 1.0, size_idx: 3, room: 0, color: 4, crazy: false,
            }];
            l
        }
        3 => {
            let mut l = default_level(3, 614, 40.0, 25.0);
            l.allowed_items = items_from_str("xxxxoooooooo");
            l.balls = vec![BallSpawn {
                x: 54.35, y: 151.2, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 1, crazy: false,
            }];
            l
        }
        4 => {
            let mut l = default_level(4, 554, 40.0, 25.0);
            l.p1_spawn = (300.6, 347.05);
            l.p2_spawn = (400.4, 347.05);
            l.allowed_items = items_from_str("xxxoxooooooo");
            l.balls = vec![
                BallSpawn { x: 215.6, y: 170.8, dir_x: 1.0, dir_y: -1.0, size_idx: 3, room: 0, color: 2, crazy: false },
                BallSpawn { x: 484.4, y: 170.8, dir_x: -1.0, dir_y: -1.0, size_idx: 3, room: 0, color: 2, crazy: false },
            ];
            l
        }
        5 => {
            let mut l = default_level(5, 557, 50.0, 35.0);
            l.p1_spawn = (39.6, 347.05);
            l.p2_spawn = (78.4, 347.05);
            l.rooms = vec![(7.3, 330.0), (370.0, 694.1)];
            l.dividers = vec![DividerDef { index: 1, kind: DividerKind::Door, x: 350.0, creeping: false }];
            l.allowed_items = items_from_str("xxxxxooooooo");
            l.balls = vec![
                BallSpawn { x: 136.45, y: 180.8, dir_x: -1.0, dir_y: -1.0, size_idx: 3, room: 0, color: 3, crazy: false },
                BallSpawn { x: 559.75, y: 140.8, dir_x: 1.0, dir_y: -1.0, size_idx: 2, room: 1, color: 4, crazy: false },
            ];
            l
        }
        6 => {
            let mut l = default_level(6, 570, 20.0, 15.0);
            l.p1_spawn = (347.6, 347.05);
            l.p2_spawn = (376.4, 347.05);
            l.ceiling_y = -13.6;
            l.ceiling_descend_accel = 4.0;
            l.balls = vec![
                BallSpawn { x: 164.55, y: 318.0, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 6, crazy: false },
                BallSpawn { x: 93.25, y: 358.0, dir_x: 1.0, dir_y: -1.0, size_idx: 5, room: 0, color: 5, crazy: false },
                BallSpawn { x: 13.95, y: 318.0, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 6, crazy: false },
                BallSpawn { x: 543.95, y: 318.0, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 6, crazy: false },
                BallSpawn { x: 613.95, y: 358.0, dir_x: -1.0, dir_y: -1.0, size_idx: 5, room: 0, color: 5, crazy: false },
                BallSpawn { x: 683.95, y: 318.0, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 6, crazy: false },
                BallSpawn { x: 469.95, y: 358.0, dir_x: -1.0, dir_y: -1.0, size_idx: 5, room: 0, color: 5, crazy: false },
                BallSpawn { x: 237.25, y: 358.0, dir_x: 1.0, dir_y: -1.0, size_idx: 5, room: 0, color: 5, crazy: false },
            ];
            l
        }
        7 => {
            let mut l = default_level(7, 567, 25.0, 18.0);
            l.floor_y = 285.0;
            l.ceiling_y = 143.4;
            l.max_heights = [65.0, 110.0, 150.0, 190.0, 230.0, 216.0];
            l.p1_spawn = (325.6, 263.3);
            l.p2_spawn = (366.4, 263.3);
            l.balls = vec![
                BallSpawn { x: 17.5, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
                BallSpawn { x: 39.5, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 2, crazy: false },
                BallSpawn { x: 61.5, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 3, crazy: false },
                BallSpawn { x: 179.5, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 2, crazy: false },
                BallSpawn { x: 680.9, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
                BallSpawn { x: 658.9, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 2, crazy: false },
                BallSpawn { x: 636.9, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 3, crazy: false },
                BallSpawn { x: 518.9, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 2, crazy: false },
                BallSpawn { x: 161.0, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
                BallSpawn { x: 537.4, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
                BallSpawn { x: 497.4, y: 218.5, dir_x: 1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
                BallSpawn { x: 201.0, y: 218.5, dir_x: -1.0, dir_y: 1.0, size_idx: 5, room: 0, color: 1, crazy: false },
            ];
            l
        }
        8 => {
            let mut l = default_level(8, 574, 110.0, 50.0);
            l.p1_spawn = (36.6, 347.05);
            l.p2_spawn = (89.4, 347.05);
            l.rooms = vec![(7.3, 240.7), (280.6, 451.3), (491.3, 694.1)];
            l.dividers = vec![
                DividerDef { index: 1, kind: DividerKind::Barrier, x: 260.65, creeping: false },
                DividerDef { index: 2, kind: DividerKind::Barrier, x: 471.3, creeping: false },
            ];
            l.allowed_items = items_from_str("xxxxxxxooooo");
            l.balls = vec![
                BallSpawn { x: 118.35, y: 199.2, dir_x: -1.0, dir_y: 1.0, size_idx: 3, room: 0, color: 3, crazy: false },
                BallSpawn { x: 349.35, y: 143.2, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 1, color: 2, crazy: false },
                BallSpawn { x: 605.35, y: 143.2, dir_x: -1.0, dir_y: 1.0, size_idx: 1, room: 2, color: 1, crazy: false },
            ];
            l
        }
        9 => {
            let mut l = default_level(9, 584, 110.0, 50.0);
            l.p1_spawn = (236.6, 347.05);
            l.p2_spawn = (457.4, 347.05);
            l.allowed_items = items_from_str("xxxxxxxxoooo");
            l.balls = vec![
                BallSpawn { x: 94.35, y: 199.2, dir_x: 1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 3, crazy: false },
                BallSpawn { x: 349.35, y: 143.2, dir_x: 0.0, dir_y: 1.0, size_idx: 1, room: 0, color: 1, crazy: false },
                BallSpawn { x: 598.35, y: 199.2, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 3, crazy: false },
            ];
            l
        }
        10 => {
            let mut l = default_level(10, 587, 110.0, 65.0);
            l.p1_spawn = (308.6, 347.05);
            l.p2_spawn = (385.4, 347.05);
            l.allowed_items = items_from_str("xxxxxxxxoxxo");
            l.balls = vec![BallSpawn {
                x: 133.35, y: 143.2, dir_x: -1.0, dir_y: 1.0, size_idx: 0, room: 0, color: 1, crazy: false,
            }];
            l
        }
        11 => {
            let mut l = default_level(11, 590, 45.0, 30.0);
            l.p1_spawn = (308.6, 347.05);
            l.p2_spawn = (385.4, 347.05);
            l.max_heights = [65.0, 110.0, 150.0, 190.0, 80.0, 80.0];
            l.allowed_items = items_from_str("xxxxxxxxoooo");
            l.balls = vec![
                BallSpawn { x: 69.35, y: 103.2, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 4, crazy: false },
                BallSpawn { x: 97.85, y: 103.2, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 3, crazy: false },
                BallSpawn { x: 126.35, y: 103.2, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 4, crazy: false },
                BallSpawn { x: 158.35, y: 103.2, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 3, crazy: false },
                BallSpawn { x: 631.35, y: 103.2, dir_x: 1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 4, crazy: false },
                BallSpawn { x: 602.85, y: 103.2, dir_x: 1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 3, crazy: false },
                BallSpawn { x: 574.35, y: 103.2, dir_x: 1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 4, crazy: false },
                BallSpawn { x: 542.35, y: 103.2, dir_x: 1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 3, crazy: false },
            ];
            l
        }
        12 => {
            let mut l = default_level(12, 593, 75.0, 45.0);
            l.p1_spawn = (308.6, 347.05);
            l.p2_spawn = (385.4, 347.05);
            l.allowed_items = items_from_str("xxxxxxxxoxxo");
            l.balls = vec![
                BallSpawn { x: 45.35, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 5, crazy: false },
                BallSpawn { x: 129.85, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 5, crazy: false },
                BallSpawn { x: 209.85, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 5, crazy: false },
                BallSpawn { x: 485.35, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 6, crazy: false },
                BallSpawn { x: 565.35, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 6, crazy: false },
                BallSpawn { x: 646.35, y: 271.2, dir_x: 0.0, dir_y: 1.0, size_idx: 3, room: 0, color: 6, crazy: false },
                BallSpawn { x: 108.85, y: 108.2, dir_x: 1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 4, crazy: false },
            ];
            l
        }
        13 => {
            let mut l = default_level(13, 603, 130.0, 75.0);
            l.p1_spawn = (227.6, 347.05);
            l.p2_spawn = (471.4, 347.05);
            l.max_heights = [65.0, 110.0, 110.0, 150.0, 190.0, 230.0];
            l.rooms = vec![
                (7.3, 86.5),
                (126.5, 207.9),
                (247.9, 329.4),
                (369.4, 450.8),
                (490.8, 572.3),
                (612.3, 694.1),
            ];
            l.dividers = vec![
                DividerDef { index: 1, kind: DividerKind::Door, x: 349.0, creeping: false },
                DividerDef { index: 2, kind: DividerKind::Door, x: 227.5, creeping: false },
                DividerDef { index: 3, kind: DividerKind::Door, x: 470.4, creeping: false },
                DividerDef { index: 4, kind: DividerKind::Door, x: 106.05, creeping: false },
                DividerDef { index: 5, kind: DividerKind::Door, x: 591.75, creeping: false },
            ];
            l.auto_open_all_doors = true;
            l.allowed_items = items_from_str("xxxxxxxxxxxo");
            l.balls = vec![
                BallSpawn { x: 45.85, y: 312.85, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 1, crazy: false },
                BallSpawn { x: 167.85, y: 152.85, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 1, color: 2, crazy: false },
                BallSpawn { x: 294.0, y: 224.85, dir_x: -1.0, dir_y: 1.0, size_idx: 3, room: 2, color: 3, crazy: false },
                BallSpawn { x: 410.0, y: 224.85, dir_x: 1.0, dir_y: 1.0, size_idx: 3, room: 3, color: 3, crazy: false },
                BallSpawn { x: 537.95, y: 152.85, dir_x: 1.0, dir_y: 1.0, size_idx: 2, room: 4, color: 2, crazy: false },
                BallSpawn { x: 658.95, y: 312.85, dir_x: 1.0, dir_y: 1.0, size_idx: 2, room: 5, color: 1, crazy: false },
            ];
            l
        }
        14 => {
            let mut l = default_level(14, 596, 110.0, 50.0);
            l.p1_spawn = (36.6, 347.05);
            l.p2_spawn = (73.4, 347.05);
            l.rooms = vec![(7.3, 232.7), (272.6, 491.3), (531.3, 694.1)];
            l.dividers = vec![
                DividerDef { index: 1, kind: DividerKind::Door, x: 252.3, creeping: false },
                DividerDef { index: 2, kind: DividerKind::Barrier, x: 511.9, creeping: false },
            ];
            l.initial_bar = 1;
            l.allowed_items = items_from_str("xoxoxoooxooo");
            l.balls = vec![
                BallSpawn { x: 120.2, y: 148.2, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 4, crazy: false },
                BallSpawn { x: 368.3, y: 167.2, dir_x: 1.0, dir_y: 1.0, size_idx: 1, room: 1, color: 5, crazy: false },
                BallSpawn { x: 607.35, y: 111.2, dir_x: 1.0, dir_y: 1.0, size_idx: 0, room: 2, color: 6, crazy: false },
            ];
            l
        }
        15 => {
            let mut l = default_level(15, 599, 150.0, 80.0);
            l.p1_spawn = (436.6, 347.05);
            l.p2_spawn = (473.4, 347.05);
            l.rooms = vec![(184.7, 509.3), (7.3, 144.7), (549.3, 694.1)];
            l.dividers = vec![
                DividerDef { index: 1, kind: DividerKind::Barrier, x: 164.75, creeping: false },
                DividerDef { index: 2, kind: DividerKind::Barrier, x: 529.35, creeping: false },
            ];
            l.double_barrier_collapse = true;
            l.allowed_items = items_from_str("xxxxxxxxoxoo");
            l.balls = vec![
                BallSpawn { x: 304.3, y: 151.2, dir_x: 1.0, dir_y: 1.0, size_idx: 1, room: 0, color: 3, crazy: false },
                BallSpawn { x: 68.85, y: 148.2, dir_x: -1.0, dir_y: 1.0, size_idx: 0, room: 1, color: 1, crazy: false },
                BallSpawn { x: 631.35, y: 111.2, dir_x: 1.0, dir_y: 1.0, size_idx: 0, room: 2, color: 2, crazy: false },
            ];
            l
        }
        16 => {
            let mut l = default_level(16, 607, 50.0, 30.0);
            l.floor_y = 304.0;
            l.max_heights = [65.0, 50.0, 50.0, 50.0, 150.0, 304.0];
            l.p1_spawn = (301.6, 281.9);
            l.p2_spawn = (399.4, 281.9);
            l.allowed_items = items_from_str("xoxooxxxoxxo");
            for &x in &[39.85, 79.85, 119.85, 159.85, 199.85] {
                l.balls.push(BallSpawn { x, y: 155.85, dir_x: -1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 6, crazy: false });
            }
            for &x in &[503.85, 543.85, 583.85, 623.85, 663.85] {
                l.balls.push(BallSpawn { x, y: 155.85, dir_x: 1.0, dir_y: 1.0, size_idx: 4, room: 0, color: 6, crazy: false });
            }
            l
        }
        17 => {
            let mut l = default_level(17, 629, 150.0, 80.0);
            l.rooms = vec![(184.7, 509.3)];
            l.allowed_items = items_from_str("ooooooooooox");
            l.drop_chance_mod = 1; // 100% drop rate of Matrix Slow-Mo!
            l.balls = vec![
                BallSpawn { x: 337.5, y: 153.45, dir_x: -1.0, dir_y: 1.0, size_idx: 2, room: 0, color: 3, crazy: false },
                BallSpawn { x: 393.5, y: 201.45, dir_x: 1.0, dir_y: -1.0, size_idx: 0, room: 0, color: 2, crazy: false },
                BallSpawn { x: 289.5, y: 201.45, dir_x: -1.0, dir_y: -1.0, size_idx: 0, room: 0, color: 2, crazy: false },
            ];
            l
        }
        18 => {
            let mut l = default_level(18, 616, 125.0, 90.0);
            l.gravity = 0.01;
            l.allowed_items = items_from_str("xxxxxxxxxxxo");
            l.balls = vec![
                BallSpawn { x: 118.35, y: 151.2, dir_x: -1.0, dir_y: 1.0, size_idx: 1, room: 0, color: 4, crazy: false },
                BallSpawn { x: 302.35, y: 151.2, dir_x: -1.0, dir_y: 1.0, size_idx: 1, room: 0, color: 3, crazy: false },
                BallSpawn { x: 494.35, y: 151.2, dir_x: -1.0, dir_y: 1.0, size_idx: 1, room: 0, color: 2, crazy: false },
            ];
            l
        }
        19 => {
            let mut l = default_level(19, 554, 125.0, 90.0);
            l.gravity = 0.01;
            l.allowed_items = items_from_str("xxxxxxxxxxxo");
            for i in 1..=11 {
                l.balls.push(BallSpawn {
                    x: 50.0 + (i as f32) * 50.0,
                    y: 111.2,
                    dir_x: -1.0,
                    dir_y: 1.0,
                    size_idx: 3,
                    room: 0,
                    color: 1,
                    crazy: false,
                });
            }
            l
        }
        20 => {
            let mut l = default_level(20, 618, 125.0, 90.0);
            l.gravity = 0.01;
            l.rooms = vec![(7.3, 476.0), (483.0, 694.1)];
            l.dividers = vec![DividerDef { index: 1, kind: DividerKind::Barrier, x: 479.9, creeping: true }];
            l.allowed_items = items_from_str("xxxxxxxxoxxx");
            l.balls = vec![
                BallSpawn { x: 106.0, y: 127.2, dir_x: -1.0, dir_y: 1.0, size_idx: 0, room: 0, color: 1, crazy: false },
                BallSpawn { x: 589.45, y: 128.0, dir_x: 0.0, dir_y: 1.0, size_idx: 0, room: 1, color: 4, crazy: false },
            ];
            l
        }
        21 => {
            let mut l = default_level(21, 610, 80.0, 120.0);
            l.gravity = 0.01;
            l.survival_mode = true;
            l.rooms = vec![
                (7.3, 694.1),
                (7.3, 694.1),
                (7.3, 694.1),
                (-200.0, 900.0),
                (-200.0, 900.0),
                (-200.0, 900.0),
            ];
            l.allowed_items = items_from_str("xxxxoxxxxxoo");
            l
        }
        22 => {
            let mut l = default_level(22, 633, 1160.0, 905.0);
            l.gravity = 0.01;
            l.rise_entry = true;
            l.p1_spawn = (314.6, 391.05);
            l.p2_spawn = (351.4, 391.05);
            l.allowed_items = items_from_str("xoxooxoxooox");
            l.balls = vec![BallSpawn {
                x: 106.0, y: 127.2, dir_x: -1.0, dir_y: 1.0, size_idx: 0, room: 0, color: 1, crazy: true,
            }];
            l
        }
        _ => {
            // Level 23: Victory Room!
            let mut l = default_level(23, 624, 99999.0, 99999.0);
            l.allowed_items = items_from_str("xxxoxooooooo");
            l
        }
    }
}
