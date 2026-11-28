//! Emoji Survivors —— Rust 桌面版入口
//! 窗口 / 固定步长循环（DT=1/60）/ 960×540 逻辑分辨率等比缩放（黑边 letterbox）/
//! 截图自检（--screenshot 路径 [帧数]）与自动试玩（--autotest [步数] 路径）供自动化验证

// release 构建隐藏 Windows 控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use macroquad::prelude::*;

mod art_gen; // 自动生成（tools/extract-assets.mjs）：ART_BYTES 素材字节注册表
mod assets;
mod config;
mod game;
mod render;
mod rng;
mod save;
mod terrain;
mod types;
mod ui;

use assets::Assets;
use config::WeaponKind;
use game::{Game, KeyAction, StepInput};
use types::V2;

/// 逻辑分辨率（与网页版一致）
pub const LOGICAL_W: f32 = 960.0;
pub const LOGICAL_H: f32 = 540.0;
/// 固定步长：1/60 秒（与网页版 DT 一致）
pub const DT: f32 = 1.0 / 60.0;
/// 背景色 #1a1a24（与 Electron 版一致）
pub const BG: Color = Color::from_rgba(0x1a, 0x1a, 0x24, 0xff);

fn window_conf() -> Conf {
    Conf {
        window_title: "Emoji Survivors".to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        high_dpi: true,
        ..Default::default()
    }
}

/// 逻辑分辨率 → 屏幕像素的等比缩放与黑边偏移（每帧按当前窗口尺寸重算）
fn letterbox() -> (f32, f32, f32) {
    let (sw, sh) = (screen_width(), screen_height());
    let scale = (sw / LOGICAL_W).min(sh / LOGICAL_H);
    let ox = (sw - LOGICAL_W * scale) * 0.5;
    let oy = (sh - LOGICAL_H * scale) * 0.5;
    (scale, ox, oy)
}

/// 屏幕（逻辑画布）坐标换算：主循环相机把 0..960/0..540 映射到窗口，
/// 鼠标等屏幕输入按此换算回逻辑坐标
fn to_logical(px: f32, py: f32) -> V2 {
    let (scale, ox, oy) = letterbox();
    V2::new((px - ox) / scale, (py - oy) / scale)
}

/// 把当前画面存成 PNG（截图自检；macroquad 的 Image 无 save_png，借 image crate 编码）。
/// get_screen_data 读回的行序与窗口呈现上下相反：手动翻 y，让 PNG 与用户所见一致
fn save_screenshot(path: &str) {
    let img = get_screen_data();
    let (w, h) = (img.width as usize, img.height as usize);
    let stride = w * 4;
    let mut flipped = vec![0u8; img.bytes.len()];
    for row in 0..h {
        let src = (h - 1 - row) * stride;
        flipped[row * stride..(row + 1) * stride]
            .copy_from_slice(&img.bytes[src..src + stride]);
    }
    if let Some(out) = ::image::RgbaImage::from_raw(w as u32, h as u32, flipped) {
        let _ = out.save(path);
    }
}

/// 采集本渲染帧「刚按下」的键（对应网页 pressedQueue 的入队）
fn collect_pressed() -> Vec<KeyAction> {
    let mut out = Vec::new();
    for (code, ka) in [
        (KeyCode::Escape, KeyAction::Escape),
        (KeyCode::Enter, KeyAction::Enter),
        (KeyCode::Space, KeyAction::Space),
        (KeyCode::Q, KeyAction::KeyQ),
        (KeyCode::E, KeyAction::KeyE),
        (KeyCode::Key1, KeyAction::Digit1),
        (KeyCode::Key2, KeyAction::Digit2),
        (KeyCode::Key3, KeyAction::Digit3),
        (KeyCode::Key4, KeyAction::Digit4),
    ] {
        if is_key_pressed(code) {
            out.push(ka);
        }
    }
    out
}

/// 持续按住的方向键 → 归一化移动轴（对应网页 moveAxis）
fn move_axis() -> V2 {
    let x = (is_key_down(KeyCode::Right) || is_key_down(KeyCode::D)) as i32
        - (is_key_down(KeyCode::Left) || is_key_down(KeyCode::A)) as i32;
    let y = (is_key_down(KeyCode::Down) || is_key_down(KeyCode::S)) as i32
        - (is_key_down(KeyCode::Up) || is_key_down(KeyCode::W)) as i32;
    if x != 0 && y != 0 {
        const INV: f32 = std::f32::consts::FRAC_1_SQRT_2;
        return V2::new(x as f32 * INV, y as f32 * INV);
    }
    V2::new(x as f32, y as f32)
}

#[macroquad::main(window_conf)]
async fn main() {
    // 像素完美：所有纹理默认 nearest 采样
    set_default_filter_mode(FilterMode::Nearest);

    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").map(|i| {
        (
            args.get(i + 1).cloned().unwrap_or_else(|| "shot.png".into()),
            args.get(i + 2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(30usize),
        )
    });
    // 自动试玩：直接开局无输入跑 N 个逻辑步，其间升级自动选第 1 张卡，然后截图退出
    let autotest = args.iter().position(|a| a == "--autotest").map(|i| {
        (
            args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(600usize),
            args.get(i + 2).cloned().unwrap_or_else(|| "autotest.png".into()),
        )
    });

    let a = Assets::load();
    let stay = args.iter().any(|x| x == "--stay");
    let mut game = Game::new();
    let mut do_screenshot: Option<(String, usize)> = screenshot;

    // 场景模式：直接摆到指定页面/状态截图（自动化视觉验证）
    let show = args.iter().position(|x| x == "--show").map(|i| args[i + 1].clone());
    if let Some(name) = &show {
        let sim = |game: &mut Game, steps: usize, pressed: &[KeyAction]| {
            for _ in 0..steps {
                if game.state == types::GameState::LevelUp {
                    game.pick_upgrade(0);
                }
                let mut si = StepInput { pressed: pressed.to_vec(), axis: V2::ZERO };
                game.update(&mut si, DT);
            }
        };
        match name.as_str() {
            "menu" => {}
            "lobby-menu" => game.lobby_menu = true,
            "chars" => game.menu_page = game::MenuPage::Chars,
            "challenger" => game.menu_page = game::MenuPage::Challenger,
            "shop" => game.menu_page = game::MenuPage::Shop,
            "hud" => {
                game.start_run();
                sim(&mut game, 600, &[]);
            }
            "levelup" => {
                game.start_run();
                for _ in 0..8000 {
                    if game.state == types::GameState::LevelUp {
                        break;
                    }
                    let mut si = StepInput { pressed: Vec::new(), axis: V2::ZERO };
                    game.update(&mut si, DT);
                }
            }
            "pause" => {
                game.start_run();
                sim(&mut game, 120, &[]);
                sim(&mut game, 1, &[KeyAction::Escape]);
            }
            "dead" => {
                game.start_run();
                for _ in 0..12000 {
                    if game.state == types::GameState::Dead {
                        break;
                    }
                    // 升级面板会冻结世界：自动选卡让对局继续（偏向选生命，加速被围死）
                    if game.state == types::GameState::LevelUp {
                        game.pick_upgrade(3);
                        continue;
                    }
                    let mut si = StepInput { pressed: Vec::new(), axis: V2::ZERO };
                    game.update(&mut si, DT);
                }
            }
            "level1" => {
                game.start_level(0);
                sim(&mut game, 300, &[]);
            }
            "boss1" => {
                game.start_level(0);
                game.debug_god = true; // 无敌快进到 BOSS 战（静止玩家会被波次围杀）
                for _ in 0..8000 {
                    if let Some(lv) = &game.level {
                        if lv.phase == game::LevelPhase::Boss {
                            break;
                        }
                    }
                    let mut si = StepInput { pressed: Vec::new(), axis: V2::ZERO };
                    game.update(&mut si, DT);
                }
                sim(&mut game, 60, &[]); // BOSS 登场横幅还在窗口期内
            }
            "result" => {
                game.start_level(0);
                game.debug_god = true;
                sim(&mut game, 4600, &[]);
                game.debug_kill_boss();
                sim(&mut game, 10, &[]);
            }
            "bought" => {
                // 模拟购买流程：给金币 → 买武器/装备/消耗品 → 看挑战者页与武器栏
                game.coins = 500;
                game.buy_weapon(WeaponKind::Knife);
                game.buy_weapon(WeaponKind::Boomerang);
                game.buy_equip("armor");
                game.buy_equip("boots");
                game.buy_consumable("potion");
                game.buy_consumable("potion");
                game.menu_page = game::MenuPage::Challenger;
            }
            "result-fail" => {
                // 超时失败结算：进入第 1 关快进到超时
                game.start_level(0);
                sim(&mut game, 300 * 6 + 400, &[]);
            }
            _ => {}
        }
        do_screenshot = Some((format!("_tmp/show_{name}.png"), 3));
    }

    if let Some((steps, shot_path)) = autotest {
        game.start_run();
        for _ in 0..steps {
            if game.state == types::GameState::LevelUp {
                game.pick_upgrade(0);
            }
            let mut si = StepInput { pressed: Vec::new(), axis: V2::ZERO };
            game.update(&mut si, DT);
        }
        do_screenshot = Some((shot_path, 2));
    }

    let mut frames = 0usize;
    let mut accumulator = 0.0f32;

    loop {
        // ---- 采集输入（渲染帧一次）----
        let mut pressed = collect_pressed();
        let axis = move_axis();

        // ---- 固定步长逻辑更新（帧间隔设上限防死亡螺旋）----
        accumulator += get_frame_time().min(0.25);
        let mut first_step = true;
        while accumulator >= DT {
            let mut si = StepInput {
                // takePressedKeys 语义：按键队列只被首个逻辑步消费
                pressed: if first_step { std::mem::take(&mut pressed) } else { Vec::new() },
                axis,
            };
            game.update(&mut si, DT);
            first_step = false;
            accumulator -= DT;
        }

        // ---- 渲染（逻辑坐标系 960×540）----
        let (scale, ox, oy) = letterbox();
        let (sw, sh) = (screen_width(), screen_height());
        // macroquad 0.4.16 的 Camera2D 正 zoom 即「y 向下」约定（内部已做 GL y-flip 补偿）；
        // zoom.y 取负会多翻一次：窗口呈现上下颠倒，而 get_screen_data 读回恰好翻正，截图看不出
        let cam = Camera2D {
            zoom: vec2(2.0 * scale / sw, 2.0 * scale / sh),
            target: vec2(LOGICAL_W / 2.0, LOGICAL_H / 2.0),
            ..Default::default()
        };
        set_camera(&cam);
        clear_background(BG);

        // 关卡模式相机锁定竞技场中心；幸存者模式跟随玩家
        let cam_center = if game.level.is_some() { V2::ZERO } else { game.player.pos };
        render::render_world(&mut game, &a, cam_center, LOGICAL_W, LOGICAL_H);

        // UI 覆盖层（同逻辑坐标系）
        let mouse_pos = mouse_position();
        let mouse_l = to_logical(mouse_pos.0, mouse_pos.1);
        ui::render_ui(&game, &a, mouse_l, LOGICAL_W, LOGICAL_H);

        // 鼠标点击（渲染后处理：命中区域用的是本帧注册的最新布局）
        if is_mouse_button_pressed(MouseButton::Left) {
            if mouse_l.x >= 0.0 && mouse_l.x <= LOGICAL_W && mouse_l.y >= 0.0 && mouse_l.y <= LOGICAL_H {
                ui::handle_click(&mut game, mouse_l.x, mouse_l.y, LOGICAL_W, LOGICAL_H);
            }
        }

        // ---- 回默认相机：遮黑边（防内容溢出到黑边上）----
        set_default_camera();
        draw_rectangle(0.0, 0.0, sw, oy, BLACK);
        draw_rectangle(0.0, sh - oy, sw, oy, BLACK);
        draw_rectangle(0.0, oy, ox, sh - 2.0 * oy, BLACK);
        draw_rectangle(sw - ox, oy, ox, sh - 2.0 * oy, BLACK);

        // ---- 截图自检（--stay 时截完不退出，供真实窗口截屏工具抓取）----
        if let Some((path, at)) = &do_screenshot {
            if frames == *at {
                save_screenshot(path);
            }
            if frames > *at + 2 && !stay {
                std::process::exit(0);
            }
        }
        frames += 1;
        next_frame().await
    }
}
