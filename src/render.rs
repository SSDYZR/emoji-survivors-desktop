//! 世界渲染（与网页版 src/render.ts 1:1 对应）
//! 坐标约定：主循环已把逻辑 960×540 视口映射到窗口；本模块把世界坐标平移到
//! 逻辑画布坐标（世界 - 相机左上角），与网页 ctx.translate(-camX, -camY) 等价。

use crate::assets::Assets;
use crate::config::*;
use crate::game::Game;
use crate::terrain::terrain_at;
use crate::types::*;
use macroquad::prelude::*;

const HP_BAR: Color = Color::from_rgba(0xe5, 0x48, 0x4d, 0xff);
const HP_BAR_BACK: Color = Color::from_rgba(0x3a, 0x2a, 0x2e, 0xff);
const OUTLINE: Color = Color::from_rgba(0x14, 0x14, 0x1c, 0xff);
const DAMAGE_COLOR: Color = Color::from_rgba(0xff, 0xd1, 0x66, 0xff);
const ZAP_COLOR: Color = Color::from_rgba(0xff, 0xc9, 0x3e, 0xff);
const WAVE_COLOR: Color = Color::from_rgba(0x7c, 0xb3, 0xff, 0xff);
const ZONE_COLOR: Color = Color::from_rgba(0x4a, 0x7a, 0x3a, 0xff);
const WALL_FILL: Color = Color::from_rgba(0x3e, 0x3e, 0x4a, 0xff);

fn rgb(c: [f32; 3], a: f32) -> Color {
    Color::new(c[0], c[1], c[2], a)
}

/// 精灵通用绘制：以给定点为中心，按 scale 缩放（像素感由 nearest 过滤保证）
fn draw_sprite(a: &Assets, name: &str, x: f32, y: f32, scale: f32, angle: f32, alpha: f32) {
    let t = a.tex(name);
    let size = t.size() * scale;
    let params = DrawTextureParams {
        dest_size: Some(size),
        rotation: angle,
        // macroquad 的 pivot 是【绝对屏幕坐标】；None 时默认取 dest 矩形中心，
        // 恰好等于本函数的逻辑中心 (x, y)。别传小坐标（如 size*0.5）——
        // 那会让旋转的精灵绕屏幕左上角转，视觉位置完全跑偏
        pivot: None,
        ..Default::default()
    };
    draw_texture_ex(&t, x - size.x * 0.5, y - size.y * 0.5, Color::new(1.0, 1.0, 1.0, alpha), params);
}

/// 底部椭圆阴影
fn draw_shadow(cx: f32, base_y: f32, width: f32) {
    draw_ellipse(cx, base_y, width * 0.5, width / 6.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
}

/// 逐砖绘制地形：幸存者模式按噪声生物群系；关卡模式用该关指定主题地面
fn draw_ground(game: &mut Game, a: &Assets, cam_x: f32, cam_y: f32, w: f32, h: f32) {
    let ts = TERRAIN_TILE_SIZE;
    let tx0 = (cam_x / ts).floor();
    let tx1 = ((cam_x + w) / ts).floor();
    let ty0 = (cam_y / ts).floor();
    let ty1 = ((cam_y + h) / ts).floor();
    let level_ground = game.level.as_ref().map(|lv| lv.def().ground);
    for ty in (ty0 as i32)..=(ty1 as i32) {
        for tx in (tx0 as i32)..=(tx1 as i32) {
            let tile = match level_ground {
                Some(g) => g,
                None => terrain_at(tx, ty, &mut game.terrain_cache),
            };
            let t = a.tex(tile.tile());
            draw_texture_ex(
                &t,
                tx as f32 * ts - cam_x,
                ty as f32 * ts - cam_y,
                WHITE,
                DrawTextureParams { dest_size: Some(vec2(ts, ts)), ..Default::default() },
            );
        }
    }
}

pub fn render_world(game: &mut Game, a: &Assets, cam: V2, w: f32, h: f32) {
    // 屏幕震动
    let mut cam_x = cam.x - w / 2.0;
    let mut cam_y = cam.y - h / 2.0;
    if game.shake > 0.0 {
        cam_x += macroquad::rand::gen_range(-0.5, 0.5) * game.shake;
        cam_y += macroquad::rand::gen_range(-0.5, 0.5) * game.shake;
    }

    draw_ground(game, a, cam_x, cam_y, w, h);
    draw_gems(game, a, cam_x, cam_y);
    draw_potions(game, a, cam_x, cam_y);
    draw_zones(game, cam_x, cam_y);
    draw_obstacles(game, a, cam_x, cam_y, w, h);
    draw_walls(game, cam_x, cam_y);
    draw_boss_telegraph(game, cam_x, cam_y);
    draw_orbs(game, a, cam_x, cam_y);
    draw_enemies(game, a, cam_x, cam_y, w, h);
    draw_projectiles(game, a, cam_x, cam_y);
    draw_balls(game, a, cam_x, cam_y);
    draw_e_bullets(game, cam_x, cam_y);
    draw_player(game, a, cam_x, cam_y);
    draw_particles(game, cam_x, cam_y);
    draw_zaps(game, cam_x, cam_y);
    draw_waves(game, cam_x, cam_y);
    draw_damage_numbers(game, a, cam_x, cam_y);

    // 恐惧：屏幕边缘泛紫（屏幕空间，不随震动偏移）
    if game.fear_t > 0.0 {
        let alpha = game.fear_t.min(1.0) * 0.3;
        let t = 26.0;
        let purple = Color::new(0.690, 0.420, 1.0, alpha);
        draw_rectangle(0.0, 0.0, w, t, purple);
        draw_rectangle(0.0, h - t, w, t, purple);
        draw_rectangle(0.0, 0.0, t, h, purple);
        draw_rectangle(w - t, 0.0, t, h, purple);
    }
}

fn draw_gems(game: &Game, a: &Assets, cx: f32, cy: f32) {
    for g in &game.gems {
        draw_sprite(a, "gem", g.pos.x - cx, g.pos.y - cy, 1.5, 0.0, 1.0);
    }
}

/// 血瓶：上下浮动吸引注意，不受磁吸需走过去捡
fn draw_potions(game: &Game, a: &Assets, cx: f32, cy: f32) {
    for po in &game.potions {
        draw_sprite(a, "potion", po.pos.x - cx, po.pos.y - cy + po.bob.sin() * 3.0, 1.5, 0.0, 1.0);
    }
}

/// 毒圈：半透明绿色圆，随剩余时间淡出
fn draw_zones(game: &Game, cx: f32, cy: f32) {
    for z in &game.zones {
        draw_circle(
            z.pos.x - cx,
            z.pos.y - cy,
            z.radius,
            Color::new(ZONE_COLOR.r, ZONE_COLOR.g, ZONE_COLOR.b, 0.1 + 0.3 * (z.life / 3.0).min(1.0)),
        );
    }
}

fn draw_obstacles(game: &mut Game, a: &Assets, cx: f32, cy: f32, w: f32, h: f32) {
    let margin = 80.0;
    // 关卡模式画竞技场静态障碍；幸存者模式按分块取
    let mut list = match &game.level {
        Some(_) => game.arena_obstacles.clone(),
        None => {
            let range = ((w.max(h) / 2.0 / OBSTACLE_CHUNK_SIZE).ceil() as i32) + 1;
            game.collect_visible_obstacles(cx + w / 2.0, cy + h / 2.0, range)
        }
    };
    list.retain(|o| o.x > cx - margin && o.x < cx + w + margin && o.y > cy - margin && o.y < cy + h + margin * 2.0);
    list.sort_by(|a2, b| a2.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
    for o in &list {
        let t = obstacle_type(o.kind);
        let img = a.tex(match o.kind {
            ObstacleKind::Tree => "tree",
            ObstacleKind::Rock => "rock",
            ObstacleKind::Bush => "bush",
            ObstacleKind::Wall => "wall",
            ObstacleKind::Pillar => "pillar",
        });
        let isize = img.size() * t.scale;
        draw_shadow(o.x - cx, o.y - cy - 2.0, isize.x * 0.7);
        // 锚点 = 底边中点
        draw_texture_ex(
            &img,
            o.x - cx - isize.x * 0.5,
            o.y - cy - isize.y,
            WHITE,
            DrawTextureParams { dest_size: Some(isize), ..Default::default() },
        );
    }
}

/// 竞技场：四周围墙（石砖带）+ 场外压暗（仅关卡模式）
fn draw_walls(game: &Game, cx: f32, cy: f32) {
    let Some(_lv) = &game.level else { return };
    let hw = CHALL_ARENA_W / 2.0;
    let hh = CHALL_ARENA_H / 2.0;
    let t = 24.0;
    let (ox, oy) = (-cx, -cy);
    // 场外压暗
    let dark = Color::new(0.0, 0.0, 0.0, 0.5);
    let big = 2000.0;
    draw_rectangle(-hw - t - big + ox, -hh - t - big + oy, (hw + t) * 2.0 + big * 2.0, big, dark);
    draw_rectangle(-hw - t - big + ox, hh + t + oy, (hw + t) * 2.0 + big * 2.0, big, dark);
    draw_rectangle(-hw - t - big + ox, -hh - t + oy, big, hh * 2.0 + t * 2.0, dark);
    draw_rectangle(hw + t + ox, -hh - t + oy, big, hh * 2.0 + t * 2.0, dark);
    // 墙体
    draw_rectangle(-hw - t + ox, -hh - t + oy, (hw + t) * 2.0, t, WALL_FILL);
    draw_rectangle(-hw - t + ox, hh + oy, (hw + t) * 2.0, t, WALL_FILL);
    draw_rectangle(-hw - t + ox, -hh + oy, t, hh * 2.0, WALL_FILL);
    draw_rectangle(hw + ox, -hh + oy, t, hh * 2.0, WALL_FILL);
    // 砖缝
    let mortar = Color::new(0.0, 0.0, 0.0, 0.35);
    let mut x = -hw - t;
    while x <= hw + t {
        draw_line(x + ox, -hh - t + oy, x + ox, -hh + oy, 2.0, mortar);
        draw_line(x + ox, hh + oy, x + ox, hh + t + oy, 2.0, mortar);
        x += 32.0;
    }
    let mut y = -hh - t;
    while y <= hh + t {
        draw_line(-hw - t + ox, y + oy, -hw + ox, y + oy, 2.0, mortar);
        draw_line(hw + ox, y + oy, hw + t + ox, y + oy, 2.0, mortar);
        y += 32.0;
    }
    // 内缘描边
    draw_rectangle_lines(-hw + ox, -hh + oy, CHALL_ARENA_W, CHALL_ARENA_H, 2.0, OUTLINE);
}

/// BOSS 冲刺预警：沿冲锋方向的红色警示块
fn draw_boss_telegraph(game: &Game, cx: f32, cy: f32) {
    let tele = Color::from_rgba(0xe5, 0x48, 0x4d, 0x8c);
    for e in &game.enemies {
        let Some(b) = &e.boss else { continue };
        if b.charge_t <= 0.0 {
            continue;
        }
        let d = b.charge_dir;
        for i in 1..=10 {
            draw_rectangle(
                e.pos.x + d.x * i as f32 * 26.0 - 3.0 - cx,
                e.pos.y + d.y * i as f32 * 26.0 - 3.0 - cy,
                6.0,
                6.0,
                tele,
            );
        }
    }
}

/// 环绕之球：按武器实例的相位绘制，位置计算与 Game::update_orb 一致
fn draw_orbs(game: &Game, a: &Assets, cx: f32, cy: f32) {
    let p = &game.player;
    for wp in &p.weapons {
        if wp.kind != WeaponKind::Orb {
            continue;
        }
        let wt = WeaponKind::Orb.def();
        let count = wt.orb_count as u32 + wp.extra_count;
        for i in 0..count {
            let ang = wp.angle + (i as f32 * std::f32::consts::PI * 2.0) / count as f32;
            let ox = p.pos.x + ang.cos() * wt.orbit_radius;
            let oy = p.pos.y + ang.sin() * wt.orbit_radius;
            draw_sprite(a, "orb", ox - cx, oy - cy, wt.scale, 0.0, 1.0);
        }
    }
}

fn draw_enemies(game: &Game, a: &Assets, cx: f32, cy: f32, w: f32, h: f32) {
    let margin = 60.0;
    for e in &game.enemies {
        // 离屏剔除
        if e.pos.x < cx - margin
            || e.pos.x > cx + w + margin
            || e.pos.y < cy - margin
            || e.pos.y > cy + h + margin
        {
            continue;
        }
        draw_shadow(e.pos.x - cx, e.pos.y - cy + e.radius * 0.9, e.radius * 2.0);
        // 幽灵：半透明 + 上下飘浮；恶魔引信点燃：急促闪烁预警
        let mut alpha = if e.hit_flash > 0.0 { 0.55 } else { 1.0 };
        let mut bob = 0.0;
        if e.etype == EnemyTypeId::Ghost {
            alpha *= 0.75;
            bob = (game.time * 3.0 + e.id as f32).sin() * 3.0;
        } else if e.fuse_left.is_some() {
            alpha = 0.45 + 0.55 * (e.fuse_left.unwrap() * 22.0).sin().abs();
        }
        if e.boss.is_some() && e.boss.as_ref().unwrap().cloak_t > 0.0 {
            alpha *= 0.15; // BOSS 隐身
        }
        draw_sprite(a, e.etype.def().sprite, e.pos.x - cx, e.pos.y - cy + bob, (e.radius * 2.0) / 16.0, 0.0, alpha);
        // 受伤后显示血条
        if e.hp < e.max_hp {
            let bar_w = e.radius * 2.0;
            let ratio = (e.hp / e.max_hp).max(0.0);
            draw_rectangle(e.pos.x - cx - bar_w / 2.0, e.pos.y - cy - e.radius - 10.0, bar_w, 4.0, HP_BAR_BACK);
            draw_rectangle(e.pos.x - cx - bar_w / 2.0, e.pos.y - cy - e.radius - 10.0, bar_w * ratio, 4.0, HP_BAR);
        }
    }
}

fn draw_projectiles(game: &Game, a: &Assets, cx: f32, cy: f32) {
    for pr in &game.projectiles {
        let wt = pr.kind.def();
        let mut angle = 0.0;
        if pr.kind == WeaponKind::Knife {
            // knife.png 刃朝右上（-45°），转到飞行方向需再转 θ+45°
            angle = pr.vel.y.atan2(pr.vel.x) + std::f32::consts::PI / 4.0;
        } else if pr.kind == WeaponKind::Boomerang {
            angle = pr.age * 12.0; // 高速自旋表现回旋感
        } else if pr.kind == WeaponKind::Axe {
            angle = pr.age * 15.0; // 战斧重旋
        }
        draw_sprite(a, wt.sprite, pr.pos.x - cx, pr.pos.y - cy, wt.scale, angle, 1.0);
    }
}

/// 浪子踢球：技能足球，按自旋滚动（贴地阴影跟随）
fn draw_balls(game: &Game, a: &Assets, cx: f32, cy: f32) {
    for b in &game.balls {
        draw_shadow(b.pos.x - cx, b.pos.y - cy + b.radius * 1.4, b.radius * 2.0);
        draw_sprite(a, "ball", b.pos.x - cx, b.pos.y - cy, skill_def(SkillKind::Ball).scale, b.spin, 1.0);
    }
}

/// BOSS 弹幕：8px 像素方块 + 深描边
fn draw_e_bullets(game: &Game, cx: f32, cy: f32) {
    for b in &game.e_bullets {
        let x = b.pos.x - cx - 4.0;
        let y = b.pos.y - cy - 4.0;
        draw_rectangle(x, y, 8.0, 8.0, rgb(b.color, 1.0));
        draw_rectangle_lines(x, y, 8.0, 8.0, 2.0, OUTLINE);
    }
}

fn draw_player(game: &Game, a: &Assets, cx: f32, cy: f32) {
    let p = &game.player;
    let ch = &CHARACTERS[game.char_index];
    draw_shadow(p.pos.x - cx, p.pos.y - cy + PLAYER_RADIUS * 0.9, PLAYER_RADIUS * 2.0);
    // 无敌帧闪烁（透明度方波）
    let blink = p.invuln > 0.0 && ((p.invuln * 20.0).floor() as i32) % 2 == 0;
    // 跑动动画：抬腿帧 / 过渡帧（复用立绘 + 1px 弹跳）交替；静止回立绘
    let mut sprite = ch.idle;
    let mut bob = 0.0f32;
    if p.moving {
        let frame = (p.run_phase.floor() as i32).rem_euclid(4);
        if frame == 0 {
            sprite = ch.run0;
        } else if frame == 2 {
            sprite = ch.run2;
        } else {
            bob = -1.0; // 过渡帧身体上抬，出弹跳感
        }
    }
    draw_sprite(a, sprite, p.pos.x - cx, p.pos.y - cy + bob - 8.0, 2.0, 0.0, if blink { 0.35 } else { 1.0 });
    // 磁吸范围提示（淡淡的圈）
    if p.stats.magnet_range_mul > 1.0 {
        draw_circle_lines(
            p.pos.x - cx,
            p.pos.y - cy,
            WEAPON_PICKUP_RANGE * p.stats.magnet_range_mul,
            2.0,
            Color::from_rgba(0x7c, 0xb3, 0xff, 0x26),
        );
    }
}

fn draw_particles(game: &Game, cx: f32, cy: f32) {
    for pt in &game.particles {
        draw_rectangle(
            pt.pos.x - cx - pt.size / 2.0,
            pt.pos.y - cy - pt.size / 2.0,
            pt.size,
            pt.size,
            rgb(pt.color, (pt.life / pt.max_life).clamp(0.0, 1.0)),
        );
    }
}

/// 闪电链弧光：亮黄折线，随剩余生命淡出（辉光省略——macroquad 无 shadowBlur）
fn draw_zaps(game: &Game, cx: f32, cy: f32) {
    for z in &game.zaps {
        let alpha = (z.life / 0.12).min(1.0);
        // 中点固定偏移做出锯齿感
        let mx = (z.from.x + z.to.x) / 2.0 + (z.from.y * 7919.0) % 13.0 - 6.0;
        let my = (z.from.y + z.to.y) / 2.0 + (z.from.x * 104729.0) % 13.0 - 6.0;
        let col = Color::new(ZAP_COLOR.r, ZAP_COLOR.g, ZAP_COLOR.b, alpha);
        draw_line(z.from.x - cx, z.from.y - cy, mx - cx, my - cy, 3.0, col);
        draw_line(mx - cx, my - cy, z.to.x - cx, z.to.y - cy, 3.0, col);
    }
}

/// 冲击波：从玩家位置扩散的淡出圆环
fn draw_waves(game: &Game, cx: f32, cy: f32) {
    for w in &game.waves {
        let t = w.age / 0.35;
        let alpha = 1.0 - t;
        let radius = w.max_radius.unwrap_or(skill_def(SkillKind::Shockwave).radius) * t;
        draw_circle_lines(w.x - cx, w.y - cy, radius, 4.0 * alpha + 1.0, Color::new(WAVE_COLOR.r, WAVE_COLOR.g, WAVE_COLOR.b, alpha));
    }
}

fn draw_damage_numbers(game: &Game, a: &Assets, cx: f32, cy: f32) {
    for d in &game.damage_numbers {
        let alpha = (d.life / 0.3).min(1.0);
        let text = format!("{}", d.value);
        let size = 12.0f32;
        let dim = measure_text(&text, Some(&a.font), size as u16, 1.0);
        let x = d.pos.x - cx - dim.width / 2.0;
        let y = d.pos.y - cy;
        // 硬阴影保持像素感
        let shadow = Color::new(0.0, 0.0, 0.0, 0.8 * alpha);
        a.text(&text, x + 1.0, y + 1.0, size, shadow);
        let color = match d.kind {
            DamageKind::Damage => DAMAGE_COLOR,
            DamageKind::Heal => Color::from_rgba(0x46, 0xa7, 0x58, 0xff),
        };
        a.text(&text, x, y, size, Color::new(color.r, color.g, color.b, alpha));
    }
}
