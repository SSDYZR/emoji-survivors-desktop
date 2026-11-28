//! 游戏实体结构（与网页版 src/types.ts 1:1 对应）
//! 逻辑层不依赖宏平台（macroquad），便于 cargo test 纯逻辑测试。

use crate::config::{EnemyTypeId, ObstacleKind, SkillKind, UpgradeId, WeaponKind, WUpStat};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const ZERO: V2 = V2 { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> V2 {
        V2 { x, y }
    }

    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn dist(self, other: V2) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// 归一化；零向量返回 (0,0)
    #[allow(dead_code)]
    pub fn normalized(self) -> V2 {
        let l = self.len();
        if l <= f32::EPSILON {
            return V2::ZERO;
        }
        V2 { x: self.x / l, y: self.y / l }
    }
}

impl std::ops::Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}

impl std::ops::Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, k: f32) -> V2 {
        V2::new(self.x * k, self.y * k)
    }
}

/// 伤害浮字颜色
#[derive(Clone, Copy, PartialEq)]
pub enum DamageKind {
    Damage, // 默认黄
    Heal,   // 回血绿
}

pub struct DamageNumber {
    pub pos: V2,
    pub value: f32,
    pub life: f32,
    pub kind: DamageKind,
}

/// 玩家属性（强化累计）
#[derive(Clone, Copy)]
pub struct PlayerStats {
    pub damage_mul: f32,
    pub cooldown_mul: f32, // 攻速（越小越快）
    pub speed_mul: f32,
    pub magnet_range_mul: f32,
    pub regen: f32, // 每秒自然回复
}

/// 玩家持有的一件武器实例
pub struct WeaponInst {
    pub kind: WeaponKind,
    pub timer: f32,                  // 距下次发射（秒）
    pub age: f32,                    // 实例存活时间（环绕相位与命中冷却用）
    pub angle: f32,                  // 环绕球当前相位
    pub hit_map: HashMap<u32, f32>,  // 敌人id → 可再次命中的 age
    pub level: u32,                  // 强化等级（0 = 刚获得）
    pub multishot: u32,              // 飞刀：同时投掷数
    pub extra_count: u32,            // 回旋镖/战斧：额外投掷数；环绕球：额外球数
    pub damage_mul: f32,             // 本武器伤害倍率
    pub blast_mul: f32,              // 火球爆炸范围倍率
    pub extra_hops: u32,             // 闪电链额外跳跃数
}

/// 手动技能实例
pub struct SkillInst {
    pub kind: SkillKind,
    pub timer: f32,  // 剩余冷却
    pub active: f32, // 冲刺等激活剩余时间
    pub dir: V2,    // 冲刺方向
}

pub struct Player {
    pub pos: V2,
    pub hp: f32,
    pub max_hp: f32,
    pub invuln: f32,  // 剩余无敌帧时间
    pub facing: V2,  // 上次移动方向（无敌人索敌时用）
    pub moving: bool, // 是否在移动（跑动动画切换）
    pub run_phase: f32, // 跑动动画相位（累计移动距离换算帧序号）
    pub stats: PlayerStats,
    pub weapons: Vec<WeaponInst>,
    pub skills: Vec<SkillInst>,
    pub level: u32,
    pub xp: u32,
    pub xp_to_next: u32,
    pub kills: u32,
}

/// BOSS 专属状态：阶段机 + 行为计时器（timers 含义随关卡定义）
pub struct BossState {
    pub phase: u32, // 当前阶段（0 起，按血量阈值递增）
    pub contact: f32, // 碰撞伤害（覆盖原型怪数值）
    pub timers: Vec<f32>,
    pub charge_t: f32, // 冲刺预警剩余（>0 时画预警线）
    pub dash_t: f32,   // 冲刺剩余
    pub charge_dir: V2,
    pub cloak_t: f32, // 隐身剩余（隐身中无敌且加速）
    pub slide_side: f32, // 追击绕行方向（0=未绕行，±1=持续向该侧切向绕，防左右横跳）
}

pub struct Enemy {
    pub id: u32,
    pub etype: EnemyTypeId,
    pub pos: V2,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    #[allow(dead_code)] // 经验取自 EnemyDef（kill_enemy 路径），实例字段保留与网页版对齐
    pub xp: u32,
    pub hit_flash: f32, // 受击白闪剩余时间
    pub fuse_left: Option<f32>, // 自爆引信剩余时间（仅恶魔；None = 未点燃）
    pub boss: Option<Box<BossState>>, // 挑战者模式 BOSS 专属状态
}

/// 回旋镖两段飞行
#[derive(Clone, Copy, PartialEq)]
pub enum ProjPhase {
    Out,
    Return,
}

pub struct Projectile {
    pub kind: WeaponKind,
    pub pos: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: f32,
    pub life: f32,
    pub age: f32,
    pub phase: Option<ProjPhase>,
    pub hit_map: HashMap<u32, f32>, // 敌人id → 可再次命中的 age（穿透武器）
    pub hit_cooldown: f32,
    pub blast_mul: f32, // 火球爆炸范围倍率
}

pub struct Gem {
    pub pos: V2,
    pub xp: u32,
    pub magnetized: bool,
}

/// 血瓶掉落物：走近拾取，不受磁吸
pub struct Potion {
    pub pos: V2,
    pub bob: f32, // 上下浮动相位
}

/// 障碍物：x,y 为精灵底边中点（锚点），碰撞圆心在锚点上方 radius 处
#[derive(Clone, Copy)]
pub struct Obstacle {
    pub kind: ObstacleKind,
    pub x: f32,
    pub y: f32,
}

/// 闪电链的一段弧光
pub struct Zap {
    pub from: V2,
    pub to: V2,
    pub life: f32,
}

/// 冲击波扩散环
pub struct ShockWave {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub max_radius: Option<f32>, // 缺省用技能半径（BOSS 震地等可自定义）
}

/// 浪子踢球：技能踢出的足球，穿透击退、撞实心障碍物反弹
pub struct Ball {
    pub pos: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: f32,
    pub life: f32, // 剩余存在时间
    pub age: f32,  // 已飞行时间（命中冷却计时基准）
    pub spin: f32, // 自旋角（表现滚动）
    pub hit_map: HashMap<u32, f32>, // 敌人id → 可再次命中的 age
}

pub struct Particle {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 3], // RGB 0~1（逻辑层不用宏平台颜色类型）
    pub size: f32,
}

/// BOSS 弹幕：伤玩家的敌方弹（到期后可留毒圈）
pub struct Bullet {
    pub pos: V2,
    pub vel: V2,
    pub radius: f32,
    pub damage: f32,
    pub life: f32,
    pub color: [f32; 3], // RGB 0~1
    pub zone: bool, // 到期后留毒圈
}

/// 毒圈：站在里面持续掉血
pub struct Zone {
    pub pos: V2,
    pub radius: f32,
    pub life: f32,
}

/// 升级选项 id（全局强化 / 获得武器 / 武器强化）
#[derive(Clone, Copy, PartialEq)]
pub enum OptionId {
    Upgrade(UpgradeId),
    Weapon(WeaponKind),
    WeaponUp { kind: WeaponKind, stat: WUpStat },
}

pub struct UpgradeOption {
    pub id: OptionId,
    pub name: String,
    pub desc: String,
    pub sprite: &'static str, // 像素图标素材键
    pub current_level: Option<u32>, // 武器强化当前等级（显示 Lv.n）
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameState {
    Menu,
    Playing,
    LevelUp,
    Paused,
    Dead,
    Result,
}
