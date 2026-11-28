//! 游戏核心逻辑（与网页版 src/game.ts 1:1 对应，含 2026-11-28 的 15 项 bug 修复）
//! 逻辑层不依赖 macroquad：输入以 StepInput 传入，渲染由 render.rs 读取公开字段。
//! 借用纪律：小助手用自由函数（显式传字段），实体循环「先拷贝、后改写」，
//! 避免字段借用与 &mut self 方法调用冲突。

use crate::config::*;
use crate::rng::Rng;
use crate::save::SaveData;
use crate::types::*;
use std::collections::{BTreeMap, HashMap};

/// 本逻辑步的输入快照（pressed 仅首个逻辑步可见，随后清空——takePressedKeys 语义）
pub struct StepInput {
    pub pressed: Vec<KeyAction>,
    pub axis: V2, // 移动轴（来自持续按住的方向键）
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum KeyAction {
    Escape,
    Enter,
    Space,
    KeyQ,
    KeyE,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuPage {
    Main,
    Chars,
    Challenger,
    Shop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PausePage {
    Main,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LevelPhase {
    Waves,
    Boss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingKey {
    Shake,
    DamageNumbers,
}

/// 挑战者模式关卡运行时（None = 幸存者模式）
pub struct LevelRun {
    pub idx: usize,
    pub phase: LevelPhase,
    pub wave_idx: usize,
    pub wave_timer: f32,
    pub wave_spawned: u32,
    pub boss_id: u32,
    pub time: f32,
    pub no_damage: bool,
    pub banner: String,
    pub banner_t: f32,
}

impl LevelRun {
    pub fn def(&self) -> &'static ChallLevel {
        &CHALL_LEVELS[self.idx]
    }
}

/// 关卡结算数据
pub struct LevelResult {
    pub win: bool,
    pub stars: u32,
    pub time: f32,
    pub reward: u32,
    pub first_clear: bool,
    pub idx: usize,
}

/// 挑战者模式仓库（持久化）：已购武器 / 装备阶数 / 消耗品囤量
pub struct ChallRuntime {
    pub weapons: Vec<WeaponKind>,
    pub equips: BTreeMap<&'static str, usize>,
    pub items: BTreeMap<&'static str, u32>,
}

impl Default for ChallRuntime {
    fn default() -> Self {
        ChallRuntime { weapons: Vec::new(), equips: BTreeMap::new(), items: BTreeMap::new() }
    }
}

/// 由分块坐标派生的确定性随机（同一分块每次进入生成相同障碍物；移植 JS 位运算语义）
struct ChunkRng {
    s: i32,
}

impl ChunkRng {
    fn new(cx: i32, cy: i32) -> ChunkRng {
        ChunkRng {
            s: cx
                .wrapping_mul(374761393)
                .wrapping_add(cy.wrapping_mul(668265263)),
        }
    }

    fn next(&mut self) -> f32 {
        self.s = self.s.wrapping_mul(1103515245).wrapping_add(12345);
        (((self.s as u32) >> 16) & 0x7fff) as f32 / 0x7fff as f32
    }
}

/// 把圆形实体从实心障碍物里推出去（自由函数，避免借用冲突）
fn push_out_obstacles(pos: &mut V2, radius: f32, obstacles: &[Obstacle]) {
    for o in obstacles {
        let t = obstacle_type(o.kind);
        if !t.solid {
            continue;
        }
        let cx = o.x;
        let cy = o.y - t.radius; // 碰撞圆心在锚点上方
        let dx = pos.x - cx;
        let dy = pos.y - cy;
        let min_dist = t.radius + radius;
        let d2 = dx * dx + dy * dy;
        if d2 < min_dist * min_dist && d2 > 0.0001 {
            let d = d2.sqrt();
            pos.x += (dx / d) * (min_dist - d);
            pos.y += (dy / d) * (min_dist - d);
        }
    }
}

/// 竞技场边界收拢（中心为原点，四边各留 20px）
fn arena_clamp(pos: &mut V2) {
    let hw = CHALL_ARENA_W / 2.0 - 20.0;
    let hh = CHALL_ARENA_H / 2.0 - 20.0;
    pos.x = pos.x.clamp(-hw, hw);
    pos.y = pos.y.clamp(-hh, hh);
}

fn spawn_particles(particles: &mut Vec<Particle>, rng: &mut Rng, x: f32, y: f32, color: [f32; 3], count: u32) {
    for _ in 0..count {
        let angle = rng.range(0.0, std::f32::consts::PI * 2.0);
        let speed = rng.range(40.0, 160.0);
        particles.push(Particle {
            pos: V2::new(x, y),
            vel: V2::new(angle.cos() * speed, angle.sin() * speed),
            life: rng.range(0.25, 0.5),
            max_life: 0.5,
            color,
            size: rng.range(2.0, 4.0),
        });
    }
}

pub struct Game {
    pub state: GameState,
    pub char_index: usize, // 当前角色
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub gems: Vec<Gem>,
    pub potions: Vec<Potion>,
    pub zaps: Vec<Zap>,
    pub waves: Vec<ShockWave>,
    pub balls: Vec<Ball>,
    pub damage_numbers: Vec<DamageNumber>,
    pub particles: Vec<Particle>,
    pub obstacle_chunks: HashMap<(i32, i32), Vec<Obstacle>>,
    pub terrain_cache: HashMap<(i32, i32), Ground>, // 地形生物群系缓存（render 侧填充，与网页版模块级缓存一致）

    pub time: f32, // 本局存活秒数（幸存者模式）
    pub spawn_timer: f32,
    pub shake: f32, // 屏幕震动强度
    pub upgrade_options: Vec<UpgradeOption>,

    // 最佳纪录（持久化）
    pub best_time: f64,
    pub best_kills: u32,
    pub coins: u32,      // 金币持有量（每生存 COIN_SURVIVE_SECONDS 秒 +1）
    pub coin_timer: f32, // 本局金币计时
    pub menu_time: f32,  // 大厅停留时间（闪烁/动画用）
    pub menu_page: MenuPage,
    pub lobby_menu: bool,

    pub chall: ChallRuntime,
    pub shop_msg: String,
    pub shop_msg_t: f32,

    pub level: Option<LevelRun>,
    pub e_bullets: Vec<Bullet>, // BOSS 弹幕
    pub zones: Vec<Zone>,       // 毒圈
    pub fear_t: f32,            // 恐惧剩余（操作反向）
    pub pending_levels: u32,    // 一帧内多级经验待弹出的升级面板数
    pub shield_active: bool,    // 护盾（抵挡一次伤害）
    pub arena_obstacles: Vec<Obstacle>, // 竞技场静态障碍
    pub progress: BTreeMap<usize, u32>, // 关卡进度（idx → 最佳星级）
    pub last_result: Option<LevelResult>,

    pub settings: crate::save::Settings,
    pub pause_page: PausePage,

    rng: Rng,
    next_entity_id: u32,
    /// 调试用无敌开关（自动化测试跑 BOSS 战用；正常游戏恒 false）
    pub debug_god: bool,
}

impl Game {
    pub fn new() -> Game {
        let save = SaveData::load();
        let mut g = Game {
            state: GameState::Menu,
            char_index: 0,
            player: Self::blank_player(),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            gems: Vec::new(),
            potions: Vec::new(),
            zaps: Vec::new(),
            waves: Vec::new(),
            balls: Vec::new(),
            damage_numbers: Vec::new(),
            particles: Vec::new(),
            obstacle_chunks: HashMap::new(),
            terrain_cache: HashMap::new(),
            time: 0.0,
            spawn_timer: 0.0,
            shake: 0.0,
            upgrade_options: Vec::new(),
            best_time: 0.0,
            best_kills: 0,
            coins: 0,
            coin_timer: 0.0,
            menu_time: 0.0,
            menu_page: MenuPage::Main,
            lobby_menu: false,
            chall: ChallRuntime::default(),
            shop_msg: String::new(),
            shop_msg_t: 0.0,
            level: None,
            e_bullets: Vec::new(),
            zones: Vec::new(),
            fear_t: 0.0,
            pending_levels: 0,
            shield_active: false,
            arena_obstacles: Vec::new(),
            progress: BTreeMap::new(),
            last_result: None,
            settings: save.settings.clone(),
            pause_page: PausePage::Main,
            rng: Rng::from_time(),
            next_entity_id: 1,
            debug_god: false,
        };
        g.restart();
        // 应用存档（save 侧已逐域校验，与网页版隔离策略一致）
        g.best_time = save.best_time();
        g.best_kills = save.best_kills();
        g.coins = save.coins();
        g.char_index = save.char_index();
        g.chall = ChallRuntime {
            weapons: save.chall_weapons(),
            equips: save.chall_equips(),
            items: save.chall_items(),
        };
        g.progress = save.chall_progress();
        g.player = g.new_player(); // 用存档角色重建（选对初始武器）
        g
    }

    fn blank_player() -> Player {
        Player {
            pos: V2::ZERO,
            hp: PLAYER_MAX_HP,
            max_hp: PLAYER_MAX_HP,
            invuln: 0.0,
            facing: V2::new(1.0, 0.0),
            moving: false,
            run_phase: 0.0,
            stats: PlayerStats {
                damage_mul: 1.0,
                cooldown_mul: 1.0,
                speed_mul: 1.0,
                magnet_range_mul: 1.0,
                regen: 0.0,
            },
            weapons: Vec::new(),
            skills: Vec::new(),
            level: 1,
            xp: 0,
            xp_to_next: xp_curve(1),
            kills: 0,
        }
    }

    fn new_player(&self) -> Player {
        let mut p = Self::blank_player();
        p.weapons = vec![self.new_weapon(CHARACTERS[self.char_index].start_weapon)];
        p.skills = vec![
            SkillInst { kind: SkillKind::Dash, timer: 0.0, active: 0.0, dir: V2::new(1.0, 0.0) },
            SkillInst { kind: SkillKind::Shockwave, timer: 0.0, active: 0.0, dir: V2::ZERO },
            SkillInst { kind: SkillKind::Ball, timer: 0.0, active: 0.0, dir: V2::new(1.0, 0.0) },
        ];
        p
    }

    fn new_weapon(&self, kind: WeaponKind) -> WeaponInst {
        WeaponInst {
            kind,
            timer: 0.0,
            age: 0.0,
            angle: 0.0,
            hit_map: HashMap::new(),
            level: 0,
            multishot: 1,
            extra_count: 0,
            damage_mul: 1.0,
            blast_mul: 1.0,
            extra_hops: 0,
        }
    }

    // ---------- 持久化 ----------

    /// 把当前需持久化的状态整体写盘（网页版分散在七键，这里合并为 save.json）
    fn persist(&self) {
        let sd = SaveData {
            best_time: self.best_time.floor(),
            best_kills: self.best_kills as f64,
            coins: self.coins as f64,
            char_index: self.char_index as f64,
            settings: self.settings.clone(),
            chall: crate::save::ChallSave {
                weapons: self.chall.weapons.iter().map(|k| k.key().to_string()).collect(),
                equips: self
                    .chall
                    .equips
                    .iter()
                    .map(|(k, v)| (k.to_string(), *v as f64))
                    .collect(),
                items: self
                    .chall
                    .items
                    .iter()
                    .map(|(k, v)| (k.to_string(), *v as f64))
                    .collect(),
            },
            progress: self
                .progress
                .iter()
                .map(|(k, v)| (k.to_string(), *v as f64))
                .collect(),
        };
        sd.store();
    }

    // ---------- 商店 ----------

    /// 商店提示（短暂显示后消失）
    pub fn flash_shop_msg(&mut self, text: &str) {
        self.shop_msg = text.to_string();
        self.shop_msg_t = 2.0;
    }

    /// 商店：购买武器（买断制，进武器栏）
    pub fn buy_weapon(&mut self, kind: WeaponKind) {
        if self.chall.weapons.contains(&kind) {
            return;
        }
        if self.chall.weapons.len() >= CHALL.weapon_cap {
            self.flash_shop_msg("武器栏已满");
            return;
        }
        let price = weapon_price(kind);
        if self.coins < price {
            self.flash_shop_msg("金币不足");
            return;
        }
        self.coins -= price;
        self.chall.weapons.push(kind);
        self.persist();
        let name = kind.def().name;
        self.flash_shop_msg(&format!("已购入 {name}"));
    }

    /// 商店：购买/升级装备（未持有买 I 阶，已持有升下一阶）
    pub fn buy_equip(&mut self, id: &str) {
        let Some(eq) = CHALL.equips.iter().find(|e| e.id == id) else { return };
        let next = match self.chall.equips.get(eq.id) {
            None => 0usize,
            Some(&cur) => cur + 1,
        };
        if next >= eq.tiers.len() {
            self.flash_shop_msg("已满级");
            return;
        }
        let tier = &eq.tiers[next];
        if self.coins < tier.price {
            self.flash_shop_msg("金币不足");
            return;
        }
        self.coins -= tier.price;
        self.chall.equips.insert(eq.id, next);
        self.persist();
        self.flash_shop_msg(&format!("已装备 {}", tier.name));
    }

    /// 商店：购买消耗品（可重复购买囤积）
    pub fn buy_consumable(&mut self, id: &str) {
        let Some(c) = CHALL.consumables.iter().find(|x| x.id == id) else { return };
        if self.coins < c.price {
            self.flash_shop_msg("金币不足");
            return;
        }
        self.coins -= c.price;
        let n = self.chall.items.get(c.id).copied().unwrap_or(0) + 1;
        self.chall.items.insert(c.id, n);
        self.persist();
        self.flash_shop_msg(&format!("已购入 {} ×{n}", c.name));
    }

    /// 挑战者模式面板属性：基础值 + 已购装备当前阶加成 → (hp, atk, spd, mag)
    pub fn chall_stats(&self) -> (f32, f32, f32, f32) {
        let mut hp = PLAYER_MAX_HP;
        let mut atk_mul = 1.0f32;
        let mut spd_mul = 1.0f32;
        let mut mag_mul = 1.0f32;
        for eq in &CHALL.equips {
            let Some(&t) = self.chall.equips.get(eq.id) else { continue };
            let tier = &eq.tiers[t];
            match eq.stat {
                EquipStat::Hp => hp += tier.value,
                EquipStat::Atk => atk_mul += tier.value,
                EquipStat::Spd => spd_mul += tier.value,
                EquipStat::Mag => mag_mul += tier.value,
            }
        }
        (
            hp,
            (WEAPON_BASE_DAMAGE * atk_mul).round(),
            (PLAYER_SPEED * spd_mul).round(),
            (WEAPON_PICKUP_RANGE * mag_mul).round(),
        )
    }

    // ---------- 设置 / 大厅 ----------

    /// 暂停菜单按钮：主菜单 0=继续 1=设置 2=退出；设置页 0=震动 1=伤害数字 2=返回
    pub fn pause_action(&mut self, index: usize) {
        if self.state != GameState::Paused {
            return;
        }
        if self.pause_page == PausePage::Settings {
            match index {
                0 => {
                    self.settings.shake = !self.settings.shake;
                    self.persist();
                }
                1 => {
                    self.settings.damage_numbers = !self.settings.damage_numbers;
                    self.persist();
                }
                2 => self.pause_page = PausePage::Main,
                _ => {}
            }
            return;
        }
        match index {
            0 => self.state = GameState::Playing,
            1 => self.pause_page = PausePage::Settings,
            2 => {
                // 退出对局结算最佳纪录（仅幸存者模式；挑战关卡的击杀不计入幸存者纪录）
                if self.level.is_none() {
                    if self.time as f64 > self.best_time {
                        self.best_time = self.time as f64;
                    }
                    if self.player.kills > self.best_kills {
                        self.best_kills = self.player.kills;
                    }
                    self.persist();
                }
                self.restart();
            }
            _ => {}
        }
    }

    /// 大厅里切换角色（持久化）
    pub fn set_char(&mut self, index: usize) {
        if index >= CHARACTERS.len() {
            return;
        }
        self.char_index = index;
        self.persist();
    }

    /// 大厅菜单：切换对局设置（与暂停菜单共用同一份 settings）
    pub fn toggle_setting(&mut self, key: SettingKey) {
        match key {
            SettingKey::Shake => self.settings.shake = !self.settings.shake,
            SettingKey::DamageNumbers => self.settings.damage_numbers = !self.settings.damage_numbers,
        }
        self.persist();
    }

    /// 从大厅开始一局
    pub fn start_run(&mut self) {
        self.restart();
        self.lobby_menu = false;
        self.state = GameState::Playing;
    }

    // ---------- 挑战者模式关卡 ----------

    /// 进入指定关卡：属性/武器按商店练度加载
    pub fn start_level(&mut self, idx: usize) {
        self.restart();
        self.lobby_menu = false;
        self.state = GameState::Playing;
        let (hp, atk, spd, mag) = self.chall_stats();
        {
            let p = &mut self.player;
            p.max_hp = hp;
            p.hp = hp;
            p.stats.damage_mul = atk / WEAPON_BASE_DAMAGE;
            p.stats.speed_mul = spd / PLAYER_SPEED;
            p.stats.magnet_range_mul = mag / WEAPON_PICKUP_RANGE;
        }
        let weapons: Vec<WeaponKind> = self.chall.weapons.clone();
        self.player.weapons = weapons.iter().map(|&k| self.new_weapon(k)).collect();
        let def = &CHALL_LEVELS[idx];
        self.arena_obstacles = def
            .obstacles
            .iter()
            .map(|o| Obstacle { kind: o.kind, x: o.x, y: o.y })
            .collect();
        self.level = Some(LevelRun {
            idx,
            phase: LevelPhase::Waves,
            wave_idx: 0,
            wave_timer: 2.5,
            wave_spawned: 0,
            boss_id: 0,
            time: 0.0,
            no_damage: true,
            banner: def.name.to_string(),
            banner_t: 2.5,
        });
    }

    /// 结算：算星级与金币奖励，进结算页
    fn finish_level(&mut self, win: bool) {
        let Some(lv) = &self.level else { return };
        let def = lv.def();
        let idx = lv.idx;
        let time = lv.time;
        let no_damage = lv.no_damage;
        let mut stars = 0u32;
        let mut reward = 0u32;
        let mut first_clear = false;
        if win {
            stars = if time <= def.time_limit * 0.6 { 2 } else { 1 };
            if no_damage {
                stars = 3;
            }
            first_clear = !self.progress.contains_key(&idx);
            let base = def.reward;
            reward = if first_clear {
                base + if stars == 3 { base / 2 } else { 0 }
            } else {
                (base as f32 * 0.2) as u32 // 重复通关 20%
            };
            self.coins += reward;
            // 最佳星级入库（漏写会导致下一关永不解锁）
            let cur = self.progress.get(&idx).copied().unwrap_or(0);
            self.progress.insert(idx, cur.max(stars));
        }
        self.last_result = Some(LevelResult { win, stars, time, reward, first_clear, idx });
        self.e_bullets.clear();
        self.zones.clear();
        self.level = None;
        self.state = GameState::Result;
        if win {
            self.persist();
        }
    }

    /// 波次小怪：固定面板（不吃幸存者难度曲线），出生点远离玩家
    fn spawn_wave_enemy(&mut self, etype: EnemyTypeId) {
        let def = etype.def();
        let mut pos = V2::ZERO;
        for _ in 0..12 {
            pos = V2::new(
                self.rng.range(-CHALL_ARENA_W / 2.0 + 50.0, CHALL_ARENA_W / 2.0 - 50.0),
                self.rng.range(-CHALL_ARENA_H / 2.0 + 50.0, CHALL_ARENA_H / 2.0 - 50.0),
            );
            if pos.dist(self.player.pos) >= 200.0 {
                break;
            }
        }
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        self.enemies.push(Enemy {
            id,
            etype,
            pos,
            radius: def.radius,
            hp: def.hp,
            max_hp: def.hp,
            speed: def.speed,
            xp: def.xp,
            hit_flash: 0.0,
            fuse_left: None,
            boss: None,
        });
    }

    fn spawn_boss(&mut self) {
        let (idx, base, boss_def) = {
            let lv = self.level.as_ref().unwrap();
            (lv.idx, lv.def().base, lv.def().boss)
        };
        // 出生点避开障碍：多关的中轴线上有墙/柱（如第 1 关 (0,±110) 墙），
        // 固定 (0, 顶边+90) 出生会让 BOSS 一出场就被卡在障碍背后追不到人
        let top = -CHALL_ARENA_H / 2.0;
        let candidates = [
            V2::new(0.0, top + 90.0),
            V2::new(-150.0, top + 90.0),
            V2::new(150.0, top + 90.0),
            V2::new(-220.0, top + 130.0),
            V2::new(220.0, top + 130.0),
        ];
        let mut spawn = candidates[0];
        for c in &candidates {
            let clear = !self.arena_obstacles.iter().any(|o| {
                let tr = obstacle_type(o.kind).radius;
                c.dist(V2::new(o.x, o.y)) < tr + boss_def.radius + 8.0
            });
            if clear {
                spawn = *c;
                break;
            }
        }
        let init_timers: [&[f32]; 6] = [
            &[3.0, 5.0, 4.0],
            &[3.0, 6.0, 5.0],
            &[2.5, 6.0, 8.0, 4.0],
            &[3.0],
            &[5.0, 4.0, 7.0],
            &[4.0, 6.0, 4.0],
        ];
        let timers = init_timers[idx.min(5)].to_vec();
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        self.enemies.push(Enemy {
            id,
            etype: base,
            pos: spawn,
            radius: boss_def.radius,
            hp: boss_def.hp,
            max_hp: boss_def.hp,
            speed: boss_def.speed,
            xp: 0,
            hit_flash: 0.0,
            fuse_left: None,
            boss: Some(Box::new(BossState {
                phase: 0,
                contact: boss_def.contact,
                timers,
                charge_t: 0.0,
                dash_t: 0.0,
                charge_dir: V2::new(1.0, 0.0),
                cloak_t: 0.0,
                slide_side: 0.0,
            })),
        });
        if let Some(lv) = &mut self.level {
            lv.boss_id = id;
        }
    }

    /// 关卡推进：波次 → BOSS → 结算；含超时判定
    fn update_level(&mut self, dt: f32) {
        if self.level.is_none() {
            return;
        }
        // 1) 计时推进（块内完成 level 字段写入）
        {
            let lv = self.level.as_mut().unwrap();
            lv.time += dt;
            if lv.banner_t > 0.0 {
                lv.banner_t -= dt;
            }
        }
        // 2) 快照
        let (idx, phase, wave_idx, wave_spawned, wave_timer, lv_time) = {
            let lv = self.level.as_ref().unwrap();
            (lv.idx, lv.phase, lv.wave_idx, lv.wave_spawned, lv.wave_timer, lv.time)
        };
        let def = &CHALL_LEVELS[idx];
        if lv_time > def.time_limit {
            self.finish_level(false);
            return;
        }
        match phase {
            LevelPhase::Waves => {
                let wave = def.waves[wave_idx];
                if wave_spawned < wave.count {
                    let mut t = wave_timer;
                    t -= dt;
                    if t <= 0.0 {
                        let etype = wave.etype;
                        self.spawn_wave_enemy(etype);
                        let lv = self.level.as_mut().unwrap();
                        lv.wave_spawned += 1;
                        lv.wave_timer = wave.gap;
                    } else {
                        let lv = self.level.as_mut().unwrap();
                        lv.wave_timer = t;
                    }
                } else if self.enemies.is_empty() {
                    if wave_idx + 1 >= def.waves.len() {
                        let boss_name = def.boss_name;
                        {
                            let lv = self.level.as_mut().unwrap();
                            lv.phase = LevelPhase::Boss;
                            lv.banner = format!("{boss_name} 现身！");
                            lv.banner_t = 2.5;
                        }
                        self.spawn_boss();
                        if self.settings.shake {
                            self.shake = (self.shake + 8.0).min(10.0);
                        }
                    } else {
                        let lv = self.level.as_mut().unwrap();
                        lv.wave_idx += 1;
                        lv.wave_spawned = 0;
                        lv.wave_timer = 3.0; // 波间喘息
                        lv.banner = format!("第 {} 波", lv.wave_idx + 1);
                        lv.banner_t = 2.0;
                    }
                }
            }
            LevelPhase::Boss => {
                let boss_id = self.level.as_ref().unwrap().boss_id;
                match self.enemies.iter().position(|e| e.id == boss_id && e.hp > 0.0) {
                    None => self.finish_level(true),
                    Some(i) => self.update_boss_ai(dt, i),
                }
            }
        }
    }

    fn boss_set_timer(&mut self, boss_idx: usize, slot: usize, v: f32) {
        self.enemies[boss_idx].boss.as_mut().unwrap().timers[slot] = v;
    }

    /// BOSS AI：追踪移动 + 按关卡的行为计时器，血量阈值切阶段
    fn update_boss_ai(&mut self, dt: f32, boss_idx: usize) {
        let idx = self.level.as_ref().map(|lv| lv.idx).unwrap_or(0);
        let player_pos = self.player.pos;
        // 阶段切换（血量阈值）
        {
            let boss = &mut self.enemies[boss_idx];
            let ratio = boss.hp / boss.max_hp;
            let phase = if ratio <= 0.33 { 2u32 } else if ratio <= 0.66 { 1 } else { 0 };
            let b = boss.boss.as_mut().unwrap();
            if phase > b.phase {
                b.phase = phase;
                let (px, py) = (boss.pos.x, boss.pos.y);
                if self.settings.shake {
                    self.shake = (self.shake + 6.0).min(10.0);
                }
                spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_YELLOW, 20);
                if idx == 3 {
                    self.summon_minions(boss_idx, EnemyTypeId::Slime, 2, 90.0); // 史莱姆王分裂
                }
            }
        }
        // 行为计时器递减
        for t in self.enemies[boss_idx].boss.as_mut().unwrap().timers.iter_mut() {
            *t -= dt;
        }
        let (bx, by) = (self.enemies[boss_idx].pos.x, self.enemies[boss_idx].pos.y);
        let dx = player_pos.x - bx;
        let dy = player_pos.y - by;
        let d = dx.hypot(dy).max(1.0);
        let dir = V2::new(dx / d, dy / d);

        // 冲刺：预警 → 直线突进（蓄力阶段静止，位移全权由这里负责）
        let charge_t = self.enemies[boss_idx].boss.as_ref().unwrap().charge_t;
        if charge_t > 0.0 {
            let b = self.enemies[boss_idx].boss.as_mut().unwrap();
            b.charge_t -= dt;
            if b.charge_t <= 0.0 {
                b.dash_t = 0.45;
            }
            return;
        }
        let dash_t = self.enemies[boss_idx].boss.as_ref().unwrap().dash_t;
        if dash_t > 0.0 {
            let (cdx, cdy) = {
                let b = self.enemies[boss_idx].boss.as_ref().unwrap();
                (b.charge_dir.x, b.charge_dir.y)
            };
            {
                let b = self.enemies[boss_idx].boss.as_mut().unwrap();
                b.dash_t -= dt;
            }
            let pos = &mut self.enemies[boss_idx].pos;
            pos.x += cdx * 540.0 * dt;
            pos.y += cdy * 540.0 * dt;
            spawn_particles(&mut self.particles, &mut self.rng, pos.x, pos.y, RGB_ORANGE, 2);
            arena_clamp(pos);
            return;
        }
        {
            let b = self.enemies[boss_idx].boss.as_mut().unwrap();
            if b.cloak_t > 0.0 {
                b.cloak_t -= dt;
            }
        }

        let (bspeed, cloak, bphase, slide_side, bradius) = {
            let boss = &self.enemies[boss_idx];
            let b = boss.boss.as_ref().unwrap();
            (
                boss.speed,
                b.cloak_t,
                b.phase,
                b.slide_side,
                boss.radius,
            )
        };
        let speed = bspeed
            * (if idx == 5 && bphase == 2 { 1.5 } else { 1.0 })
            * (if cloak > 0.0 { 1.6 } else { 1.0 });
        let (mx0, my0) = (bx, by);
        {
            let pos = &mut self.enemies[boss_idx].pos;
            pos.x += dir.x * speed * dt;
            pos.y += dir.y * speed * dt;
        }
        // 正面被障碍挡死（玩家躲墙/柱后）：沿朝向玩家一侧切向绕行，避免原地卡死。
        // 绕行方向要记住（slideSide），否则 dx 每帧变号会左右横跳卡在原地
        let obstacles = self.nearby_obstacles_owned(bx, by);
        {
            let pos = &mut self.enemies[boss_idx].pos;
            push_out_obstacles(pos, bradius, &obstacles);
        }
        let moved = self.enemies[boss_idx].pos.dist(V2::new(mx0, my0));
        if moved < speed * dt * 0.35 {
            let boss = &mut self.enemies[boss_idx];
            let b = boss.boss.as_mut().unwrap();
            if b.slide_side == 0.0 {
                b.slide_side = if dx != 0.0 {
                    dx.signum()
                } else if boss.pos.x >= player_pos.x {
                    -1.0
                } else {
                    1.0
                };
            }
            boss.pos.x += b.slide_side * speed * 0.9 * dt;
            boss.pos.y += dir.y * speed * 0.25 * dt;
            let radius = boss.radius;
            let pos = &mut boss.pos;
            push_out_obstacles(pos, radius, &obstacles);
            arena_clamp(pos);
        } else {
            self.enemies[boss_idx].boss.as_mut().unwrap().slide_side = 0.0; // 已脱困
            arena_clamp(&mut self.enemies[boss_idx].pos);
        }
        let _ = slide_side;

        // 每关行为（计时器快照判断，动作里用 helper 写回）
        let timers: Vec<f32> = self.enemies[boss_idx].boss.as_ref().unwrap().timers.clone();
        match idx {
            0 => {
                // 蝙蝠女王：召唤 + 俯冲 + 音波三连射
                if timers[0] <= 0.0 {
                    self.boss_set_timer(boss_idx, 0, 6.0);
                    self.summon_minions(boss_idx, EnemyTypeId::Bat, 3, 100.0);
                }
                if timers[1] <= 0.0 {
                    let b = self.enemies[boss_idx].boss.as_mut().unwrap();
                    b.timers[1] = 7.0;
                    b.charge_dir = dir;
                    b.charge_t = 0.8;
                }
                if timers[2] <= 0.0 {
                    self.boss_set_timer(boss_idx, 2, 4.0);
                    let ang = dir.y.atan2(dir.x);
                    let pos = self.enemies[boss_idx].pos;
                    for a in [-0.3f32, 0.0, 0.3] {
                        let dv = V2::new((ang + a).cos(), (ang + a).sin());
                        self.spawn_e_bullet(pos, dv, 240.0, 8.0, RGB_PURPLE_BULLET, 2.4, false);
                    }
                }
            }
            1 => {
                // 腐潮巨人：腐肉弹（落地毒圈）+ 召僵尸 + 近身震地
                if timers[0] <= 0.0 {
                    self.boss_set_timer(boss_idx, 0, 4.5);
                    let pos = self.enemies[boss_idx].pos;
                    self.spawn_e_bullet(pos, dir, 240.0, 12.0, RGB_GREEN_BULLET, 2.4, true);
                }
                if timers[1] <= 0.0 {
                    self.boss_set_timer(boss_idx, 1, 10.0);
                    self.summon_minions(boss_idx, EnemyTypeId::Zombie, 2, 120.0);
                }
                if timers[2] <= 0.0 {
                    self.boss_set_timer(boss_idx, 2, 7.0);
                    self.boss_slam(boss_idx, 130.0, 15.0);
                }
            }
            2 => {
                // 白骨领主：环形弹幕 + 瞬移 + 召骷髅 + 瞄准三连射
                if timers[0] <= 0.0 {
                    self.boss_set_timer(boss_idx, 0, 4.0);
                    self.ring_bullets(boss_idx, 12, 220.0, 10.0, RGB_BONE, 3.0);
                }
                if timers[1] <= 0.0 {
                    self.boss_set_timer(boss_idx, 1, 9.0);
                    self.teleport_boss(boss_idx, 170.0);
                }
                if timers[2] <= 0.0 {
                    self.boss_set_timer(boss_idx, 2, 12.0);
                    self.summon_minions(boss_idx, EnemyTypeId::Skeleton, 2, 120.0);
                }
                if timers[3] <= 0.0 {
                    self.boss_set_timer(boss_idx, 3, 5.0);
                    let ang = dir.y.atan2(dir.x);
                    let pos = self.enemies[boss_idx].pos;
                    for a in [-0.22f32, 0.0, 0.22] {
                        let dv = V2::new((ang + a).cos(), (ang + a).sin());
                        self.spawn_e_bullet(pos, dv, 300.0, 10.0, RGB_BONE, 2.2, false);
                    }
                }
            }
            3 => {
                // 毒液史莱姆王：扇形毒液喷射
                if timers[0] <= 0.0 {
                    self.boss_set_timer(boss_idx, 0, 4.0);
                    let ang = dir.y.atan2(dir.x);
                    let pos = self.enemies[boss_idx].pos;
                    for a in [-0.35f32, 0.0, 0.35] {
                        let dv = V2::new((ang + a).cos(), (ang + a).sin());
                        self.spawn_e_bullet(pos, dv, 260.0, 9.0, RGB_TEAL, 2.2, false);
                    }
                }
            }
            4 => {
                // 幽魂收割者：隐身 + 瞬移 + 恐惧
                if timers[0] <= 0.0 {
                    self.boss_set_timer(boss_idx, 0, 8.0);
                    self.enemies[boss_idx].boss.as_mut().unwrap().cloak_t = 2.0;
                }
                if timers[1] <= 0.0 {
                    self.boss_set_timer(boss_idx, 1, 7.0);
                    self.teleport_boss(boss_idx, 180.0);
                }
                if timers[2] <= 0.0 {
                    self.boss_set_timer(boss_idx, 2, 12.0);
                    self.fear_t = 2.0;
                }
            }
            5 => {
                // 地狱魔君：P1 召自爆魔 → P2 环弹幕 → P3 狂暴冲锋
                let bphase = self.enemies[boss_idx].boss.as_ref().unwrap().phase;
                if timers[0] <= 0.0 {
                    let t = if bphase == 0 { 8.0 } else { 12.0 };
                    self.boss_set_timer(boss_idx, 0, t);
                    let count = if bphase == 0 { 2 } else { 1 };
                    self.summon_minions(boss_idx, EnemyTypeId::Demon, count, 130.0);
                }
                if bphase >= 1 && timers[1] <= 0.0 {
                    let t = if bphase == 2 { 2.8 } else { 3.5 };
                    self.boss_set_timer(boss_idx, 1, t);
                    self.ring_bullets(boss_idx, 16, 240.0, 12.0, RGB_ORANGE, 3.0);
                }
                if bphase == 2 && timers[2] <= 0.0 {
                    let b = self.enemies[boss_idx].boss.as_mut().unwrap();
                    b.timers[2] = 4.0;
                    b.charge_dir = dir;
                    b.charge_t = 0.6;
                }
            }
            _ => {}
        }
    }

    /// BOSS 震地：以自身为中心的冲击环，近身才挨打（复用冲击波视觉）
    fn boss_slam(&mut self, boss_idx: usize, radius: f32, damage: f32) {
        let (bx, by) = (self.enemies[boss_idx].pos.x, self.enemies[boss_idx].pos.y);
        self.waves.push(ShockWave { x: bx, y: by, age: 0.0, max_radius: Some(radius) });
        if self.settings.shake {
            self.shake = (self.shake + 5.0).min(10.0);
        }
        let dx = self.player.pos.x - bx;
        let dy = self.player.pos.y - by;
        if dx * dx + dy * dy < radius * radius {
            self.hurt_player(damage);
        }
        spawn_particles(&mut self.particles, &mut self.rng, bx, by, RGB_DIM, 10);
    }

    fn summon_minions(&mut self, boss_idx: usize, etype: EnemyTypeId, count: u32, dist: f32) {
        if self.enemies.len() >= difficulty::MAX_ENEMIES {
            return; // 场上上限：玩家不清小怪时防无限堆积
        }
        let (bx, by) = (self.enemies[boss_idx].pos.x, self.enemies[boss_idx].pos.y);
        let def = etype.def();
        for _ in 0..count {
            let ang = self.rng.range(0.0, std::f32::consts::PI * 2.0);
            let mut pos = V2::new(bx + ang.cos() * dist, by + ang.sin() * dist);
            arena_clamp(&mut pos);
            let id = self.next_entity_id;
            self.next_entity_id += 1;
            self.enemies.push(Enemy {
                id,
                etype,
                pos,
                radius: def.radius,
                hp: def.hp,
                max_hp: def.hp,
                speed: def.speed,
                xp: def.xp,
                hit_flash: 0.0,
                fuse_left: None,
                boss: None,
            });
        }
        spawn_particles(&mut self.particles, &mut self.rng, bx, by, RGB_PURPLE, 8);
    }

    fn ring_bullets(&mut self, boss_idx: usize, count: usize, speed: f32, damage: f32, color: [f32; 3], life: f32) {
        let offset = self.rng.range(0.0, std::f32::consts::PI * 2.0);
        let pos = self.enemies[boss_idx].pos;
        for i in 0..count {
            let a = offset + (i as f32 * std::f32::consts::PI * 2.0) / count as f32;
            let d = V2::new(a.cos(), a.sin());
            self.spawn_e_bullet(pos, d, speed, damage, color, life, false);
        }
    }

    fn spawn_e_bullet(&mut self, pos: V2, dir: V2, speed: f32, damage: f32, color: [f32; 3], life: f32, zone: bool) {
        self.e_bullets.push(Bullet {
            pos,
            vel: V2::new(dir.x * speed, dir.y * speed),
            radius: 6.0,
            damage,
            life,
            color,
            zone,
        });
    }

    fn teleport_boss(&mut self, boss_idx: usize, dist: f32) {
        let (bx, by, bradius) = {
            let b = &self.enemies[boss_idx];
            (b.pos.x, b.pos.y, b.radius)
        };
        spawn_particles(&mut self.particles, &mut self.rng, bx, by, RGB_PURPLE, 12);
        // 玩家贴角时随机角度可能被 clamp 塌缩到玩家身上（贴脸瞬移秒伤），重采样保证安全距离
        let min_d = bradius + PLAYER_RADIUS + 24.0;
        let mut pos = self.player.pos;
        for _ in 0..9 {
            let ang = self.rng.range(0.0, std::f32::consts::PI * 2.0);
            pos = V2::new(self.player.pos.x + ang.cos() * dist, self.player.pos.y + ang.sin() * dist);
            arena_clamp(&mut pos);
            if pos.dist(self.player.pos) >= min_d {
                break;
            }
        }
        self.enemies[boss_idx].pos = pos;
        spawn_particles(&mut self.particles, &mut self.rng, pos.x, pos.y, RGB_PURPLE, 12);
    }

    /// BOSS 弹幕：移动、撞墙消失、命中玩家；腐肉弹到期生成毒圈
    fn update_e_bullets(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let mut hits: Vec<f32> = Vec::new(); // 本步命中的伤害（按序结算，无敌帧只吃第一发，与网页版一致）
        for bi in 0..self.e_bullets.len() {
            let b = &mut self.e_bullets[bi];
            b.life -= dt;
            b.pos.x += b.vel.x * dt;
            b.pos.y += b.vel.y * dt;
            let outside = b.pos.x.abs() > CHALL_ARENA_W / 2.0 || b.pos.y.abs() > CHALL_ARENA_H / 2.0;
            if outside {
                b.life = 0.0;
            }
            let (bpos, bradius, bdamage, mut expire_pos) = (b.pos, b.radius, b.damage, None);
            let dx = ppos.x - bpos.x;
            let dy = ppos.y - bpos.y;
            if b.life > 0.0 && dx * dx + dy * dy < (bradius + PLAYER_RADIUS) * (bradius + PLAYER_RADIUS) {
                hits.push(bdamage);
                self.e_bullets[bi].life = 0.0;
            }
            if self.e_bullets[bi].life <= 0.0 && self.e_bullets[bi].zone {
                expire_pos = Some(bpos);
            }
            if let Some(zp) = expire_pos {
                self.zones.push(Zone { pos: zp, radius: 55.0, life: 3.0 });
            }
        }
        for dmg in hits {
            self.hurt_player(dmg);
        }
        self.e_bullets.retain(|b| b.life > 0.0);
    }

    /// 毒圈：站在里面持续掉血
    fn update_zones(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let mut in_zone = false;
        for z in self.zones.iter_mut() {
            z.life -= dt;
            let dx = ppos.x - z.pos.x;
            let dy = ppos.y - z.pos.y;
            if z.life > 0.0 && dx * dx + dy * dy < z.radius * z.radius {
                in_zone = true;
            }
        }
        if in_zone {
            self.hurt_player(4.0);
        }
        self.zones.retain(|z| z.life > 0.0);
    }

    /// 关卡内使用消耗品（1/2/3 键或点击）
    pub fn use_consumable(&mut self, slot: usize) {
        if self.level.is_none() {
            return;
        }
        let Some(c) = CHALL.consumables.get(slot) else { return };
        let n = self.chall.items.get(c.id).copied().unwrap_or(0);
        if n == 0 {
            return;
        }
        // 无效使用不消耗（满血喝药 / 护盾已激活）：否则 25~15 金币买的道具被白白扣掉
        if c.id == "potion" && self.player.hp >= self.player.max_hp {
            return;
        }
        if c.id == "shield" && self.shield_active {
            return;
        }
        let (px, py) = (self.player.pos.x, self.player.pos.y);
        match c.id {
            "potion" => {
                self.heal_player(30.0);
                spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_GREEN, 6);
            }
            "bomb" => {
                // 动态边界与网页一致：击杀分裂出的新敌人也吃同一场爆炸（for..of 语义）
                let mut i = 0usize;
                while i < self.enemies.len() {
                    let e = &self.enemies[i];
                    let alive = e.hp > 0.0 && !(e.boss.is_some() && e.boss.as_ref().unwrap().cloak_t > 0.0);
                    let (ex, ey) = (e.pos.x, e.pos.y);
                    if alive {
                        self.damage_enemy_by_index(i, 80.0, ex, ey);
                    }
                    i += 1;
                }
                if self.settings.shake {
                    self.shake = (self.shake + 6.0).min(10.0);
                }
                spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_ORANGE, 20);
            }
            "shield" => {
                self.shield_active = true;
            }
            _ => {}
        }
        let cur = self.chall.items.get(c.id).copied().unwrap_or(n);
        self.chall.items.insert(c.id, cur - 1);
        self.persist();
    }

    /// 调试/自动化测试辅助：用正常伤害入口击杀当前关卡 BOSS（触发掉落与结算链路）
    pub fn debug_kill_boss(&mut self) {
        let Some(lv) = &self.level else { return };
        let boss_id = lv.boss_id;
        let Some(i) = self.enemies.iter().position(|e| e.id == boss_id) else { return };
        let (hp, x, y) = (self.enemies[i].hp, self.enemies[i].pos.x, self.enemies[i].pos.y);
        self.damage_enemy_by_index(i, hp, x, y);
    }

    pub fn restart(&mut self) {
        self.next_entity_id = 1;
        self.state = GameState::Menu;
        self.player = Self::blank_player();
        self.enemies.clear();
        self.projectiles.clear();
        self.gems.clear();
        self.potions.clear();
        self.zaps.clear();
        self.waves.clear();
        self.balls.clear();
        self.e_bullets.clear();
        self.zones.clear();
        self.damage_numbers.clear();
        self.particles.clear();
        self.obstacle_chunks.clear();
        self.arena_obstacles.clear();
        self.level = None;
        self.fear_t = 0.0;
        self.shield_active = false;
        self.last_result = None;
        self.time = 0.0;
        self.spawn_timer = 0.0;
        self.shake = 0.0;
        self.upgrade_options.clear();
        self.pending_levels = 0;
        self.coin_timer = 0.0; // 金币总量跨局保留，只重置本局计时
        self.player = self.new_player();
    }

    // ---------- 主更新 ----------

    pub fn update(&mut self, input: &mut StepInput, dt: f32) {
        // 升级/死亡状态下仍处理按键，但逻辑冻结
        let pressed = std::mem::take(&mut input.pressed);
        let has = |k: KeyAction| pressed.contains(&k);
        if self.state == GameState::Menu {
            self.menu_time += dt;
            if self.shop_msg_t > 0.0 {
                self.shop_msg_t -= dt;
            }
            if self.menu_page != MenuPage::Main {
                // 子页（角色中心/挑战者模式/商店）：Esc 返回（商店回挑战者页，其余回主页）
                if has(KeyAction::Escape) {
                    self.menu_page = if self.menu_page == MenuPage::Shop { MenuPage::Challenger } else { MenuPage::Main };
                }
                if self.menu_page == MenuPage::Chars {
                    // 角色选择页：数字键直接选角色
                    for (i, k) in [KeyAction::Digit1, KeyAction::Digit2, KeyAction::Digit3, KeyAction::Digit4]
                        .iter()
                        .enumerate()
                    {
                        if has(*k) {
                            self.set_char(i);
                        }
                    }
                }
                return;
            }
            if self.lobby_menu {
                // 大厅菜单打开：Esc 关闭，其余按键不生效
                if has(KeyAction::Escape) {
                    self.lobby_menu = false;
                }
                return;
            }
            if has(KeyAction::Escape) {
                self.lobby_menu = true;
                return;
            }
            if has(KeyAction::Enter) || has(KeyAction::Space) {
                self.start_run();
            }
            return;
        }
        if self.state == GameState::LevelUp {
            for (i, k) in [KeyAction::Digit1, KeyAction::Digit2, KeyAction::Digit3, KeyAction::Digit4]
                .iter()
                .enumerate()
            {
                if has(*k) {
                    self.pick_upgrade(i);
                }
            }
            return;
        }
        if self.state == GameState::Paused {
            // 设置子页：Esc 回主菜单页；主菜单页：Esc/回车继续游戏
            if has(KeyAction::Escape) {
                if self.pause_page == PausePage::Settings {
                    self.pause_page = PausePage::Main;
                } else {
                    self.state = GameState::Playing;
                }
            } else if has(KeyAction::Enter) && self.pause_page == PausePage::Main {
                self.state = GameState::Playing;
            }
            return;
        }
        if self.state == GameState::Dead {
            if has(KeyAction::Enter) {
                self.start_run();
            } else if has(KeyAction::Escape) {
                self.restart(); // 回大厅
            }
            return;
        }
        if self.state == GameState::Result {
            // 关卡结算：回车重试，Esc 返回选关
            if has(KeyAction::Enter) && self.last_result.is_some() {
                let idx = self.last_result.as_ref().unwrap().idx;
                self.start_level(idx);
            } else if has(KeyAction::Escape) {
                self.restart();
                self.menu_page = MenuPage::Challenger;
            }
            return;
        }

        // Esc 打开暂停/设置（总是回到主菜单页）
        if has(KeyAction::Escape) {
            self.state = GameState::Paused;
            self.pause_page = PausePage::Main;
            return;
        }

        // 手动技能触发
        let axis = input.axis;
        if has(KeyAction::Space) {
            self.try_skill(SkillKind::Dash, axis);
        }
        if has(KeyAction::KeyQ) {
            self.try_skill(SkillKind::Shockwave, axis);
        }
        if has(KeyAction::KeyE) {
            self.try_skill(SkillKind::Ball, axis);
        }
        if has(KeyAction::Digit1) {
            self.use_consumable(0);
        }
        if has(KeyAction::Digit2) {
            self.use_consumable(1);
        }
        if has(KeyAction::Digit3) {
            self.use_consumable(2);
        }

        self.fear_t = (self.fear_t - dt).max(0.0);
        if self.level.is_some() {
            // 挑战者关卡：无生存金币/无刷新器，走关卡流程
            self.update_level(dt);
            if self.state != GameState::Playing {
                return; // 本帧内通关/失败
            }
            self.update_e_bullets(dt);
            self.update_zones(dt);
        } else {
            self.time += dt;
            // 生存奖励：每存活 COIN_SURVIVE_SECONDS 秒获得 1 金币（升级/暂停冻结时不计）
            self.coin_timer += dt;
            if self.coin_timer >= COIN_SURVIVE_SECONDS {
                self.coin_timer -= COIN_SURVIVE_SECONDS;
                self.coins += 1;
                self.persist();
            }
            self.update_spawner(dt);
        }
        self.update_player(dt, axis);
        self.update_skills(dt);
        self.update_enemies(dt);
        self.update_weapons(dt);
        self.update_projectiles(dt);
        self.update_balls(dt);
        self.update_gems(dt);
        self.update_potions();
        self.update_effects(dt);
        self.shake = (self.shake - dt * 12.0).max(0.0);
    }

    // ---------- 障碍物 ----------

    fn generate_chunk_obstacles(&self, cx: i32, cy: i32) -> Vec<Obstacle> {
        let mut rng = ChunkRng::new(cx, cy);
        let span = (OBSTACLE_MAX_PER_CHUNK - OBSTACLE_MIN_PER_CHUNK + 1) as f32;
        let count = OBSTACLE_MIN_PER_CHUNK + (rng.next() * span) as u32;
        let kinds = [ObstacleKind::Tree, ObstacleKind::Rock, ObstacleKind::Bush]; // arenaOnly 不生成
        let mut out = Vec::new();
        for _ in 0..count {
            let x = (cx as f32 + rng.next()) * OBSTACLE_CHUNK_SIZE;
            let y = (cy as f32 + rng.next()) * OBSTACLE_CHUNK_SIZE;
            if x.hypot(y) < OBSTACLE_KEEP_CLEAR_RADIUS {
                continue; // 出生点保持空旷
            }
            let kind = kinds[(rng.next() * kinds.len() as f32) as usize];
            out.push(Obstacle { kind, x, y });
        }
        out
    }

    /// 取某点周围 3×3 分块内的障碍物（逻辑用）；关卡模式返回竞技场静态障碍
    fn nearby_obstacles_owned(&self, x: f32, y: f32) -> Vec<Obstacle> {
        if self.level.is_some() {
            return self.arena_obstacles.clone();
        }
        self.obstacles_around(x, y, 1)
    }

    /// 渲染/调试用：取指定分块半径内的障碍物
    pub fn obstacles_around(&self, x: f32, y: f32, chunk_range: i32) -> Vec<Obstacle> {
        let cs = OBSTACLE_CHUNK_SIZE;
        let cx = (x / cs).floor() as i32;
        let cy = (y / cs).floor() as i32;
        let mut out = Vec::new();
        for gx in (cx - chunk_range)..=(cx + chunk_range) {
            for gy in (cy - chunk_range)..=(cy + chunk_range) {
                if let Some(list) = self.obstacle_chunks.get(&(gx, gy)) {
                    out.extend(list.iter().cloned());
                }
            }
        }
        out
    }

    /// 渲染用：围绕一点收集可见障碍（缺失分块先确定性生成并缓存）
    pub fn collect_visible_obstacles(&mut self, x: f32, y: f32, chunk_range: i32) -> Vec<Obstacle> {
        let cs = OBSTACLE_CHUNK_SIZE;
        let cx = (x / cs).floor() as i32;
        let cy = (y / cs).floor() as i32;
        for gx in (cx - chunk_range)..=(cx + chunk_range) {
            for gy in (cy - chunk_range)..=(cy + chunk_range) {
                if !self.obstacle_chunks.contains_key(&(gx, gy)) {
                    let list = self.generate_chunk_obstacles(gx, gy);
                    self.obstacle_chunks.insert((gx, gy), list);
                }
            }
        }
        self.obstacles_around(x, y, chunk_range)
    }

    // ---------- 玩家 ----------

    fn update_player(&mut self, dt: f32, mut axis: V2) {
        if self.fear_t > 0.0 {
            // 恐惧：操作反向
            axis.x = -axis.x;
            axis.y = -axis.y;
        }
        let moving = axis.x != 0.0 || axis.y != 0.0;
        let dist = PLAYER_SPEED * self.player.stats.speed_mul * dt;
        {
            let p = &mut self.player;
            p.pos.x += axis.x * dist;
            p.pos.y += axis.y * dist;
            p.moving = moving;
            // 每 20px 换一帧跑动动画
            p.run_phase = if moving { p.run_phase + dist / 20.0 } else { 0.0 };
            if moving {
                let len = axis.len();
                p.facing = V2::new(axis.x / len, axis.y / len);
            }
        }
        let mut pos = self.player.pos;
        let obstacles = self.nearby_obstacles_owned(pos.x, pos.y);
        push_out_obstacles(&mut pos, PLAYER_RADIUS, &obstacles);
        if self.level.is_some() {
            arena_clamp(&mut pos); // 竞技场边界
        }
        self.player.pos = pos;
        // 缓慢自然回复
        let p = &mut self.player;
        if p.stats.regen > 0.0 && p.hp < p.max_hp {
            p.hp = p.max_hp.min(p.hp + p.stats.regen * dt);
        }
        if p.invuln > 0.0 {
            p.invuln -= dt;
        }
    }

    fn hurt_player(&mut self, damage: f32) {
        if self.debug_god {
            return;
        }
        if self.player.invuln > 0.0 {
            return;
        }
        if self.shield_active {
            // 护盾抵挡一次伤害
            self.shield_active = false;
            self.player.invuln = 0.6;
            let (px, py) = (self.player.pos.x, self.player.pos.y);
            spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_SHIELD, 10);
            return;
        }
        if let Some(lv) = &mut self.level {
            lv.no_damage = false; // 受击锁 3 星
        }
        self.player.hp -= damage;
        self.player.invuln = PLAYER_INVULN_TIME;
        if self.settings.shake {
            self.shake = (self.shake + 4.0).min(10.0);
        }
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            if self.level.is_some() {
                self.finish_level(false);
                return;
            }
            self.state = GameState::Dead;
            // 结算纪录
            if self.time as f64 > self.best_time {
                self.best_time = self.time as f64;
            }
            if self.player.kills > self.best_kills {
                self.best_kills = self.player.kills;
            }
            self.persist();
        }
    }

    // ---------- 手动技能 ----------

    pub fn try_skill(&mut self, kind: SkillKind, axis: V2) {
        let Some(sk_idx) = self.player.skills.iter().position(|s| s.kind == kind) else { return };
        if self.player.skills[sk_idx].timer > 0.0 {
            return;
        }
        self.player.skills[sk_idx].timer = skill_def(kind).cooldown;
        match kind {
            SkillKind::Dash => {
                let cfg = skill_def(SkillKind::Dash);
                let mut axis = axis;
                if self.fear_t > 0.0 {
                    axis.x = -axis.x;
                    axis.y = -axis.y; // 恐惧反向：与移动方向一致
                }
                let d = if axis.x != 0.0 || axis.y != 0.0 { axis } else { self.player.facing };
                {
                    let sk = &mut self.player.skills[sk_idx];
                    sk.dir = d;
                    sk.active = cfg.duration;
                }
                self.player.invuln = self.player.invuln.max(cfg.invuln);
                let (px, py) = (self.player.pos.x, self.player.pos.y);
                spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_ACCENT, 8);
            }
            SkillKind::Shockwave => {
                let cfg = skill_def(SkillKind::Shockwave);
                let (px, py) = (self.player.pos.x, self.player.pos.y);
                self.waves.push(ShockWave { x: px, y: py, age: 0.0, max_radius: None });
                if self.settings.shake {
                    self.shake = (self.shake + 5.0).min(10.0);
                }
                let dmg_mul = self.player.stats.damage_mul;
                // 动态边界：同帧分裂的新敌人也受击（与网页 for..of 一致）
                let mut i = 0usize;
                while i < self.enemies.len() {
                    let e = &self.enemies[i];
                    let (ex, ey) = (e.pos.x, e.pos.y);
                    let er = e.radius;
                    let dx = ex - px;
                    let dy = ey - py;
                    let d = dx.hypot(dy);
                    let rr = cfg.radius + er;
                    if d < rr {
                        let dmg = (cfg.damage * dmg_mul).round();
                        self.damage_enemy_by_index(i, dmg, ex, ey);
                        // 击退（瞬时位移，随后仍会被障碍物/边界逻辑约束）
                        let push = cfg.knockback * (1.0 - d / rr) + 20.0;
                        let e = &mut self.enemies[i];
                        e.pos.x += (dx / d.max(1.0)) * push;
                        e.pos.y += (dy / d.max(1.0)) * push;
                    }
                    i += 1;
                }
                spawn_particles(&mut self.particles, &mut self.rng, px, py, RGB_ACCENT, 12);
            }
            SkillKind::Ball => {
                // 浪子踢球：朝最近敌人踢出（无敌人则朝面向方向），撞飞沿途敌人、撞墙反弹
                let cfg = skill_def(SkillKind::Ball);
                let (px, py) = (self.player.pos.x, self.player.pos.y);
                let dmg_mul = self.player.stats.damage_mul;
                let target = self.nearest_enemy_index();
                let mut d = self.player.facing;
                if let Some(ti) = target {
                    let tpos = self.enemies[ti].pos;
                    let dx = tpos.x - px;
                    let dy = tpos.y - py;
                    let len = dx.hypot(dy).max(1.0);
                    d = V2::new(dx / len, dy / len);
                }
                self.balls.push(Ball {
                    pos: V2::new(px + d.x * 20.0, py + d.y * 20.0),
                    vel: V2::new(d.x * cfg.speed, d.y * cfg.speed),
                    radius: cfg.radius,
                    damage: (cfg.damage * dmg_mul).round(),
                    life: cfg.life,
                    age: 0.0,
                    spin: 0.0,
                    hit_map: HashMap::new(),
                });
                if self.settings.shake {
                    self.shake = (self.shake + 2.0).min(10.0);
                }
                spawn_particles(&mut self.particles, &mut self.rng, px + d.x * 16.0, py + d.y * 16.0, RGB_WHITE, 6);
            }
        }
    }

    fn update_skills(&mut self, dt: f32) {
        let cfg = skill_def(SkillKind::Dash);
        let mut dash_move = V2::ZERO;
        {
            for sk in self.player.skills.iter_mut() {
                if sk.timer > 0.0 {
                    sk.timer -= dt;
                }
                if sk.kind == SkillKind::Dash && sk.active > 0.0 {
                    sk.active -= dt;
                    dash_move = V2::new(sk.dir.x * cfg.dash_speed * dt, sk.dir.y * cfg.dash_speed * dt);
                }
            }
        }
        if dash_move != V2::ZERO {
            let mut pos = self.player.pos;
            pos.x += dash_move.x;
            pos.y += dash_move.y;
            spawn_particles(&mut self.particles, &mut self.rng, pos.x, pos.y, RGB_ACCENT, 1);
            // 冲刺位移也要过障碍物碰撞 + 竞技场边界（否则贴边向外冲刺会出一帧场）
            let obstacles = self.nearby_obstacles_owned(pos.x, pos.y);
            push_out_obstacles(&mut pos, PLAYER_RADIUS, &obstacles);
            if self.level.is_some() {
                arena_clamp(&mut pos);
            }
            self.player.pos = pos;
        }
    }

    /// 浪子踢球：飞行、撞实心障碍物反弹、命中敌人伤害并沿球速方向击退
    fn update_balls(&mut self, dt: f32) {
        let cfg = skill_def(SkillKind::Ball);
        for bi in 0..self.balls.len() {
            {
                let b = &mut self.balls[bi];
                b.age += dt;
                b.life -= dt;
                b.pos.x += b.vel.x * dt;
                b.pos.y += b.vel.y * dt;
                b.spin += dt * 14.0;
            }
            let mut bpos = self.balls[bi].pos;
            let mut bvel = self.balls[bi].vel;
            let bradius = self.balls[bi].radius;
            let bage = self.balls[bi].age;
            let bdamage = self.balls[bi].damage;
            // 竞技场内撞墙反弹（按球半径留边，避免半颗球陷进墙里）
            if self.level.is_some() {
                let hw = CHALL_ARENA_W / 2.0 - bradius;
                let hh = CHALL_ARENA_H / 2.0 - bradius;
                if bpos.x.abs() > hw || bpos.y.abs() > hh {
                    if bpos.x.abs() > hw {
                        bvel.x = -bvel.x;
                    }
                    if bpos.y.abs() > hh {
                        bvel.y = -bvel.y;
                    }
                    bpos.x = bpos.x.clamp(-hw, hw);
                    bpos.y = bpos.y.clamp(-hh, hh);
                    spawn_particles(&mut self.particles, &mut self.rng, bpos.x, bpos.y, RGB_DIM, 4);
                }
            }
            // 撞实心障碍物：沿碰撞法线反射并推出（碰撞圆心在锚点上方）
            let obstacles = self.nearby_obstacles_owned(bpos.x, bpos.y);
            for o in &obstacles {
                let t = obstacle_type(o.kind);
                if !t.solid {
                    continue;
                }
                let cx = o.x;
                let cy = o.y - t.radius;
                let dx = bpos.x - cx;
                let dy = bpos.y - cy;
                let rr = t.radius + bradius;
                if dx * dx + dy * dy < rr * rr {
                    let d = dx.hypot(dy).max(1.0);
                    let nx = dx / d;
                    let ny = dy / d;
                    let dot = bvel.x * nx + bvel.y * ny;
                    bvel.x -= 2.0 * dot * nx;
                    bvel.y -= 2.0 * dot * ny;
                    bpos.x = cx + nx * rr;
                    bpos.y = cy + ny * rr;
                    spawn_particles(&mut self.particles, &mut self.rng, bpos.x, bpos.y, RGB_DIM, 4);
                }
            }
            {
                let b = &mut self.balls[bi];
                b.pos = bpos;
                b.vel = bvel;
            }
            // 命中敌人：伤害 + 击退；同一敌人按冷却计（反弹回来还能再撞一次）
            // 动态边界：同帧分裂的新敌人也吃碰撞（与网页 for..of 一致）
            let mut i = 0usize;
            while i < self.enemies.len() {
                let e = &self.enemies[i];
                if e.hp <= 0.0 {
                    i += 1;
                    continue;
                }
                let eid = e.id;
                let next_hit = self.balls[bi].hit_map.get(&eid).copied().unwrap_or(0.0);
                if bage < next_hit {
                    i += 1;
                    continue;
                }
                let (ex, ey, er) = (e.pos.x, e.pos.y, e.radius);
                let dx = ex - bpos.x;
                let dy = ey - bpos.y;
                let rr = er + bradius;
                if dx * dx + dy * dy < rr * rr {
                    self.damage_enemy_by_index(i, bdamage, ex, ey);
                    let d = bvel.len().max(1.0);
                    let e = &mut self.enemies[i];
                    e.pos.x += (bvel.x / d) * cfg.knockback;
                    e.pos.y += (bvel.y / d) * cfg.knockback;
                    spawn_particles(&mut self.particles, &mut self.rng, bpos.x, bpos.y, RGB_WHITE, 5);
                    self.balls[bi].hit_map.insert(eid, bage + cfg.hit_cooldown);
                }
                i += 1;
            }
        }
        self.balls.retain(|b| b.life > 0.0);
    }

    // ---------- 敌人 ----------

    fn update_spawner(&mut self, dt: f32) {
        self.spawn_timer -= dt;
        if self.spawn_timer > 0.0 {
            return;
        }
        self.spawn_timer = difficulty::spawn_interval(self.time);

        let available: Vec<&EnemyDef> = ENEMY_TYPES
            .iter()
            .filter(|t| self.time >= t.unlock_at && t.spawnable)
            .collect();
        let total_weight: f32 = available.iter().map(|t| t.weight).sum();
        let batch = difficulty::spawn_batch(self.time);

        for _ in 0..batch {
            if self.enemies.len() >= difficulty::MAX_ENEMIES {
                return;
            }
            // 视野外一圈随机方向刷新
            let angle = self.rng.range(0.0, std::f32::consts::PI * 2.0);
            let dist = difficulty::SPAWN_DISTANCE + self.rng.range(0.0, 80.0);
            let mut roll = self.rng.f32() * total_weight;
            let mut etype = available[0].id;
            for t in &available {
                roll -= t.weight;
                if roll <= 0.0 {
                    etype = t.id;
                    break;
                }
            }
            let x = self.player.pos.x + angle.cos() * dist;
            let y = self.player.pos.y + angle.sin() * dist;
            self.spawn_enemy(etype, x, y);
        }
    }

    fn spawn_enemy(&mut self, etype: EnemyTypeId, x: f32, y: f32) {
        let def = etype.def();
        let hp = def.hp * difficulty::hp_scale(self.time);
        let speed = def.speed * difficulty::speed_scale(self.time);
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        self.enemies.push(Enemy {
            id,
            etype,
            pos: V2::new(x, y),
            radius: def.radius,
            hp,
            max_hp: hp,
            speed,
            xp: def.xp,
            hit_flash: 0.0,
            fuse_left: None,
            boss: None,
        });
    }

    fn update_enemies(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let mut detonations: Vec<(usize, f32, f32)> = Vec::new();
        let mut contacts: Vec<f32> = Vec::new();
        let n = self.enemies.len();
        for i in 0..n {
            // ---- 相位 1：移动/引信/闪光（持有 enemies[i] 可变借用的块）----
            let mut skip_rest = false;
            let mut epos;
            let dist;
            {
                let e = &mut self.enemies[i];
                if e.hp <= 0.0 {
                    continue;
                }
                if e.hit_flash > 0.0 {
                    e.hit_flash -= dt;
                }
                let dx = ppos.x - e.pos.x;
                let dy = ppos.y - e.pos.y;
                dist = dx.hypot(dy);
                // BOSS 的追击/冲刺位移由 updateBossAI 全权负责（蓄力阶段应静止），
                // 这里若再追击一次会叠加成双倍移速、且蓄力预告与实际位移不符
                if e.boss.is_none() && dist > 1.0 {
                    e.pos.x += (dx / dist) * e.speed * dt;
                    e.pos.y += (dy / dist) * e.speed * dt;
                }
                // 自爆恶魔：靠近点燃引信，倒计时结束爆炸（BOSS 本体不受自爆逻辑影响）
                if e.etype == EnemyTypeId::Demon && e.boss.is_none() {
                    let def = EnemyTypeId::Demon.def();
                    if e.fuse_left.is_none() {
                        if dist < def.fuse_radius + PLAYER_RADIUS {
                            e.fuse_left = Some(def.fuse_time);
                            let (ex, ey) = (e.pos.x, e.pos.y);
                            spawn_particles(&mut self.particles, &mut self.rng, ex, ey, RGB_ORANGE, 5);
                        }
                    } else {
                        e.fuse_left = Some(e.fuse_left.unwrap() - dt);
                        if e.fuse_left.unwrap() <= 0.0 {
                            detonations.push((i, e.pos.x, e.pos.y));
                            skip_rest = true;
                        }
                    }
                }
                epos = e.pos;
            }
            if skip_rest {
                continue;
            }
            // ---- 相位 2：碰撞推离 / 边界 / 接触（&self 读取 + 索引写回）----
            let (eradius, is_ghost) = {
                let e = &self.enemies[i];
                (e.radius, e.etype != EnemyTypeId::Ghost)
            };
            if !is_ghost {
                let mut p = epos;
                let obstacles = self.nearby_obstacles_owned(p.x, p.y);
                push_out_obstacles(&mut p, eradius, &obstacles);
                epos = p;
                self.enemies[i].pos = p;
            }
            if self.level.is_some() {
                arena_clamp(&mut epos); // 竞技场边界
                self.enemies[i].pos = epos;
            }
            // 接触玩家（伤害延后统一结算：无敌帧保证一帧只吃一发，与网页版逐次调用等价）
            if dist < eradius + PLAYER_RADIUS {
                let contact = {
                    let e = &self.enemies[i];
                    match &e.boss {
                        Some(b) => b.contact,
                        None => e.etype.def().contact_damage,
                    }
                };
                contacts.push(contact);
            }
        }
        let had_detonations = !detonations.is_empty();
        for &(di, dx_, dy_) in &detonations {
            self.detonate(di, dx_, dy_);
        }
        if had_detonations {
            self.enemies.retain(|e| e.hp > 0.0);
        }
        for dmg in contacts {
            self.hurt_player(dmg);
        }
        self.separate_enemies();
    }

    /// 恶魔自爆：伤玩家、误伤周围敌人，自身移除且不掉落
    fn detonate(&mut self, idx: usize, ex: f32, ey: f32) {
        let def = EnemyTypeId::Demon.def();
        let pdx = self.player.pos.x - ex;
        let pdy = self.player.pos.y - ey;
        let prr = def.blast_radius + PLAYER_RADIUS;
        if pdx * pdx + pdy * pdy < prr * prr {
            self.hurt_player(def.blast_damage);
        }
        // 动态边界：自爆误伤致死分裂出的新敌人也吃伤害（与网页 for..of 一致）
        let mut i = 0usize;
        while i < self.enemies.len() {
            if i == idx || self.enemies[i].hp <= 0.0 {
                i += 1;
                continue;
            }
            let o = &self.enemies[i];
            let (ox, oy, orad) = (o.pos.x, o.pos.y, o.radius);
            let dx = ox - ex;
            let dy = oy - ey;
            let rr = def.blast_radius + orad;
            if dx * dx + dy * dy < rr * rr {
                self.damage_enemy_by_index(i, def.blast_enemy_damage, ox, oy);
            }
            i += 1;
        }
        spawn_particles(&mut self.particles, &mut self.rng, ex, ey, RGB_ORANGE, 22);
        spawn_particles(&mut self.particles, &mut self.rng, ex, ey, RGB_DARK, 12);
        if self.settings.shake {
            self.shake = (self.shake + 6.0).min(10.0);
        }
        self.enemies[idx].hp = 0.0; // 直接移除：不走 killEnemy，自爆不掉经验/血瓶
    }

    /// 粗网格分离，避免同屏怪物完全重叠成一团
    fn separate_enemies(&mut self) {
        let cell = 64.0f32;
        let n = self.enemies.len();
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, e) in self.enemies.iter().enumerate() {
            let key = ((e.pos.x / cell).floor() as i32, (e.pos.y / cell).floor() as i32);
            grid.entry(key).or_default().push(i);
        }
        for i in 0..n {
            let (cx, cy) = {
                let e = &self.enemies[i];
                ((e.pos.x / cell).floor() as i32, (e.pos.y / cell).floor() as i32)
            };
            for gx in (cx - 1)..=(cx + 1) {
                for gy in (cy - 1)..=(cy + 1) {
                    let Some(list) = grid.get(&(gx, gy)) else { continue };
                    for &j in list {
                        if j <= i {
                            continue; // 每对只处理一次（id 顺序 == 索引顺序）
                        }
                        let (dx, dy, min_dist) = {
                            let e = &self.enemies[i];
                            let o = &self.enemies[j];
                            (o.pos.x - e.pos.x, o.pos.y - e.pos.y, e.radius + o.radius)
                        };
                        let d2 = dx * dx + dy * dy;
                        if d2 > 0.01 && d2 < min_dist * min_dist {
                            let d = d2.sqrt();
                            let push = (min_dist - d) / 2.0;
                            let e = &mut self.enemies[i];
                            e.pos.x -= (dx / d) * push;
                            e.pos.y -= (dy / d) * push;
                            let o = &mut self.enemies[j];
                            o.pos.x += (dx / d) * push;
                            o.pos.y += (dy / d) * push;
                        }
                    }
                }
            }
        }
    }

    /// 伤害入口（按索引；ex/ey 为受击位置，用于浮字）
    fn damage_enemy_by_index(&mut self, idx: usize, damage: f32, ex: f32, ey: f32) {
        let e = &mut self.enemies[idx];
        if e.hp <= 0.0 {
            return; // 已死亡：防止同帧多伤害源对尸体重复结算（多杀计数/重复掉落/分裂翻倍）
        }
        if e.boss.is_some() && e.boss.as_ref().unwrap().cloak_t > 0.0 {
            return; // 隐身中无敌
        }
        e.hp -= damage;
        e.hit_flash = 0.1;
        let eradius = e.radius;
        let etype = e.etype;
        let show_numbers = self.settings.damage_numbers;
        if show_numbers {
            let jitter = self.rng.range(-8.0, 8.0);
            self.damage_numbers.push(DamageNumber {
                pos: V2::new(ex + jitter, ey - eradius),
                value: damage,
                life: 0.6,
                kind: DamageKind::Damage,
            });
        }
        let dead = e.hp <= 0.0;
        if dead {
            self.kill_enemy(etype, ex, ey, eradius);
        }
    }

    fn kill_enemy(&mut self, etype: EnemyTypeId, ex: f32, ey: f32, eradius: f32) {
        self.player.kills += 1;
        spawn_particles(&mut self.particles, &mut self.rng, ex, ey, RGB_RED, 6);
        // 幸存者模式掉经验宝石；关卡模式靠通关奖励
        if self.level.is_none() && self.gems.len() < GEM_MAX_COUNT {
            self.gems.push(Gem { pos: V2::new(ex, ey), xp: etype.def().xp, magnetized: false });
        }
        // 小概率掉落血瓶
        if self.rng.f32() < POTION_DROP_CHANCE {
            self.potions.push(Potion {
                pos: V2::new(ex, ey),
                bob: self.rng.f32() * std::f32::consts::PI * 2.0,
            });
        }
        // 史莱姆死亡分裂成两只小史莱姆
        if let Some(split) = etype.def().split_into {
            let offset = eradius * 0.8;
            let y1 = ey + self.rng.range(-6.0, 6.0);
            let y2 = ey + self.rng.range(-6.0, 6.0);
            self.spawn_enemy(split, ex - offset, y1);
            self.spawn_enemy(split, ex + offset, y2);
        }
    }

    // ---------- 武器与投射物 ----------

    /// 最近敌人索引（None = 无）
    fn nearest_enemy_index(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        let mut best_d2 = f32::INFINITY;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 {
                continue; // 尸体不作为目标
            }
            if e.boss.is_some() && e.boss.as_ref().unwrap().cloak_t > 0.0 {
                continue; // 隐身 BOSS 不作为目标（子弹会被无敌吞掉）
            }
            let dx = e.pos.x - self.player.pos.x;
            let dy = e.pos.y - self.player.pos.y;
            let d2 = dx * dx + dy * dy;
            if d2 < best_d2 {
                best_d2 = d2;
                best = Some(i);
            }
        }
        best
    }

    fn update_weapons(&mut self, dt: f32) {
        for wi in 0..self.player.weapons.len() {
            {
                let wp = &mut self.player.weapons[wi];
                wp.age += dt;
                wp.timer -= dt;
            }
            let kind = self.player.weapons[wi].kind;
            if kind == WeaponKind::Orb {
                self.update_orb(wi);
                continue;
            }
            if kind == WeaponKind::Lightning {
                self.update_lightning(wi, dt);
                continue;
            }
            let wt = kind.def();
            let timer = self.player.weapons[wi].timer;
            if timer > 0.0 {
                continue;
            }
            let target = self.nearest_enemy_index();
            let Some(ti) = target else {
                self.player.weapons[wi].timer = 0.0; // 无目标时待命，出现敌人立即开火
                continue;
            };
            let (stats, ppos) = (self.player.stats, self.player.pos);
            let (w_damage_mul, w_multishot, w_extra_count, w_blast_mul) = {
                let wp = &self.player.weapons[wi];
                (wp.damage_mul, wp.multishot, wp.extra_count, wp.blast_mul)
            };
            self.player.weapons[wi].timer = wt.cooldown * stats.cooldown_mul;
            let tpos = self.enemies[ti].pos;
            let dx = tpos.x - ppos.x;
            let dy = tpos.y - ppos.y;
            // 飞刀多重投射 / 回旋镖与战斧的多枚投掷：扇形散射
            let shots = if kind == WeaponKind::Knife { w_multishot } else { 1 + w_extra_count };
            let spread = if kind == WeaponKind::Knife { 0.12f32 } else { 0.22 }; // 相邻弹道夹角（弧度）
            let base_angle = dy.atan2(dx);
            for s in 0..shots {
                if self.projectiles.len() >= difficulty::MAX_PROJECTILES {
                    break;
                }
                let a = base_angle + (s as f32 - (shots as f32 - 1.0) / 2.0) * spread;
                self.projectiles.push(Projectile {
                    kind,
                    pos: ppos,
                    vel: V2::new(a.cos() * wt.speed, a.sin() * wt.speed),
                    radius: wt.radius,
                    damage: (wt.damage * stats.damage_mul * w_damage_mul).round(),
                    life: wt.max_life,
                    age: 0.0,
                    phase: if kind == WeaponKind::Boomerang { Some(ProjPhase::Out) } else { None },
                    hit_map: HashMap::new(),
                    hit_cooldown: wt.hit_cooldown,
                    blast_mul: w_blast_mul,
                });
            }
        }
    }

    /// 闪电链：无投射物，瞬间命中并向附近敌人跳跃，逐跳衰减
    fn update_lightning(&mut self, wi: usize, dt: f32) {
        let wt = WeaponKind::Lightning.def();
        {
            let wp = &mut self.player.weapons[wi];
            wp.timer -= dt;
            if wp.timer > 0.0 {
                return;
            }
        }
        let Some(cur0) = self.nearest_enemy_index() else {
            self.player.weapons[wi].timer = 0.0;
            return;
        };
        let stats = self.player.stats;
        let (w_damage_mul, w_extra_hops) = {
            let wp = &self.player.weapons[wi];
            (wp.damage_mul, wp.extra_hops)
        };
        self.player.weapons[wi].timer = wt.cooldown * stats.cooldown_mul;
        let mut from = self.player.pos;
        let mut hit_ids: Vec<u32> = Vec::new();
        let hops = wt.hops as u32 + w_extra_hops;
        let mut cur = Some(cur0);
        let mut i = 0u32;
        while i < hops {
            let Some(ci) = cur else { break };
            let dmg = (wt.damage * stats.damage_mul * w_damage_mul * wt.falloff.powi(i as i32)).round();
            let (cx, cy) = (self.enemies[ci].pos.x, self.enemies[ci].pos.y);
            let target_pos = self.enemies[ci].pos;
            let target_id = self.enemies[ci].id;
            self.damage_enemy_by_index(ci, dmg, cx, cy);
            hit_ids.push(target_id);
            self.zaps.push(Zap { from, to: target_pos, life: 0.18 });
            from = target_pos;
            // 找下一个跳板：附近、存活、未被打过
            let mut next: Option<usize> = None;
            let mut best_d2 = wt.chain_radius * wt.chain_radius;
            for (ei, e) in self.enemies.iter().enumerate() {
                if hit_ids.contains(&e.id) || e.hp <= 0.0 {
                    continue;
                }
                let dx = e.pos.x - from.x;
                let dy = e.pos.y - from.y;
                let d2 = dx * dx + dy * dy;
                if d2 < best_d2 {
                    best_d2 = d2;
                    next = Some(ei);
                }
            }
            cur = next;
            i += 1;
        }
        spawn_particles(&mut self.particles, &mut self.rng, from.x, from.y, RGB_YELLOW2, 6);
    }

    /// 环绕之球：常驻实体，按相位旋转并按命中冷却造成伤害
    fn update_orb(&mut self, wi: usize) {
        let wt = WeaponKind::Orb.def();
        let stats = self.player.stats;
        let ppos = self.player.pos;
        // 相位推进
        self.player.weapons[wi].angle += wt.orbit_speed * DT;
        let (wp_age, wp_damage_mul, w_extra_count, angle) = {
            let wp = &self.player.weapons[wi];
            (wp.age, wp.damage_mul, wp.extra_count, wp.angle)
        };
        let count = wt.orb_count as u32 + w_extra_count;
        for i in 0..count {
            let a = angle + (i as f32 * std::f32::consts::PI * 2.0) / count as f32;
            let ox = ppos.x + a.cos() * wt.orbit_radius;
            let oy = ppos.y + a.sin() * wt.orbit_radius;
            // 动态边界：同帧分裂的新敌人也会被球碰到（与网页 for..of 一致）
            let mut ei = 0usize;
            while ei < self.enemies.len() {
                let e = &self.enemies[ei];
                let eid = e.id;
                let next_hit = self.player.weapons[wi].hit_map.get(&eid).copied().unwrap_or(0.0);
                if wp_age < next_hit {
                    ei += 1;
                    continue;
                }
                let (ex, ey, er) = (e.pos.x, e.pos.y, e.radius);
                let dx = ex - ox;
                let dy = ey - oy;
                let rr = er + wt.radius;
                if dx * dx + dy * dy < rr * rr {
                    let dmg = (wt.damage * stats.damage_mul * wp_damage_mul).round();
                    self.damage_enemy_by_index(ei, dmg, ex, ey);
                    self.player.weapons[wi].hit_map.insert(eid, wp_age + wt.hit_cooldown);
                }
                ei += 1;
            }
        }
    }

    /// 火球命中或到期时爆炸，波及范围内所有敌人
    fn explode(&mut self, pr_idx: usize) {
        let (ppos, pdamage, pblast_mul) = {
            let pr = &self.projectiles[pr_idx];
            (pr.pos, pr.damage, pr.blast_mul)
        };
        let blast = WeaponKind::Fireball.def().blast_radius * pblast_mul;
        // 动态边界：爆炸致死分裂的新敌人也吃伤害（与网页 for..of 一致）
        let mut ei = 0usize;
        while ei < self.enemies.len() {
            let e = &self.enemies[ei];
            let (ex, ey, er) = (e.pos.x, e.pos.y, e.radius);
            let dx = ex - ppos.x;
            let dy = ey - ppos.y;
            let rr = blast + er;
            if dx * dx + dy * dy < rr * rr {
                self.damage_enemy_by_index(ei, pdamage, ex, ey);
            }
            ei += 1;
        }
        spawn_particles(&mut self.particles, &mut self.rng, ppos.x, ppos.y, RGB_ORANGE, 14);
        spawn_particles(&mut self.particles, &mut self.rng, ppos.x, ppos.y, RGB_YELLOW2, 8);
        if self.settings.shake {
            self.shake = (self.shake + 3.0).min(10.0);
        }
    }

    fn update_projectiles(&mut self, dt: f32) {
        let boomerang_out_time = WeaponKind::Boomerang.def().out_time;
        let boomerang_speed = WeaponKind::Boomerang.def().speed;
        let ppos = self.player.pos;
        for pi in 0..self.projectiles.len() {
            {
                let pr = &mut self.projectiles[pi];
                pr.age += dt;
                // 回旋镖两段飞行：直线飞出 → 折返追踪玩家，回到身边消失
                if pr.kind == WeaponKind::Boomerang {
                    if pr.phase == Some(ProjPhase::Out) && pr.age >= boomerang_out_time {
                        pr.phase = Some(ProjPhase::Return);
                    }
                    if pr.phase == Some(ProjPhase::Return) {
                        let dx = ppos.x - pr.pos.x;
                        let dy = ppos.y - pr.pos.y;
                        let d = dx.hypot(dy);
                        if d < 20.0 {
                            pr.life = 0.0;
                        } else {
                            pr.vel.x = (dx / d) * boomerang_speed;
                            pr.vel.y = (dy / d) * boomerang_speed;
                        }
                    }
                }
                pr.pos.x += pr.vel.x * dt;
                pr.pos.y += pr.vel.y * dt;
                pr.life -= dt;
            }
            let (ppos2, pradius, pdamage, page, pkind, phit_cd, plife) = {
                let pr = &self.projectiles[pi];
                (pr.pos, pr.radius, pr.damage, pr.age, pr.kind, pr.hit_cooldown, pr.life)
            };
            if plife <= 0.0 {
                continue;
            }
            // 竞技场内撞墙消失（火球原地爆炸）
            if self.level.is_some() && (ppos2.x.abs() > CHALL_ARENA_W / 2.0 || ppos2.y.abs() > CHALL_ARENA_H / 2.0) {
                if pkind == WeaponKind::Fireball {
                    self.explode(pi);
                }
                self.projectiles[pi].life = 0.0;
                continue;
            }
            // 撞上实心障碍物消失（回旋镖折返阶段可穿过，避免卡死在障碍物里）
            if !(pkind == WeaponKind::Boomerang && self.projectiles[pi].phase == Some(ProjPhase::Return)) {
                let obstacles = self.nearby_obstacles_owned(ppos2.x, ppos2.y);
                let mut hit_wall = false;
                for o in &obstacles {
                    let t = obstacle_type(o.kind);
                    if !t.solid {
                        continue;
                    }
                    let dx = o.x - ppos2.x;
                    let dy = o.y - t.radius - ppos2.y;
                    let rr = t.radius + pradius;
                    if dx * dx + dy * dy < rr * rr {
                        hit_wall = true;
                        if pkind == WeaponKind::Fireball {
                            self.explode(pi);
                        } else {
                            spawn_particles(&mut self.particles, &mut self.rng, ppos2.x, ppos2.y, RGB_DIM, 3);
                        }
                        break;
                    }
                }
                if hit_wall {
                    self.projectiles[pi].life = 0.0;
                    continue;
                }
            }
            // 命中敌人：火球爆炸；穿透武器按冷却可重复命中同一敌人
            // 动态边界：同帧分裂的新敌人也会被穿透弹命中（与网页 for..of 一致）
            let mut done = false;
            let mut ei = 0usize;
            while ei < self.enemies.len() {
                let e = &self.enemies[ei];
                let eid = e.id;
                let next_hit = self.projectiles[pi].hit_map.get(&eid).copied().unwrap_or(0.0);
                if page < next_hit {
                    ei += 1;
                    continue;
                }
                let (ex, ey, er) = (e.pos.x, e.pos.y, e.radius);
                let dx = ex - ppos2.x;
                let dy = ey - ppos2.y;
                let rr = er + pradius;
                if dx * dx + dy * dy < rr * rr {
                    if pkind == WeaponKind::Fireball {
                        self.explode(pi);
                        self.projectiles[pi].life = 0.0;
                        done = true;
                    } else {
                        self.damage_enemy_by_index(ei, pdamage, ex, ey);
                        spawn_particles(&mut self.particles, &mut self.rng, ppos2.x, ppos2.y, RGB_YELLOW, 3);
                        if phit_cd > 0.0 {
                            self.projectiles[pi].hit_map.insert(eid, page + phit_cd);
                        } else {
                            self.projectiles[pi].life = 0.0; // 飞刀命中即消失
                            done = true;
                        }
                    }
                    if done {
                        break;
                    }
                }
                ei += 1;
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);
        self.enemies.retain(|e| e.hp > 0.0);
    }

    // ---------- 经验宝石与升级 ----------

    fn update_gems(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let magnet_range = WEAPON_PICKUP_RANGE * self.player.stats.magnet_range_mul;
        for gi in 0..self.gems.len() {
            let g = &mut self.gems[gi];
            let dx = ppos.x - g.pos.x;
            let dy = ppos.y - g.pos.y;
            let d2 = dx * dx + dy * dy;
            if !g.magnetized && d2 < magnet_range * magnet_range {
                g.magnetized = true;
            }
            if g.magnetized {
                let d = d2.sqrt().max(1.0);
                g.pos.x += (dx / d) * GEM_MAGNET_SPEED * dt;
                g.pos.y += (dy / d) * GEM_MAGNET_SPEED * dt;
            }
            let pickup_r = PLAYER_RADIUS + GEM_RADIUS;
            if d2 < pickup_r * pickup_r {
                self.player.xp += g.xp;
                g.xp = u32::MAX; // 标记移除
            }
        }
        self.gems.retain(|g| g.xp != u32::MAX);

        // 可能一帧连升多级：首个等级立刻弹面板，其余排队等选完再逐个弹
        loop {
            if self.player.xp < self.player.xp_to_next {
                break;
            }
            {
                let p = &mut self.player;
                p.xp -= p.xp_to_next;
                p.level += 1;
                p.xp_to_next = xp_curve(p.level);
            }
            // 死亡/结算同帧拾到宝石：不弹升级（防止顶掉死亡结算，0 血复活）
            if self.player.hp <= 0.0 || self.state == GameState::Dead || self.state == GameState::Result {
                continue;
            }
            if self.state == GameState::Playing {
                self.open_level_up();
            } else {
                self.pending_levels += 1;
            }
        }
    }

    // ---------- 血瓶拾取 ----------

    fn heal_player(&mut self, amount: f32) {
        let p = &mut self.player;
        let healed = amount.min(p.max_hp - p.hp).round();
        if healed <= 0.0 {
            return;
        }
        p.hp += healed;
        if self.settings.damage_numbers {
            let (px, py) = (p.pos.x, p.pos.y);
            self.damage_numbers.push(DamageNumber {
                pos: V2::new(px, py - PLAYER_RADIUS - 6.0),
                value: healed,
                life: 0.8,
                kind: DamageKind::Heal,
            });
        }
    }

    fn update_potions(&mut self) {
        let ppos = self.player.pos;
        for pi in 0..self.potions.len() {
            {
                let po = &mut self.potions[pi];
                po.bob += DT * 3.0;
            }
            let (ppos_p, _) = (self.potions[pi].pos, self.potions[pi].bob);
            let dx = ppos.x - ppos_p.x;
            let dy = ppos.y - ppos_p.y;
            let rr = PLAYER_RADIUS + POTION_RADIUS;
            if dx * dx + dy * dy < rr * rr {
                self.heal_player(POTION_HEAL);
                spawn_particles(&mut self.particles, &mut self.rng, ppos_p.x, ppos_p.y, RGB_GREEN, 5);
                self.potions[pi].pos.y = f32::INFINITY; // 标记移除
            }
        }
        self.potions.retain(|po| po.pos.y.is_finite());
    }

    fn open_level_up(&mut self) {
        // 池 = 常规强化 + 新武器（未满员）+ 已拥有武器的强化卡，不放回抽 LEVELUP_CHOICES 项
        let mut pool: Vec<UpgradeOption> = UPGRADES
            .iter()
            .map(|u| UpgradeOption {
                id: OptionId::Upgrade(u.id),
                name: u.name.to_string(),
                desc: u.desc.to_string(),
                sprite: u.sprite,
                current_level: None,
            })
            .collect();
        if self.player.weapons.len() < WEAPON_CAP {
            for kind in WeaponKind::ALL {
                if self.player.weapons.iter().any(|wp| wp.kind == kind) {
                    continue;
                }
                let wt = kind.def();
                pool.push(UpgradeOption {
                    id: OptionId::Weapon(kind),
                    name: format!("新武器 · {}", wt.name),
                    desc: wt.desc.to_string(),
                    sprite: wt.sprite,
                    current_level: None,
                });
            }
        }
        pool.extend(self.weapon_upgrade_options());
        let mut options: Vec<UpgradeOption> = Vec::new();
        for _ in 0..LEVELUP_CHOICES {
            if pool.is_empty() {
                break;
            }
            let idx = ((self.rng.f32() * pool.len() as f32) as usize).min(pool.len() - 1);
            let u = pool.remove(idx);
            options.push(u);
        }
        self.upgrade_options = options;
        self.state = GameState::LevelUp;
    }

    /// 已拥有武器的强化选项（每武器两条线路，可叠加）
    fn weapon_upgrade_options(&self) -> Vec<UpgradeOption> {
        let mut out = Vec::new();
        for wp in &self.player.weapons {
            for line in weapon_upgrades(wp.kind) {
                out.push(UpgradeOption {
                    id: OptionId::WeaponUp { kind: wp.kind, stat: line.stat },
                    name: line.name.to_string(),
                    desc: line.desc.to_string(),
                    sprite: wp.kind.def().sprite,
                    current_level: Some(wp.level),
                });
            }
        }
        out
    }

    /// 应用一条武器强化
    fn apply_weapon_upgrade(&mut self, kind: WeaponKind, stat: WUpStat) {
        let Some(wp) = self.player.weapons.iter_mut().find(|w| w.kind == kind) else { return };
        wp.level += 1;
        match stat {
            WUpStat::Multishot => wp.multishot += 1,
            WUpStat::Count => wp.extra_count += 1,
            WUpStat::Damage => wp.damage_mul *= 1.35,
            WUpStat::Blast => wp.blast_mul *= 1.3,
            WUpStat::Hops => wp.extra_hops += 1,
        }
    }

    /// 应用一张升级卡后：还有排队的等级则继续弹面板，否则回到游戏
    fn after_pick_upgrade(&mut self) {
        if self.pending_levels > 0 {
            self.pending_levels -= 1;
            self.open_level_up();
        } else {
            self.state = GameState::Playing;
            self.upgrade_options.clear();
        }
    }

    pub fn pick_upgrade(&mut self, index: usize) {
        if self.state != GameState::LevelUp {
            return;
        }
        let Some(opt_id) = self.upgrade_options.get(index).map(|o| o.id) else { return };
        match opt_id {
            OptionId::Weapon(kind) => {
                // 新武器：未达上限且未拥有时生效
                let owned = self.player.weapons.iter().any(|wp| wp.kind == kind);
                if self.player.weapons.len() < WEAPON_CAP && !owned {
                    let nw = self.new_weapon(kind);
                    self.player.weapons.push(nw);
                }
                self.after_pick_upgrade();
            }
            OptionId::WeaponUp { kind, stat } => {
                self.apply_weapon_upgrade(kind, stat);
                self.after_pick_upgrade();
            }
            OptionId::Upgrade(id) => {
                match id {
                    UpgradeId::Damage => self.player.stats.damage_mul *= 1.18,
                    UpgradeId::Haste => self.player.stats.cooldown_mul *= 0.88,
                    UpgradeId::Move => self.player.stats.speed_mul *= 1.1,
                    UpgradeId::Vitality => {
                        self.player.max_hp += 15.0;
                        self.player.hp = (self.player.hp + 15.0).min(self.player.max_hp);
                    }
                    UpgradeId::Magnet => self.player.stats.magnet_range_mul *= 1.3,
                    UpgradeId::Regen => self.player.stats.regen += 0.2,
                }
                self.after_pick_upgrade();
            }
        }
    }

    // ---------- 特效 ----------

    fn update_effects(&mut self, dt: f32) {
        for d in self.damage_numbers.iter_mut() {
            d.pos.y -= 40.0 * dt;
            d.life -= dt;
        }
        self.damage_numbers.retain(|d| d.life > 0.0);

        for z in self.zaps.iter_mut() {
            z.life -= dt;
        }
        self.zaps.retain(|z| z.life > 0.0);

        for w in self.waves.iter_mut() {
            w.age += dt;
        }
        self.waves.retain(|w| w.age < 0.35);

        for pt in self.particles.iter_mut() {
            pt.pos.x += pt.vel.x * dt;
            pt.pos.y += pt.vel.y * dt;
            pt.vel.x *= 0.92;
            pt.vel.y *= 0.92;
            pt.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }
}

/// 逻辑层颜色（RGB 0~1），render 侧转 macroquad Color
pub const RGB_RED: [f32; 3] = [0.898, 0.282, 0.302]; // #e5484d
pub const RGB_YELLOW: [f32; 3] = [1.0, 0.820, 0.400]; // #ffd166
pub const RGB_YELLOW2: [f32; 3] = [1.0, 0.788, 0.243]; // #ffc93e
pub const RGB_GREEN: [f32; 3] = [0.275, 0.655, 0.345]; // #46a758
pub const RGB_ACCENT: [f32; 3] = [0.486, 0.702, 1.0]; // #7cb3ff
pub const RGB_SHIELD: [f32; 3] = [0.486, 0.863, 0.957]; // #7cdcf4
pub const RGB_WHITE: [f32; 3] = [0.933, 0.945, 0.973]; // #eef1f8
pub const RGB_DIM: [f32; 3] = [0.604, 0.604, 0.675]; // #9a9aac
pub const RGB_DARK: [f32; 3] = [0.278, 0.278, 0.329]; // #474754
pub const RGB_ORANGE: [f32; 3] = [1.0, 0.420, 0.180]; // #ff6b2e
pub const RGB_PURPLE: [f32; 3] = [0.690, 0.420, 1.0]; // #b06bff
pub const RGB_GREEN_BULLET: [f32; 3] = [0.478, 0.627, 0.353]; // #7aa05a
pub const RGB_PURPLE_BULLET: [f32; 3] = [0.541, 0.463, 0.678]; // #8a76ad
pub const RGB_BONE: [f32; 3] = [0.910, 0.894, 0.847]; // #e8e4d8
pub const RGB_TEAL: [f32; 3] = [0.494, 0.831, 0.800]; // #7ed4cc
