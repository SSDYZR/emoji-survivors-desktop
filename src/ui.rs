//! UI 页面与 HUD（与网页版 src/ui.ts 1:1 对应）
//! 桌面版差异：无触屏控件/安全区（safe 恒为 0）、全屏按钮不画；
//! stepped 圆角裁切无 clip 实现 → 圆角盒退化为直角贴图 + 内描边（视觉简化，已记录文档）。

use crate::assets::Assets;
use crate::config::*;
use crate::game::{Game, MenuPage, PausePage};
use crate::types::{GameState, V2};
use macroquad::prelude::*;
use std::cell::RefCell;

// ===== 调色板（COLORS）=====
const TEXT: Color = Color::from_rgba(0xe8, 0xe8, 0xf0, 0xff);
const TEXT_DIM: Color = Color::from_rgba(0x9a, 0x9a, 0xac, 0xff);
const ACCENT: Color = Color::from_rgba(0x7c, 0xb3, 0xff, 0xff);
const DAMAGE_C: Color = Color::from_rgba(0xff, 0xd1, 0x66, 0xff);
const HP_BAR: Color = Color::from_rgba(0xe5, 0x48, 0x4d, 0xff);
const HP_BAR_BACK: Color = Color::from_rgba(0x3a, 0x2a, 0x2e, 0xff);
const XP_BAR: Color = Color::from_rgba(0x46, 0xa7, 0x58, 0xff);
const XP_BAR_BACK: Color = Color::from_rgba(0x28, 0x33, 0x2a, 0xff);
const OUTLINE: Color = Color::from_rgba(0x14, 0x14, 0x1c, 0xff);
const PANEL: Color = Color::from_rgba(0x14, 0x14, 0x1e, 0xeb); // rgba(20,20,30,0.92)
const BG_C: Color = Color::from_rgba(0x1a, 0x1a, 0x24, 0xff);
const CARVE: Color = Color::from_rgba(0x26, 0x26, 0x2c, 0xff); // 石板刻字深色
const WHITE: Color = Color::from_rgba(0xff, 0xff, 0xff, 0xff);
const STAR_LIT: Color = Color::from_rgba(0xff, 0xc9, 0x3e, 0xff);

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

// ===== 点击区域注册（对局升级卡 / 暂停菜单；大厅等页面用布局函数直判）=====
thread_local! {
    static CLICK_REGIONS: RefCell<Vec<(Rect, usize)>> = const { RefCell::new(Vec::new()) };
}

fn push_click_region(r: Rect, index: usize) {
    CLICK_REGIONS.with(|c| c.borrow_mut().push((r, index)));
}

/// 取走上一帧注册的点击区域（渲染帧清空，主循环点击事件按此命中）
pub fn take_click_regions() -> Vec<(Rect, usize)> {
    CLICK_REGIONS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 像素文字（基线语义 = 网页 textBaseline:'top'；硬阴影保像素感）
fn pixel_text(a: &Assets, text: &str, x: f32, y: f32, size: f32, color: Color, align: Align, shadow: bool) {
    let dim = measure_text(text, Some(&a.font), size as u16, 1.0);
    let dx = match align {
        Align::Left => x,
        Align::Center => x - dim.width / 2.0,
        Align::Right => x - dim.width,
    };
    let baseline = y + dim.offset_y; // 顶边对齐 y → 基线下移 offset_y
    if shadow {
        let sh = Color::new(0.0, 0.0, 0.0, 0.8);
        draw_text_ex(
            text,
            dx + 2.0,
            baseline + 2.0,
            TextParams { font: Some(&a.font), font_size: size as u16, color: sh, ..Default::default() },
        );
    }
    draw_text_ex(
        text,
        dx,
        baseline,
        TextParams { font: Some(&a.font), font_size: size as u16, color, ..Default::default() },
    );
}

/// 拉伸绘制素材到矩形（网页 drawImage(img, x, y, w, h)）
fn draw_img(a: &Assets, name: &str, x: f32, y: f32, w: f32, h: f32) {
    let t = a.tex(name);
    draw_texture_ex(&t, x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
}

/// 像素面板：直角 + 深色描边 + 切角（模拟像素圆角）
fn pixel_panel(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle_lines(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 2.0, OUTLINE);
    // 四角切 2px，出像素化的"圆角"
    draw_rectangle(x, y, 2.0, 2.0, BG_C);
    draw_rectangle(x + w - 2.0, y, 2.0, 2.0, BG_C);
    draw_rectangle(x, y + h - 2.0, 2.0, 2.0, BG_C);
    draw_rectangle(x + w - 2.0, y + h - 2.0, 2.0, 2.0, BG_C);
}

/// 分段像素条（HP/经验），每格 6px 宽 + 1px 缝
fn pixel_bar(x: f32, y: f32, w: f32, h: f32, ratio: f32, fill: Color, back: Color) {
    let seg = 7.0; // 6px 实 + 1px 缝
    let segs = (w / seg).floor() as i32;
    let lit = (segs as f32 * ratio.clamp(0.0, 1.0)).round() as i32;
    for i in 0..segs {
        draw_rectangle(x + i as f32 * seg, y, seg - 1.0, h, if i < lit { fill } else { back });
    }
    draw_rectangle_lines(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 2.0, OUTLINE);
}

/// 圆角选择框：贴图铺满 + 深色内描边（网页的阶梯圆角裁切在此退化为直角）
fn draw_rounded_box(a: &Assets, x: f32, y: f32, w: f32, h: f32, tex: &str, selected: bool) {
    draw_img(a, tex, x, y, w, h);
    if selected {
        draw_rectangle(x, y, w, h, Color::new(ACCENT.r, ACCENT.g, ACCENT.b, 0.12));
    }
    draw_rectangle_lines(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 2.0, Color::new(0.0, 0.0, 0.0, 0.6));
}

/// 像素菱形星（进度/结算通用）：lit=金色，否则深色空槽
fn draw_diamond(x: f32, y: f32, size: f32, lit: bool) {
    draw_rectangle(
        x - size / 2.0,
        y - size / 2.0,
        size,
        size,
        if lit { STAR_LIT } else { Color::from_rgba(0x14, 0x14, 0x1e, 0x99) },
    );
    draw_rectangle_lines(x - size / 2.0, y - size / 2.0, size, size, 2.0, OUTLINE);
}

fn dim_screen(w: f32, h: f32, alpha: f32) {
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, alpha));
}

struct BtnOpts<'a> {
    pulse: f32,
    sub: Option<&'a str>,
    disabled: bool,
    label_size: f32,
    wood: bool,
}

impl Default for BtnOpts<'_> {
    fn default() -> Self {
        BtnOpts { pulse: 0.0, sub: None, disabled: false, label_size: 12.0, wood: true }
    }
}

/// 像素按钮：木牌打底 + 悬停高亮 + 标签（可带副标签/禁用态）；注册点击区域
fn pixel_button(a: &Assets, mouse: V2, x: f32, y: f32, w: f32, h: f32, label: &str, index: usize, opts: BtnOpts) {
    let hover = !opts.disabled && Rect::new(x, y, w, h).contains(mouse.x, mouse.y);
    if opts.wood {
        // 原木牌打底：木纹贴图拉伸铺满，四边切 2px 露出木框
        draw_img(a, "wood_btn", x, y, w, h);
        draw_rectangle(x, y, 2.0, 2.0, OUTLINE);
        draw_rectangle(x + w - 2.0, y, 2.0, 2.0, OUTLINE);
        draw_rectangle(x, y + h - 2.0, 2.0, 2.0, OUTLINE);
        draw_rectangle(x + w - 2.0, y + h - 2.0, 2.0, 2.0, OUTLINE);
    } else {
        pixel_panel(x, y, w, h);
    }
    let glow = if opts.disabled { 0.0 } else if hover { 1.0 } else { opts.pulse };
    if glow > 0.0 {
        // 悬停=强调色，脉冲呼吸=暖光
        let base = if hover { ACCENT } else { DAMAGE_C };
        let alpha = if hover { 0.22 } else { 0.06 + 0.08 * glow };
        draw_rectangle(x + 2.0, y + 2.0, w - 4.0, h - 4.0, Color::new(base.r, base.g, base.b, alpha));
    }
    if opts.disabled {
        draw_rectangle(x + 2.0, y + 2.0, w - 4.0, h - 4.0, Color::from_rgba(0x14, 0x14, 0x1c, 0x8c));
    }
    // 描边：只有悬停才亮强调色，其余恒为深色
    let stroke = if opts.disabled {
        OUTLINE
    } else if hover {
        ACCENT
    } else {
        Color::new(0.0, 0.0, 0.0, 0.6)
    };
    draw_rectangle_lines(x + 3.0, y + 3.0, w - 6.0, h - 6.0, 2.0, stroke);

    let label_color = if opts.disabled { TEXT_DIM } else if hover { ACCENT } else { TEXT };
    match opts.sub {
        Some(sub) => {
            pixel_text(a, label, x + w / 2.0, y + h / 2.0 - 18.0, opts.label_size, label_color, Align::Center, !opts.disabled);
            pixel_text(a, sub, x + w / 2.0, y + h / 2.0 + 8.0, 12.0, if opts.disabled { TEXT_DIM } else { DAMAGE_C }, Align::Center, !opts.disabled);
        }
        None => {
            pixel_text(a, label, x + w / 2.0, y + h / 2.0 - 6.0, opts.label_size, label_color, Align::Center, true);
        }
    }
    if !opts.disabled {
        push_click_region(Rect::new(x, y, w, h), index);
    }
}

// ===== 布局函数（与网页同名同参，safe 恒 0）=====

/// 大厅右侧三按钮矩形：0=幸存者模式 1=角色中心 2=挑战者模式
pub fn lobby_rects(w: f32, h: f32) -> [Rect; 3] {
    let btn_w = 252.0;
    let btn_h = 64.0;
    let gap = 22.0;
    let x = w - btn_w - 64.0;
    let y0 = h * 0.3;
    std::array::from_fn(|i| Rect::new(x, y0 + i as f32 * (btn_h + gap), btn_w, btn_h))
}

/// 角色选择页：4 张角色卡 + 返回按钮
pub fn char_select_rects(w: f32, h: f32) -> ([Rect; 4], Rect) {
    let card_w = 160.0;
    let card_h = 190.0;
    let gap = 16.0;
    let total_w = CHARACTERS.len() as f32 * card_w + (CHARACTERS.len() - 1) as f32 * gap;
    let x0 = w / 2.0 - total_w / 2.0;
    let y = h * 0.32;
    let cards = std::array::from_fn(|i| Rect::new(x0 + i as f32 * (card_w + gap), y, card_w, card_h));
    (cards, Rect::new(w / 2.0 - 80.0, y + card_h + 28.0, 160.0, 44.0))
}

/// 死亡/结算界面两个按钮矩形：0=再来一局 1=返回大厅
pub fn death_rects(w: f32, h: f32) -> [Rect; 2] {
    let btn_w = 200.0;
    let btn_h = 48.0;
    let y = h * 0.62;
    [Rect::new(w / 2.0 - btn_w - 12.0, y, btn_w, btn_h), Rect::new(w / 2.0 + 12.0, y, btn_w, btn_h)]
}

/// 大厅左上像素齿轮菜单图标
pub fn lobby_menu_icon_rect() -> Rect {
    Rect::new(12.0, 12.0, 40.0, 40.0)
}

/// 大厅菜单面板三按钮：0=屏幕震动 1=伤害数字 2=返回
pub fn lobby_menu_rects(w: f32, h: f32) -> [Rect; 3] {
    let btn_w = 240.0;
    let btn_h = 48.0;
    let gap = 14.0;
    let y0 = h / 2.0 - 72.0;
    std::array::from_fn(|i| Rect::new(w / 2.0 - btn_w / 2.0, y0 + i as f32 * (btn_h + gap), btn_w, btn_h))
}

/// 暂停/设置菜单三个按钮（两页共用布局）
pub fn pause_rects(w: f32, h: f32) -> [Rect; 3] {
    let btn_w = 240.0;
    let btn_h = 48.0;
    let gap = 14.0;
    let y0 = h * 0.3;
    std::array::from_fn(|i| Rect::new(w / 2.0 - btn_w / 2.0, y0 + i as f32 * (btn_h + gap), btn_w, btn_h))
}

/// 挑战者模式页布局（竖向自适应，关卡卡不与底部按钮重叠）
pub struct ChallengerRects {
    pub title_y: f32,
    pub sub_y: f32,
    pub char_r: Rect,
    pub equip: Rect,
    pub weapon_bar: Rect,
    pub levels: Vec<Rect>,
    pub back: Rect,
    pub shop: Rect,
}

pub fn challenger_rects(w: f32, h: f32) -> ChallengerRects {
    let title_y = (h * 0.05).max(14.0);
    let sub_y = title_y + 34.0;
    let panel_w = 280.0;
    let panel_h = 184.0;
    let panel_gap = 24.0;
    let char_w = 96.0;
    let total_w = panel_w + char_w + panel_gap;
    let x0 = w / 2.0 - total_w / 2.0;
    // 高度不足时整体上移（最多压到标题区下方），高视口保持 0.24h 原布局
    let y0 = (sub_y + 22.0).max((h * 0.24).min(h - 58.0 - 12.0 - (panel_h + 26.0 + 48.0 + 30.0 + 104.0)));
    let wb_slot = 48.0;
    let wb_gap = 14.0;
    let wb_w = wb_slot * CHALL.weapon_cap as f32 + wb_gap * (CHALL.weapon_cap - 1) as f32;
    let wb_y = y0 + panel_h + 26.0;
    let lv_gap = 12.0;
    // 关卡卡宽度自适应
    let card_w = ((w - 24.0 - (CHALL_LEVELS.len() - 1) as f32 * lv_gap) / CHALL_LEVELS.len() as f32).floor().clamp(96.0, 150.0);
    let card_h = 104.0;
    let lv_y = wb_y + wb_slot + 30.0;
    let lv_total = CHALL_LEVELS.len() as f32 * card_w + (CHALL_LEVELS.len() - 1) as f32 * lv_gap;
    ChallengerRects {
        title_y,
        sub_y,
        char_r: Rect::new(x0, y0, char_w, panel_h),
        equip: Rect::new(x0 + char_w + panel_gap, y0, panel_w, panel_h),
        weapon_bar: Rect::new(w / 2.0 - wb_w / 2.0, wb_y, wb_w, wb_slot),
        levels: (0..CHALL_LEVELS.len())
            .map(|i| Rect::new(w / 2.0 - lv_total / 2.0 + i as f32 * (card_w + lv_gap), lv_y, card_w, card_h))
            .collect(),
        back: Rect::new(w / 2.0 - 172.0, h - 58.0, 160.0, 44.0),
        shop: Rect::new(w / 2.0 + 12.0, h - 58.0, 160.0, 44.0),
    }
}

/// 关卡内消耗品栏矩形（1/2/3 键或点击），与 HUD 绘制一致
pub fn consumable_rects(h: f32) -> [Rect; 3] {
    let c_slot = 44.0;
    let pad = 12.0;
    std::array::from_fn(|i| Rect::new(pad + i as f32 * (c_slot + 10.0), h - 66.0, c_slot, c_slot))
}

pub struct ShopItemRect {
    pub rect: Rect,
    pub kind: ShopItemKind,
    pub id: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ShopItemKind {
    Weapon(WeaponKind),
    Equip,
    Consumable,
}

/// 商店页布局：三列商品（武器/装备/消耗品）+ 返回
pub struct ShopRects {
    pub title_y: f32,
    pub sub_y: f32,
    pub cols: [(f32, f32); 3], // (x, w)
    pub items: Vec<ShopItemRect>,
    pub back: Rect,
}

pub fn shop_rects(w: f32, h: f32) -> ShopRects {
    let title_y = (h * 0.05).max(12.0);
    let sub_y = title_y + 40.0;
    let col_gap = 20.0;
    // 列宽自适应；行高自适应：武器列 6 行必须完整排在返回按钮上方
    let col_w = ((w - 24.0 - col_gap * 2.0) / 3.0).floor().clamp(190.0, 356.0);
    let row_gap = 8.0;
    let first_y = sub_y + 52.0;
    let avail_h = h - 58.0 - 12.0 - first_y;
    let row_h = ((avail_h - 5.0 * row_gap) / 6.0).floor().clamp(50.0, 64.0);
    let x0 = w / 2.0 - (col_w * 3.0 + col_gap * 2.0) / 2.0;
    let cols: [(f32, f32); 3] = [(x0, col_w), (x0 + col_w + col_gap, col_w), (x0 + (col_w + col_gap) * 2.0, col_w)];
    let mut items = Vec::new();
    for (ri, kind) in WeaponKind::ALL.into_iter().enumerate() {
        items.push(ShopItemRect {
            rect: Rect::new(cols[0].0, first_y + ri as f32 * (row_h + row_gap), col_w, row_h),
            kind: ShopItemKind::Weapon(kind),
            id: kind.key(),
        });
    }
    for (ri, eq) in CHALL.equips.iter().enumerate() {
        items.push(ShopItemRect {
            rect: Rect::new(cols[1].0, first_y + ri as f32 * (row_h + row_gap), col_w, row_h),
            kind: ShopItemKind::Equip,
            id: eq.id,
        });
    }
    for (ri, c) in CHALL.consumables.iter().enumerate() {
        items.push(ShopItemRect {
            rect: Rect::new(cols[2].0, first_y + ri as f32 * (row_h + row_gap), col_w, row_h),
            kind: ShopItemKind::Consumable,
            id: c.id,
        });
    }
    ShopRects { title_y, sub_y, cols, items, back: Rect::new(w / 2.0 - 80.0, h - 58.0, 160.0, 44.0) }
}

// ===== 页面绘制 =====

pub fn render_ui(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    CLICK_REGIONS.with(|c| c.borrow_mut().clear());
    if game.state == GameState::Menu {
        draw_menu(game, a, mouse, w, h);
        return;
    }
    draw_hud(game, a, w, h);
    if game.state == GameState::LevelUp {
        draw_level_up(game, a, mouse, w, h);
    }
    if game.state == GameState::Paused {
        draw_pause_screen(game, a, mouse, w, h);
    }
    if game.state == GameState::Dead {
        draw_death_screen(game, a, mouse, w, h);
    }
    if game.state == GameState::Result {
        draw_result(game, a, mouse, w, h);
    }
}

/// 关卡结算页：通关星级 / 失败提示 + 重试与返回
fn draw_result(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    dim_screen(w, h, 0.65);
    let r = game.last_result.as_ref().unwrap();
    let mins = (r.time / 60.0).floor();
    let secs = (r.time % 60.0).floor();

    if r.win {
        pixel_text(a, "通 关 ！", w / 2.0, h * 0.16, 48.0, ACCENT, Align::Center, true);
        for s in 0..3i32 {
            draw_diamond(w / 2.0 + (s - 1) as f32 * 44.0, h * 0.32, 26.0, s < r.stars as i32);
        }
        pixel_text(a, &format!("用时 {mins}:{secs:02}"), w / 2.0, h * 0.42, 12.0, TEXT, Align::Center, true);
        if r.reward > 0 {
            let tag = if r.first_clear {
                if r.stars == 3 { "首通 + 三星奖励" } else { "首通奖励" }
            } else {
                "重复通关 20%"
            };
            pixel_text(a, &format!("获得金币 +{}（{tag}）", r.reward), w / 2.0, h * 0.48, 12.0, DAMAGE_C, Align::Center, true);
        }
    } else {
        pixel_text(a, "挑 战 失 败", w / 2.0, h * 0.2, 48.0, HP_BAR, Align::Center, true);
        pixel_text(a, &format!("用时 {mins}:{secs:02} · 回商店强化再来"), w / 2.0, h * 0.36, 12.0, TEXT, Align::Center, true);
    }

    let btns = death_rects(w, h);
    pixel_button(a, mouse, btns[0].x, btns[0].y, btns[0].w, btns[0].h, "再 试 一 次", 0, BtnOpts::default());
    pixel_button(a, mouse, btns[1].x, btns[1].y, btns[1].w, btns[1].h, "返 回 选 关", 1, BtnOpts::default());
    pixel_text(a, "回车 重试 · Esc 返回选关", w / 2.0, btns[0].y + btns[0].h + 14.0, 12.0, TEXT_DIM, Align::Center, true);
}

/// 大厅：独立草地背景画铺满 + 左侧角色立绘 + 右侧三按钮
fn draw_menu(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    match game.menu_page {
        MenuPage::Chars => return draw_char_select(game, a, mouse, w, h),
        MenuPage::Challenger => return draw_challenger(game, a, mouse, w, h),
        MenuPage::Shop => return draw_shop(game, a, mouse, w, h),
        MenuPage::Main => {}
    }
    // 背景画：等比放大 cover 铺满，居中裁切
    let bg = a.tex("lobby_bg");
    let bsize = bg.size();
    let scale = (w / bsize.x).max(h / bsize.y);
    let dw = bsize.x * scale;
    let dh = bsize.y * scale;
    draw_texture_ex(&bg, (w - dw) / 2.0, (h - dh) / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(dw, dh)), ..Default::default() });
    // 右侧按钮区下方轻微压暗，保证可读性
    draw_rectangle(w - 340.0, 0.0, 340.0, h, Color::new(0.0, 0.0, 0.0, 0.28));

    // 顶右金币记录
    let coin_label = game.coins.to_string();
    let coin_dim = measure_text(&coin_label, Some(&a.font), 24, 1.0);
    let coin_size = 28.0;
    let coin_right = w - 20.0;
    let coin_y = 14.0;
    draw_img(a, "coin", coin_right - coin_dim.width - coin_size - 6.0, coin_y - 2.0, coin_size, coin_size);
    pixel_text(a, &coin_label, coin_right, coin_y, 24.0, DAMAGE_C, Align::Right, true);

    let cx = w * 0.34;
    // LOGO（左上）
    pixel_text(a, "EMOJI", cx, h * 0.1, 48.0, TEXT, Align::Center, true);
    pixel_text(a, "SURVIVORS", cx, h * 0.1 + 54.0, 48.0, ACCENT, Align::Center, true);
    pixel_text(a, "—— 像 素 幸 存 者 ——", cx, h * 0.1 + 112.0, 12.0, TEXT_DIM, Align::Center, true);

    // 当前角色立绘（站在小径上，×3 放大保持像素锐利）
    let ch = &CHARACTERS[game.char_index];
    draw_img(a, ch.idle, cx - 36.0, h * 0.52, 72.0, 72.0);
    pixel_text(a, ch.name, cx, h * 0.52 + 80.0, 12.0, TEXT, Align::Center, true);
    pixel_text(a, "当前角色", cx, h * 0.52 + 96.0, 12.0, TEXT_DIM, Align::Center, true);

    // 右侧三按钮（原木牌）
    let rects = lobby_rects(w, h);
    pixel_button(a, mouse, rects[0].x, rects[0].y, rects[0].w, rects[0].h, "幸存者模式", 0, BtnOpts {
        pulse: (game.menu_time * 4.0).sin().mul_add(0.5, 0.5),
        sub: Some("当前开放 · 开始游戏"),
        label_size: 24.0,
        ..Default::default()
    });
    pixel_button(a, mouse, rects[1].x, rects[1].y, rects[1].w, rects[1].h, "角色中心", 1, BtnOpts { label_size: 24.0, sub: Some("更换角色外观"), ..Default::default() });
    pixel_button(a, mouse, rects[2].x, rects[2].y, rects[2].w, rects[2].h, "挑战者模式", 2, BtnOpts { label_size: 24.0, sub: Some("金币装备 · BOSS 关卡"), ..Default::default() });

    // 左上像素齿轮菜单图标
    let icon_r = lobby_menu_icon_rect();
    draw_rectangle(icon_r.x, icon_r.y, icon_r.w, icon_r.h, Color::from_rgba(0x14, 0x14, 0x1e, 0xcc));
    let stroke = if icon_r.contains(mouse.x, mouse.y) { ACCENT } else { Color::new(1.0, 1.0, 1.0, 0.4) };
    draw_rectangle_lines(icon_r.x + 1.0, icon_r.y + 1.0, icon_r.w - 2.0, icon_r.h - 2.0, 2.0, stroke);
    draw_img(a, "gear", icon_r.x + 4.0, icon_r.y + 4.0, 32.0, 32.0);

    // 大厅菜单面板：设置开关
    if game.lobby_menu {
        dim_screen(w, h, 0.55);
        let panel = Rect::new(w / 2.0 - 160.0, h / 2.0 - 136.0, 320.0, 272.0);
        pixel_panel(panel.x, panel.y, panel.w, panel.h);
        pixel_text(a, "菜 单", w / 2.0, panel.y + 18.0, 24.0, ACCENT, Align::Center, true);
        let mrects = lobby_menu_rects(w, h);
        pixel_button(a, mouse, mrects[0].x, mrects[0].y, mrects[0].w, mrects[0].h, &format!("屏幕震动：{}", if game.settings.shake { "开" } else { "关" }), 0, BtnOpts::default());
        pixel_button(a, mouse, mrects[1].x, mrects[1].y, mrects[1].w, mrects[1].h, &format!("伤害数字：{}", if game.settings.damage_numbers { "开" } else { "关" }), 1, BtnOpts::default());
        pixel_button(a, mouse, mrects[2].x, mrects[2].y, mrects[2].w, mrects[2].h, "返 回", 2, BtnOpts::default());
        pixel_text(a, "Esc 关闭", w / 2.0, panel.y + panel.h - 26.0, 12.0, TEXT_DIM, Align::Center, true);
    }

    // 最佳纪录（左下）
    if game.best_time > 0.0 || game.best_kills > 0 {
        let mins = (game.best_time / 60.0).floor();
        let secs = (game.best_time % 60.0).floor();
        pixel_text(a, &format!("最佳存活 {mins}:{secs:02} · 最佳击杀 {}", game.best_kills), 48.0, h - 44.0, 12.0, DAMAGE_C, Align::Left, true);
    }
    pixel_text(a, "v0.1 · EMOJI SURVIVORS", w - 24.0, h - 44.0, 12.0, TEXT_DIM, Align::Right, true);
}

/// 角色选择页：草木色背景 + 草木纹卡片 + 返回
fn draw_char_select(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    let bg = a.tex("select_bg");
    let bsize = bg.size();
    let scale = (w / bsize.x).max(h / bsize.y);
    draw_texture_ex(&bg, (w - bsize.x * scale) / 2.0, (h - bsize.y * scale) / 2.0, WHITE, DrawTextureParams { dest_size: Some(bsize * scale), ..Default::default() });
    let (cards, back) = char_select_rects(w, h);

    pixel_text(a, "角 色 中 心", w / 2.0, h * 0.14, 24.0, ACCENT, Align::Center, true);
    pixel_text(a, "点击卡片 或按 1~4（当前角色会保存）", w / 2.0, h * 0.14 + 34.0, 12.0, TEXT, Align::Center, true);

    for (i, ch) in CHARACTERS.iter().enumerate() {
        let r = cards[i];
        let selected = i == game.char_index;
        draw_rounded_box(a, r.x, r.y, r.w, r.h, "wood_btn", selected);

        draw_img(a, ch.idle, r.x + r.w / 2.0 - 24.0, r.y + 20.0, 48.0, 48.0);
        pixel_text(a, ch.name, r.x + r.w / 2.0, r.y + 80.0, 12.0, if selected { ACCENT } else { TEXT }, Align::Center, true);
        // 初始武器提示
        let start_wt = ch.start_weapon.def();
        draw_img(a, start_wt.sprite, r.x + r.w / 2.0 - 26.0, r.y + 104.0, 12.0, 12.0);
        pixel_text(a, &format!("初始·{}", start_wt.name), r.x + r.w / 2.0 - 10.0, r.y + 105.0, 12.0, TEXT, Align::Left, false);
        pixel_text(a, &format!("[{}]", i + 1), r.x + r.w / 2.0, r.y + 128.0, 12.0, TEXT_DIM, Align::Center, true);
        if selected {
            pixel_text(a, "使用中", r.x + r.w / 2.0, r.y + 152.0, 12.0, DAMAGE_C, Align::Center, true);
        }
    }

    pixel_button(a, mouse, back.x, back.y, back.w, back.h, "返 回", 2, BtnOpts::default());
}

/// 挑战者模式页：角色立绘 + 装备槽 + 武器栏 + 关卡卡 + 商店/返回
fn draw_challenger(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    let bg = a.tex("select_bg");
    let bsize = bg.size();
    let scale = (w / bsize.x).max(h / bsize.y);
    draw_texture_ex(&bg, (w - bsize.x * scale) / 2.0, (h - bsize.y * scale) / 2.0, WHITE, DrawTextureParams { dest_size: Some(bsize * scale), ..Default::default() });

    let rects = challenger_rects(w, h);
    pixel_text(a, "挑 战 者 模 式", w / 2.0, rects.title_y, 36.0, ACCENT, Align::Center, true);
    pixel_text(a, "消耗幸存者模式获得的金币购买装备 · 挑战 BOSS 关卡", w / 2.0, rects.sub_y, 12.0, TEXT, Align::Center, true);

    // 当前角色立绘
    let ch = &CHARACTERS[game.char_index];
    let cx = rects.char_r.x + rects.char_r.w / 2.0;
    draw_rounded_box(a, rects.char_r.x + 8.0, rects.char_r.y + 12.0, rects.char_r.w - 16.0, rects.char_r.h - 24.0, "wood_btn", false);
    draw_img(a, ch.idle, cx - 33.0, rects.char_r.y + 30.0, 66.0, 66.0);
    pixel_text(a, ch.name, cx, rects.char_r.y + 104.0, 12.0, TEXT, Align::Center, true);
    pixel_text(a, "当前角色", cx, rects.char_r.y + 122.0, 12.0, TEXT_DIM, Align::Center, true);

    // 装备面板：4 个槽位与 CHALL.equips 一一对应
    draw_rounded_box(a, rects.equip.x, rects.equip.y, rects.equip.w, rects.equip.h, "wood_btn", false);
    pixel_text(a, "装 备", rects.equip.x + rects.equip.w / 2.0, rects.equip.y + 16.0, 24.0, ACCENT, Align::Center, true);
    let slot = 48.0;
    let slot_gap = 14.0;
    let grid_w = slot * 2.0 + slot_gap;
    let gx = rects.equip.x + rects.equip.w / 2.0 - grid_w / 2.0;
    let gy = rects.equip.y + 54.0;
    for (i, eq) in CHALL.equips.iter().enumerate() {
        let sx = gx + (i % 2) as f32 * (slot + slot_gap);
        let sy = gy + (i / 2) as f32 * (slot + slot_gap);
        let tier_idx = game.chall.equips.get(eq.id).copied();
        let owned = tier_idx.is_some();
        draw_rectangle(sx, sy, slot, slot, if owned { Color::from_rgba(0x1e, 0x1a, 0x14, 0xb8) } else { Color::from_rgba(0x14, 0x14, 0x1e, 0xb8) });
        draw_rectangle_lines(sx + 1.0, sy + 1.0, slot - 2.0, slot - 2.0, 2.0, if owned { DAMAGE_C } else { Color::new(0.0, 0.0, 0.0, 0.6) });
        if let Some(t) = tier_idx {
            draw_img(a, eq.art, sx + slot / 2.0 - 11.0, sy + 4.0, 22.0, 22.0);
            pixel_text(a, eq.tiers[t].name, sx + slot / 2.0, sy + slot - 16.0, 12.0, TEXT, Align::Center, false);
        } else {
            pixel_text(a, "空", sx + slot / 2.0, sy + slot / 2.0 - 6.0, 12.0, TEXT_DIM, Align::Center, false);
        }
    }
    pixel_text(a, "装备在商店购买", rects.equip.x + rects.equip.w / 2.0, gy + slot * 2.0 + slot_gap + 10.0, 12.0, TEXT_DIM, Align::Center, true);

    // 武器栏：已购武器按购买顺序摆放
    pixel_text(a, "武 器 栏", w / 2.0, rects.weapon_bar.y - 22.0, 12.0, TEXT, Align::Center, true);
    for i in 0..CHALL.weapon_cap {
        let sx = rects.weapon_bar.x + i as f32 * (slot + slot_gap);
        draw_rectangle(sx, rects.weapon_bar.y, slot, slot, Color::from_rgba(0x14, 0x14, 0x1e, 0xc7));
        draw_rectangle_lines(sx + 1.0, rects.weapon_bar.y + 1.0, slot - 2.0, slot - 2.0, 2.0, Color::new(0.0, 0.0, 0.0, 0.6));
        match game.chall.weapons.get(i) {
            Some(&kind) => draw_img(a, kind.def().sprite, sx + 8.0, rects.weapon_bar.y + 8.0, 32.0, 32.0),
            None => pixel_text(a, "空", sx + slot / 2.0, rects.weapon_bar.y + slot / 2.0 - 6.0, 12.0, TEXT_DIM, Align::Center, false),
        }
    }
    if game.chall.weapons.is_empty() {
        pixel_text(a, "在商店购买武器", rects.weapon_bar.x + rects.weapon_bar.w + 16.0, rects.weapon_bar.y + 18.0, 12.0, TEXT_DIM, Align::Left, false);
    }

    // 关卡选择：解锁状态 + 最佳星级，锁定卡置灰
    pixel_text(a, "挑 战 关 卡", w / 2.0, rects.levels[0].y - 34.0, 24.0, TEXT, Align::Center, true);
    for (i, def) in CHALL_LEVELS.iter().enumerate() {
        let r = rects.levels[i];
        let unlocked = i == 0 || game.progress.contains_key(&(i - 1));
        draw_rounded_box(a, r.x, r.y, r.w, r.h, "wood_btn", false);
        if unlocked {
            pixel_text(a, &format!("第 {} 关", i + 1), r.x + r.w / 2.0, r.y + 12.0, 24.0, TEXT, Align::Center, true);
            pixel_text(a, def.boss_name, r.x + r.w / 2.0, r.y + 44.0, 12.0, TEXT_DIM, Align::Center, true);
            let stars = game.progress.get(&i).copied().unwrap_or(0);
            for s in 0..3i32 {
                draw_diamond(r.x + r.w / 2.0 + (s - 1) as f32 * 24.0, r.y + 80.0, 14.0, s < stars as i32);
            }
        } else {
            draw_rectangle(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, Color::from_rgba(0x14, 0x14, 0x1c, 0x8c));
            draw_img(a, "icon_lock", r.x + r.w / 2.0 - 8.0, r.y + 30.0, 16.0, 16.0);
            pixel_text(a, "通关上一关解锁", r.x + r.w / 2.0, r.y + 62.0, 12.0, TEXT_DIM, Align::Center, false);
        }
    }

    // 购买/选关提示 + 返回/商店入口
    if game.shop_msg_t > 0.0 {
        pixel_text(a, &game.shop_msg, w / 2.0, rects.back.y - 22.0, 12.0, DAMAGE_C, Align::Center, true);
    }
    pixel_button(a, mouse, rects.back.x, rects.back.y, rects.back.w, rects.back.h, "返 回", 2, BtnOpts::default());
    pixel_button(a, mouse, rects.shop.x, rects.shop.y, rects.shop.w, rects.shop.h, "挑 战 商 店", 3, BtnOpts { sub: Some("金币购买"), ..Default::default() });
}

/// 挑战商店页：三列商品（武器/装备/消耗品），金币购买，已购显示状态
fn draw_shop(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    let bg = a.tex("select_bg");
    let bsize = bg.size();
    let scale = (w / bsize.x).max(h / bsize.y);
    draw_texture_ex(&bg, (w - bsize.x * scale) / 2.0, (h - bsize.y * scale) / 2.0, WHITE, DrawTextureParams { dest_size: Some(bsize * scale), ..Default::default() });

    let sr = shop_rects(w, h);
    pixel_text(a, "挑 战 商 店", w / 2.0, sr.title_y, 36.0, ACCENT, Align::Center, true);
    pixel_text(a, "用幸存者模式攒下的金币武装自己", w / 2.0, sr.sub_y, 12.0, TEXT, Align::Center, true);

    // 金币持有（顶右）
    let coin_label = game.coins.to_string();
    let coin_dim = measure_text(&coin_label, Some(&a.font), 24, 1.0);
    draw_img(a, "coin", w - 28.0 - coin_dim.width - 34.0, sr.title_y + 2.0, 28.0, 28.0);
    pixel_text(a, &coin_label, w - 28.0, sr.title_y + 4.0, 24.0, DAMAGE_C, Align::Right, true);

    let headers = ["武 器", "装 备", "消 耗 品"];
    for (i, header) in headers.iter().enumerate() {
        pixel_text(a, header, sr.cols[i].0 + sr.cols[i].1 / 2.0, sr.items[0].rect.y - 36.0, 24.0, TEXT, Align::Center, true);
    }

    for it in &sr.items {
        let r = it.rect;
        let (name, desc, icon, price, owned_label, count_tag): (String, String, &str, u32, Option<&str>, String);
        match it.kind {
            ShopItemKind::Weapon(kind) => {
                let wt = kind.def();
                name = wt.name.to_string();
                desc = wt.desc.to_string();
                icon = wt.sprite;
                price = weapon_price(kind);
                owned_label = if game.chall.weapons.contains(&kind) { Some("已拥有") } else { None };
                count_tag = String::new();
            }
            ShopItemKind::Equip => {
                // 装备列展示"下一阶"：未持有显示 I 阶，已持有显示下一阶升级（满级显示已满级）
                let eq = CHALL.equips.iter().find(|e| e.id == it.id).unwrap();
                let next_tier = game.chall.equips.get(eq.id).map_or(0usize, |&cur| cur + 1);
                icon = eq.art;
                if next_tier >= eq.tiers.len() {
                    name = String::new();
                    desc = String::new();
                    price = 0;
                    owned_label = Some("已满级");
                    count_tag = String::new();
                } else {
                    let tier = &eq.tiers[next_tier];
                    name = format!("{} {}", tier.name, ["I", "II", "III", "IV"][next_tier]);
                    desc = tier.desc.to_string();
                    price = tier.price;
                    owned_label = None;
                    count_tag = String::new();
                }
            }
            ShopItemKind::Consumable => {
                let c = CHALL.consumables.iter().find(|x| x.id == it.id).unwrap();
                name = c.name.to_string();
                desc = c.desc.to_string();
                icon = c.art;
                price = c.price;
                owned_label = None;
                let n = game.chall.items.get(c.id).copied().unwrap_or(0);
                count_tag = if n > 0 { format!(" ×{n}") } else { String::new() };
            }
        }

        // 木牌条目
        draw_rounded_box(a, r.x, r.y, r.w, r.h, "wood_btn", false);
        // 图标（像素素材居中）
        draw_img(a, icon, r.x + 16.0, r.y + 16.0, 32.0, 32.0);
        // 名称 + 描述
        pixel_text(a, &format!("{name}{count_tag}"), r.x + 60.0, r.y + 12.0, 12.0, TEXT, Align::Left, true);
        pixel_text(a, &desc, r.x + 60.0, r.y + 36.0, 12.0, TEXT_DIM, Align::Left, false);
        // 右侧状态/价格
        if let Some(label) = owned_label {
            draw_rectangle(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, Color::from_rgba(0x14, 0x14, 0x1c, 0x66));
            pixel_text(a, label, r.x + r.w - 20.0, r.y + 26.0, 12.0, TEXT_DIM, Align::Right, false);
        } else {
            let price_dim = measure_text(&price.to_string(), Some(&a.font), 12, 1.0);
            draw_img(a, "coin", r.x + r.w - 20.0 - price_dim.width - 20.0, r.y + 25.0, 14.0, 14.0);
            pixel_text(a, &price.to_string(), r.x + r.w - 20.0, r.y + 26.0, 12.0, DAMAGE_C, Align::Right, true);
        }
    }

    // 提示（购买成功/金币不足） + 返回
    if game.shop_msg_t > 0.0 {
        pixel_text(a, &game.shop_msg, w / 2.0, sr.back.y - 26.0, 12.0, DAMAGE_C, Align::Center, true);
    }
    pixel_button(a, mouse, sr.back.x, sr.back.y, sr.back.w, sr.back.h, "返 回", 2, BtnOpts::default());
}

fn draw_hud(game: &Game, a: &Assets, w: f32, h: f32) {
    let p = &game.player;
    let pad = 12.0;
    let pad_top = 12.0;

    // 时间（幸存者=已存活；关卡=剩余时间）
    if let Some(lv) = &game.level {
        let remain = (lv.def().time_limit - lv.time).max(0.0);
        let mins = (remain / 60.0).floor();
        let secs = (remain % 60.0).floor();
        pixel_text(a, &format!("{mins}:{secs:02}"), w / 2.0, pad_top, 24.0, if remain < 30.0 { HP_BAR } else { TEXT }, Align::Center, true);
    } else {
        let mins = (game.time / 60.0).floor();
        let secs = (game.time % 60.0).floor();
        pixel_text(a, &format!("{mins}:{secs:02}"), w / 2.0, pad_top, 24.0, TEXT, Align::Center, true);
    }

    // 等级 / 击杀（左上）
    pixel_text(a, &format!("Lv.{}", p.level), pad, pad_top, 12.0, TEXT, Align::Left, true);
    pixel_text(a, &format!("击杀 {}", p.kills), pad, pad_top + 16.0, 12.0, TEXT_DIM, Align::Left, true);

    // HP 分段条
    let bar_w = 180.0;
    let bar_y = pad_top + 36.0;
    pixel_bar(pad, bar_y, bar_w, 10.0, p.hp / p.max_hp, HP_BAR, HP_BAR_BACK);
    pixel_text(a, &format!("{}/{}", p.hp.ceil(), p.max_hp), pad, bar_y + 14.0, 12.0, TEXT, Align::Left, true);

    // 已拥有武器栏（右上角数字角标 = 强化等级）
    for (i, wp) in p.weapons.iter().enumerate() {
        let ix = pad + i as f32 * 28.0;
        let iy = bar_y + 32.0;
        draw_img(a, wp.kind.def().sprite, ix, iy, 16.0, 16.0);
        if wp.level > 0 {
            pixel_text(a, &wp.level.to_string(), ix + 13.0, iy - 4.0, 12.0, ACCENT, Align::Left, false);
        }
    }

    // 技能栏（武器右侧）：大号技能槽
    let mut sx = pad + p.weapons.len() as f32 * 28.0 + 16.0;
    let slot = 56.0;
    for sk in &p.skills {
        let cfg = skill_def(sk.kind);
        let ready = sk.timer <= 0.0;
        let sy = bar_y + 28.0;
        // 槽底
        draw_rectangle(sx, sy, slot, slot, Color::from_rgba(0x14, 0x14, 0x1e, 0xd9));
        // 冷却暗罩（按剩余比例从上往下压）
        if !ready {
            draw_rectangle(sx, sy, slot, slot * (sk.timer / cfg.cooldown).min(1.0), Color::new(0.0, 0.0, 0.0, 0.7));
        }
        // 图标 40×40 居中（冷却时压暗）
        let icon_alpha = if ready { 1.0 } else { 0.55 };
        let t = a.tex(cfg.icon);
        let isize = t.size();
        draw_texture_ex(&t, sx + 8.0, sy + 8.0, Color::new(1.0, 1.0, 1.0, icon_alpha), DrawTextureParams { dest_size: Some(vec2(40.0, 40.0)), ..Default::default() });
        let _ = isize;
        // 就绪时槽内一点强调色微光
        if ready {
            draw_rectangle(sx + 2.0, sy + 2.0, slot - 4.0, slot - 4.0, Color::new(ACCENT.r, ACCENT.g, ACCENT.b, 0.12));
        }
        // 边框：就绪=强调色，冷却=深色
        draw_rectangle_lines(sx + 1.0, sy + 1.0, slot - 2.0, slot - 2.0, 2.0, if ready { ACCENT } else { OUTLINE });
        // 键位牌（骑在槽下缘的小黑牌）
        let kw = if cfg.key_label.chars().count() > 1 { 34.0 } else { 20.0 };
        draw_rectangle(sx + slot / 2.0 - kw / 2.0, sy + slot - 7.0, kw, 15.0, Color::from_rgba(0x14, 0x14, 0x1e, 0xeb));
        draw_rectangle_lines(sx + slot / 2.0 - kw / 2.0, sy + slot - 7.0, kw, 15.0, 1.0, OUTLINE);
        pixel_text(a, cfg.key_label, sx + slot / 2.0, sy + slot - 5.0, 12.0, if ready { TEXT } else { TEXT_DIM }, Align::Center, false);
        // 技能名（键位牌下方）
        pixel_text(a, cfg.name, sx + slot / 2.0, sy + slot + 10.0, 12.0, if ready { TEXT } else { TEXT_DIM }, Align::Center, true);
        sx += slot + 12.0;
    }

    // 经验条（底部通栏，分段）——关卡模式无经验，画空条
    let xp_h = 8.0;
    let seg = 9.0; // 8px 实 + 1px 缝
    let segs = (w / seg).ceil() as i32;
    let lit = (segs as f32 * (p.xp as f32 / p.xp_to_next as f32).min(1.0)).floor() as i32;
    for i in 0..segs {
        draw_rectangle(i as f32 * seg, h - xp_h, seg - 1.0, xp_h, if i < lit { XP_BAR } else { XP_BAR_BACK });
    }

    // ---- 关卡专属 HUD ----
    if let Some(lv) = &game.level {
        // BOSS 血条（阶段刻度 33% / 66%）
        if lv.phase == crate::game::LevelPhase::Boss {
            let boss = game.enemies.iter().find(|e| e.id == lv.boss_id && e.hp > 0.0);
            if let Some(boss) = boss {
                let bw = 420.0;
                let bx = w / 2.0 - bw / 2.0;
                let by = pad_top + 36.0;
                pixel_text(a, lv.def().boss_name, w / 2.0, by - 16.0, 12.0, DAMAGE_C, Align::Center, true);
                pixel_bar(bx, by, bw, 12.0, boss.hp / boss.max_hp, HP_BAR, HP_BAR_BACK);
                draw_rectangle(bx + bw * 0.333, by, 2.0, 12.0, BG_C);
                draw_rectangle(bx + bw * 0.666, by, 2.0, 12.0, BG_C);
            }
        }
        // 波次/登场横幅
        if lv.banner_t > 0.0 {
            pixel_text(a, &lv.banner, w / 2.0, h * 0.28, 36.0, ACCENT, Align::Center, true);
        }
        // 消耗品栏（1/2/3 键或点击）
        let c_slot = 44.0;
        for (i, c) in CHALL.consumables.iter().enumerate() {
            let cx0 = pad + i as f32 * (c_slot + 10.0);
            let cy0 = h - 66.0;
            let n = game.chall.items.get(c.id).copied().unwrap_or(0);
            draw_rectangle(cx0, cy0, c_slot, c_slot, Color::from_rgba(0x14, 0x14, 0x1e, 0xcc));
            draw_img(a, c.art, cx0 + 10.0, cy0 + 6.0, 24.0, 24.0);
            pixel_text(a, &format!("×{n}"), cx0 + c_slot / 2.0, cy0 + 28.0, 12.0, if n > 0 { TEXT } else { TEXT_DIM }, Align::Center, false);
            // 键位牌
            draw_rectangle(cx0 + c_slot / 2.0 - 10.0, cy0 + c_slot - 7.0, 20.0, 15.0, Color::from_rgba(0x14, 0x14, 0x1e, 0xeb));
            draw_rectangle_lines(cx0 + c_slot / 2.0 - 10.0, cy0 + c_slot - 7.0, 20.0, 15.0, 1.0, OUTLINE);
            pixel_text(a, &(i + 1).to_string(), cx0 + c_slot / 2.0, cy0 + c_slot - 5.0, 12.0, TEXT, Align::Center, false);
        }
    }
}

fn draw_level_up(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    dim_screen(w, h, 0.5);

    pixel_text(a, "升级！选择一项强化", w / 2.0, h * 0.2, 24.0, ACCENT, Align::Center, true);
    let key_hint = if game.upgrade_options.len() > 3 { "1 / 2 / 3 / 4" } else { "1 / 2 / 3" };
    pixel_text(a, &format!("点击卡片，或按 {key_hint}"), w / 2.0, h * 0.27, 12.0, TEXT_DIM, Align::Center, true);

    let count = game.upgrade_options.len();
    let card_w = if count > 3 { 200.0 } else { 224.0 };
    let card_h = 200.0;
    let gap = 16.0;
    let total_w = count as f32 * card_w + (count as f32 - 1.0) * gap;
    let mut x = w / 2.0 - total_w / 2.0;
    let y = h * 0.36;

    for (i, opt) in game.upgrade_options.iter().enumerate() {
        // 圆角石板框
        draw_rounded_box(a, x, y, card_w, card_h, "panel_stone", false);

        // 像素图标（48×48 居中，放大保像素）
        let t = a.tex(opt.sprite);
        let isz = t.size();
        let k = 48.0 / isz.x;
        draw_img(a, opt.sprite, x + card_w / 2.0 - 24.0, y + 30.0, isz.x * k.max(1.0), isz.y * k.max(1.0));
        let label = match opt.current_level {
            Some(lv) if lv > 0 => format!("{} Lv.{lv}", opt.name),
            _ => opt.name.clone(),
        };
        // 石板底：名称纯白 + 强阴影，描述用深色"刻字"，键位放大
        pixel_text(a, &label, x + card_w / 2.0, y + 108.0, 12.0, WHITE, Align::Center, true);
        let desc = &opt.desc;
        let chars: Vec<char> = desc.chars().collect();
        if chars.len() > 10 {
            let mid = (chars.len() + 1) / 2;
            let s1: String = chars[..mid].iter().collect();
            let s2: String = chars[mid..].iter().collect();
            pixel_text(a, &s1, x + card_w / 2.0, y + 128.0, 12.0, CARVE, Align::Center, false);
            pixel_text(a, &s2, x + card_w / 2.0, y + 148.0, 12.0, CARVE, Align::Center, false);
        } else {
            pixel_text(a, desc, x + card_w / 2.0, y + 138.0, 12.0, CARVE, Align::Center, false);
        }
        pixel_text(a, &format!("[{}]", i + 1), x + card_w / 2.0, y + 168.0, 24.0, ACCENT, Align::Center, true);

        let r = Rect::new(x, y, card_w, card_h);
        let _ = mouse; // 悬停高亮可选（升级卡无 hover 态，与网页一致）
        push_click_region(r, i);
        x += card_w + gap;
    }
}

/// 对局内暂停/设置菜单（Esc 打开）
fn draw_pause_screen(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    dim_screen(w, h, 0.6);
    let rects = pause_rects(w, h);

    if game.pause_page == PausePage::Settings {
        pixel_text(a, "设 置", w / 2.0, h * 0.17, 36.0, TEXT, Align::Center, true);
        pixel_text(a, "Esc 返回暂停菜单", w / 2.0, h * 0.17 + 52.0, 12.0, TEXT_DIM, Align::Center, true);
        pixel_button(a, mouse, rects[0].x, rects[0].y, rects[0].w, rects[0].h, &format!("屏幕震动：{}", if game.settings.shake { "开" } else { "关" }), 0, BtnOpts::default());
        pixel_button(a, mouse, rects[1].x, rects[1].y, rects[1].w, rects[1].h, &format!("伤害数字：{}", if game.settings.damage_numbers { "开" } else { "关" }), 1, BtnOpts::default());
        pixel_button(a, mouse, rects[2].x, rects[2].y, rects[2].w, rects[2].h, "返 回", 2, BtnOpts::default());
        return;
    }

    pixel_text(a, "暂 停", w / 2.0, h * 0.17, 36.0, TEXT, Align::Center, true);
    pixel_text(a, "Esc / 回车 继续游戏", w / 2.0, h * 0.17 + 52.0, 12.0, TEXT_DIM, Align::Center, true);
    pixel_button(a, mouse, rects[0].x, rects[0].y, rects[0].w, rects[0].h, "继 续 游 戏", 0, BtnOpts::default());
    pixel_button(a, mouse, rects[1].x, rects[1].y, rects[1].w, rects[1].h, "设 置", 1, BtnOpts::default());
    pixel_button(a, mouse, rects[2].x, rects[2].y, rects[2].w, rects[2].h, "退 出 对 局", 2, BtnOpts::default());
    pixel_text(a, "退出对局会结算本局最佳纪录", w / 2.0, rects[2].y + rects[2].h + 16.0, 12.0, TEXT_DIM, Align::Center, true);
}

fn draw_death_screen(game: &Game, a: &Assets, mouse: V2, w: f32, h: f32) {
    dim_screen(w, h, 0.7);

    let mins = (game.time / 60.0).floor();
    let secs = (game.time % 60.0).floor();

    pixel_text(a, "你倒下了", w / 2.0, h * 0.3, 36.0, HP_BAR, Align::Center, true);
    pixel_text(a, &format!("存活 {mins}:{secs:02}  击杀 {}  Lv.{}", game.player.kills, game.player.level), w / 2.0, h * 0.48, 12.0, TEXT, Align::Center, true);
    // 新纪录提示
    if game.time as f64 >= game.best_time && game.time > 0.0 {
        pixel_text(a, "★ 新纪录 ★", w / 2.0, h * 0.54, 12.0, DAMAGE_C, Align::Center, true);
    }

    let btns = death_rects(w, h);
    pixel_button(a, mouse, btns[0].x, btns[0].y, btns[0].w, btns[0].h, "再 来 一 局", 0, BtnOpts::default());
    pixel_button(a, mouse, btns[1].x, btns[1].y, btns[1].w, btns[1].h, "返 回 大 厅", 1, BtnOpts::default());
    pixel_text(a, "回车 重新开始 · Esc 返回大厅", w / 2.0, btns[0].y + btns[0].h + 14.0, 12.0, TEXT_DIM, Align::Center, true);
}

// ===== 点击派发（对应网页 main.ts 的 bindMouse 回调；桌面分支）=====

pub fn handle_click(game: &mut Game, x: f32, y: f32, w: f32, h: f32) {
    match game.state {
        GameState::Menu => match game.menu_page {
            MenuPage::Main => {
                // 大厅菜单打开：面板按钮生效，点面板外直接关闭
                if game.lobby_menu {
                    let mrects = lobby_menu_rects(w, h);
                    if mrects[0].contains(x, y) {
                        game.toggle_setting(crate::game::SettingKey::Shake);
                    } else if mrects[1].contains(x, y) {
                        game.toggle_setting(crate::game::SettingKey::DamageNumbers);
                    } else {
                        game.lobby_menu = false;
                    }
                    return;
                }
                // 左上齿轮图标：打开大厅菜单
                if lobby_menu_icon_rect().contains(x, y) {
                    game.lobby_menu = true;
                    return;
                }
                // 大厅三按钮
                let btns = lobby_rects(w, h);
                if btns[0].contains(x, y) {
                    game.start_run();
                } else if btns[1].contains(x, y) {
                    game.menu_page = MenuPage::Chars;
                } else if btns[2].contains(x, y) {
                    game.menu_page = MenuPage::Challenger;
                }
            }
            MenuPage::Challenger => {
                // 挑战者模式页：选关 / 商店入口 / 返回主页
                let cr = challenger_rects(w, h);
                if cr.shop.contains(x, y) {
                    game.menu_page = MenuPage::Shop;
                } else if cr.back.contains(x, y) {
                    game.menu_page = MenuPage::Main;
                } else {
                    for i in 0..cr.levels.len() {
                        if !cr.levels[i].contains(x, y) {
                            continue;
                        }
                        let unlocked = i == 0 || game.progress.contains_key(&(i - 1));
                        if !unlocked {
                            break;
                        }
                        if game.chall.weapons.is_empty() {
                            game.flash_shop_msg("先去商店购买武器");
                            break;
                        }
                        game.start_level(i);
                        break;
                    }
                }
            }
            MenuPage::Shop => {
                // 挑战商店：点条目购买，返回回挑战者页
                let sr = shop_rects(w, h);
                if sr.back.contains(x, y) {
                    game.menu_page = MenuPage::Challenger;
                } else {
                    for it in &sr.items {
                        if !it.rect.contains(x, y) {
                            continue;
                        }
                        match it.kind {
                            ShopItemKind::Weapon(kind) => game.buy_weapon(kind),
                            ShopItemKind::Equip => game.buy_equip(it.id),
                            ShopItemKind::Consumable => game.buy_consumable(it.id),
                        }
                        break;
                    }
                }
            }
            MenuPage::Chars => {
                // 角色选择页：点卡片选角色，点返回回主页
                let (cards, back) = char_select_rects(w, h);
                for (i, r) in cards.iter().enumerate() {
                    if r.contains(x, y) {
                        game.set_char(i);
                    }
                }
                if back.contains(x, y) {
                    game.menu_page = MenuPage::Main;
                }
            }
        },
        GameState::Playing => {
            // 关卡内：消耗品栏点击（1/2/3）
            if game.level.is_some() {
                let c_rects = consumable_rects(h);
                for (i, r) in c_rects.iter().enumerate() {
                    if r.contains(x, y) {
                        game.use_consumable(i);
                        return;
                    }
                }
            }
        }
        GameState::LevelUp | GameState::Paused => {
            // 升级卡片 / 暂停菜单：按上一帧注册的点击区域命中
            for (r, index) in take_click_regions() {
                if r.contains(x, y) {
                    if game.state == GameState::LevelUp {
                        game.pick_upgrade(index);
                    } else {
                        game.pause_action(index);
                    }
                    return;
                }
            }
        }
        GameState::Dead => {
            let rects = death_rects(w, h);
            if rects[0].contains(x, y) {
                game.start_run();
            } else if rects[1].contains(x, y) {
                game.restart();
            }
        }
        GameState::Result => {
            // 关卡结算：重试 / 返回选关
            let rects = death_rects(w, h);
            if rects[0].contains(x, y) && game.last_result.is_some() {
                let idx = game.last_result.as_ref().unwrap().idx;
                game.start_level(idx);
            } else if rects[1].contains(x, y) {
                game.restart();
                game.menu_page = MenuPage::Challenger;
            }
        }
    }
}
