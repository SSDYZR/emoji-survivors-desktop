//! 全部可调数值集中在此（与网页版 src/config.ts 1:1 对应），调平衡只改这个文件。
//! 颜色常量归 render.rs（渲染域），本文件保持与宏平台无关。
// 数据表与网页版逐字段对齐，个别字段暂未被 Rust 侧逻辑读取（保留以保证 parity）
#![allow(dead_code)]

pub const DT: f32 = 1.0 / 60.0; // 固定逻辑步长（秒）
pub const LEVELUP_CHOICES: usize = 4; // 升级时给出的选项数量

// ===== 可选主角（idle/run0/run2 为素材名，跑动过渡帧复用 idle）=====
#[derive(Clone, Copy)]
pub struct CharacterDef {
    pub id: &'static str,
    pub name: &'static str,
    pub idle: &'static str,
    pub run0: &'static str,
    pub run2: &'static str,
    pub start_weapon: WeaponKind,
}

pub const CHARACTERS: [CharacterDef; 4] = [
    CharacterDef { id: "adventurer", name: "冒险者", idle: "player", run0: "player_run0", run2: "player_run2", start_weapon: WeaponKind::Knife },
    CharacterDef { id: "ninja", name: "忍者", idle: "ninja_idle", run0: "ninja_run0", run2: "ninja_run2", start_weapon: WeaponKind::Boomerang },
    CharacterDef { id: "knight", name: "骑士", idle: "knight_idle", run0: "knight_run0", run2: "knight_run2", start_weapon: WeaponKind::Axe },
    CharacterDef { id: "mage", name: "法师", idle: "mage_idle", run0: "mage_run0", run2: "mage_run2", start_weapon: WeaponKind::Fireball },
];

// ===== 玩家 =====
pub const PLAYER_RADIUS: f32 = 18.0;
pub const PLAYER_MAX_HP: f32 = 100.0;
pub const PLAYER_SPEED: f32 = 220.0; // px/s
pub const PLAYER_INVULN_TIME: f32 = 0.5; // 受击无敌帧（秒）

/// 武器全局基准（磁吸基础半径）
pub const WEAPON_PICKUP_RANGE: f32 = 90.0;
/// 武器全局基准伤害（challStats 面板显示与练度换算用，对应网页版 WEAPON.damage）
pub const WEAPON_BASE_DAMAGE: f32 = 12.0;
/// 玩家最多同时拥有的武器数
pub const WEAPON_CAP: usize = 4;

// ===== 武器注册表 =====
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponKind {
    Knife,
    Boomerang,
    Fireball,
    Orb,
    Axe,
    Lightning,
}

impl WeaponKind {
    pub const ALL: [WeaponKind; 6] = [
        WeaponKind::Knife,
        WeaponKind::Boomerang,
        WeaponKind::Fireball,
        WeaponKind::Orb,
        WeaponKind::Axe,
        WeaponKind::Lightning,
    ];

    /// 存档/商店用的字符串 id（与网页版一致）
    pub fn key(self) -> &'static str {
        match self {
            WeaponKind::Knife => "knife",
            WeaponKind::Boomerang => "boomerang",
            WeaponKind::Fireball => "fireball",
            WeaponKind::Orb => "orb",
            WeaponKind::Axe => "axe",
            WeaponKind::Lightning => "lightning",
        }
    }

    pub fn from_key(s: &str) -> Option<WeaponKind> {
        WeaponKind::ALL.into_iter().find(|k| k.key() == s)
    }

    pub fn def(self) -> &'static WeaponDef {
        &WEAPON_DEFS[self as usize]
    }
}

/// 武器数值表（未启用字段为 0）
pub struct WeaponDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub sprite: &'static str,
    pub damage: f32,
    pub cooldown: f32, // 攻击间隔（秒）；环绕球为 0（常驻）
    pub speed: f32,
    pub max_life: f32,
    pub radius: f32,
    pub scale: f32,
    pub out_time: f32,     // 回旋镖：飞出时长（秒）
    pub hit_cooldown: f32, // 穿透武器对同一敌人的再次命中间隔（秒）
    pub blast_radius: f32, // 火球爆炸半径
    pub orb_count: usize,  // 环绕球：球数
    pub orbit_radius: f32,
    pub orbit_speed: f32,
    pub hops: usize, // 闪电链：跳跃次数
    pub chain_radius: f32,
    pub falloff: f32, // 逐跳伤害衰减
}

pub static WEAPON_DEFS: [WeaponDef; 6] = [
    WeaponDef {
        name: "飞刀", desc: "射向最近的敌人", sprite: "knife",
        damage: 12.0, cooldown: 0.9, speed: 520.0, max_life: 1.2, radius: 7.0, scale: 1.5,
        out_time: 0.0, hit_cooldown: 0.0, blast_radius: 0.0,
        orb_count: 0, orbit_radius: 0.0, orbit_speed: 0.0,
        hops: 0, chain_radius: 0.0, falloff: 0.0,
    },
    WeaponDef {
        name: "回旋镖", desc: "飞出后折返，可穿透多个敌人", sprite: "boomerang",
        damage: 10.0, cooldown: 1.6, speed: 400.0, max_life: 3.0, radius: 10.0, scale: 1.5,
        out_time: 0.5, hit_cooldown: 0.3, blast_radius: 0.0,
        orb_count: 0, orbit_radius: 0.0, orbit_speed: 0.0,
        hops: 0, chain_radius: 0.0, falloff: 0.0,
    },
    WeaponDef {
        name: "火球", desc: "命中后爆炸，波及周围敌人", sprite: "fireball",
        damage: 20.0, cooldown: 2.2, speed: 300.0, max_life: 2.0, radius: 9.0, scale: 1.5,
        out_time: 0.0, hit_cooldown: 0.0, blast_radius: 70.0,
        orb_count: 0, orbit_radius: 0.0, orbit_speed: 0.0,
        hops: 0, chain_radius: 0.0, falloff: 0.0,
    },
    WeaponDef {
        name: "环绕之球", desc: "能量球围绕你旋转，持续伤害", sprite: "orb",
        damage: 8.0, cooldown: 0.0, speed: 0.0, max_life: 0.0, radius: 9.0, scale: 1.5,
        out_time: 0.0, hit_cooldown: 0.5, blast_radius: 0.0,
        orb_count: 2, orbit_radius: 70.0, orbit_speed: 2.8,
        hops: 0, chain_radius: 0.0, falloff: 0.0,
    },
    WeaponDef {
        name: "战斧", desc: "重型穿透投掷，高伤害", sprite: "axe",
        damage: 30.0, cooldown: 2.5, speed: 420.0, max_life: 1.4, radius: 10.0, scale: 1.6,
        out_time: 0.0, hit_cooldown: 0.4, blast_radius: 0.0,
        orb_count: 0, orbit_radius: 0.0, orbit_speed: 0.0,
        hops: 0, chain_radius: 0.0, falloff: 0.0,
    },
    WeaponDef {
        name: "闪电链", desc: "劈向最近敌人并跳跃 3 个目标", sprite: "lightning",
        damage: 26.0, cooldown: 2.4, speed: 0.0, max_life: 0.0, radius: 8.0, scale: 1.5,
        out_time: 0.0, hit_cooldown: 0.0, blast_radius: 0.0,
        orb_count: 0, orbit_radius: 0.0, orbit_speed: 0.0,
        hops: 3, chain_radius: 160.0, falloff: 0.75,
    },
];

// ===== 已拥有武器的强化项（每武器 2 条线路，可叠加）=====
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WUpStat {
    Multishot,
    Count,
    Damage,
    Blast,
    Hops,
}

pub struct WeaponUpgradeDef {
    pub stat: WUpStat,
    pub name: &'static str,
    pub desc: &'static str,
}

pub fn weapon_upgrades(kind: WeaponKind) -> &'static [WeaponUpgradeDef; 2] {
    match kind {
        WeaponKind::Knife => &[
            WeaponUpgradeDef { stat: WUpStat::Multishot, name: "飞刀 · 多重投射", desc: "同时掷出 +1 把飞刀" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "飞刀 · 锋利磨砺", desc: "飞刀伤害 +35%" },
        ],
        WeaponKind::Boomerang => &[
            WeaponUpgradeDef { stat: WUpStat::Count, name: "回旋镖 · 双子星", desc: "投掷 +1 枚回旋镖" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "回旋镖 · 重刃", desc: "回旋镖伤害 +35%" },
        ],
        WeaponKind::Fireball => &[
            WeaponUpgradeDef { stat: WUpStat::Blast, name: "火球 · 烈焰扩张", desc: "爆炸范围 +30%" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "火球 · 聚能核心", desc: "火球伤害 +35%" },
        ],
        WeaponKind::Orb => &[
            WeaponUpgradeDef { stat: WUpStat::Count, name: "环绕之球 · 卫星阵列", desc: "环绕球 +1 颗" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "环绕之球 · 充能", desc: "环绕球伤害 +35%" },
        ],
        WeaponKind::Axe => &[
            WeaponUpgradeDef { stat: WUpStat::Count, name: "战斧 · 狂战旋风", desc: "投掷 +1 把战斧" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "战斧 · 巨刃", desc: "战斧伤害 +35%" },
        ],
        WeaponKind::Lightning => &[
            WeaponUpgradeDef { stat: WUpStat::Hops, name: "闪电链 · 传导强化", desc: "跳跃次数 +1" },
            WeaponUpgradeDef { stat: WUpStat::Damage, name: "闪电链 · 高压", desc: "闪电伤害 +35%" },
        ],
    }
}

// ===== 挑战者模式：商店与装备（价格单位 = 幸存者模式金币）=====
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EquipStat {
    Hp,
    Atk,
    Spd,
    Mag,
}

pub struct EquipTier {
    pub name: &'static str,
    pub desc: &'static str,
    pub value: f32,
    pub price: u32,
}

pub struct EquipDef {
    pub id: &'static str,
    pub art: &'static str,
    pub stat: EquipStat,
    pub tiers: [EquipTier; 4],
}

pub struct ConsumableDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub price: u32,
    pub art: &'static str,
}

pub struct ChallDef {
    pub weapon_cap: usize,
    pub equips: [EquipDef; 4],
    pub consumables: [ConsumableDef; 3],
}

pub static CHALL: ChallDef = ChallDef {
    weapon_cap: WEAPON_CAP, // 武器栏槽位数（与幸存者一致 4 把）
    equips: [
        // 装备：4 类 × 4 阶（I~IV），先买 I 阶、之后逐阶升级
        EquipDef {
            id: "armor", art: "icon_armor", stat: EquipStat::Hp,
            tiers: [
                EquipTier { name: "铁胸甲", desc: "生命上限 +20", value: 20.0, price: 50 },
                EquipTier { name: "钢胸甲", desc: "生命上限 +45", value: 45.0, price: 120 },
                EquipTier { name: "精金胸甲", desc: "生命上限 +80", value: 80.0, price: 250 },
                EquipTier { name: "巨龙胸甲", desc: "生命上限 +130", value: 130.0, price: 500 },
            ],
        },
        EquipDef {
            id: "talisman", art: "icon_amulet", stat: EquipStat::Atk,
            tiers: [
                EquipTier { name: "力量护符", desc: "攻击力 +15%", value: 0.15, price: 60 },
                EquipTier { name: "战纹护符", desc: "攻击力 +30%", value: 0.30, price: 140 },
                EquipTier { name: "勇者徽记", desc: "攻击力 +50%", value: 0.50, price: 280 },
                EquipTier { name: "屠龙图腾", desc: "攻击力 +75%", value: 0.75, price: 550 },
            ],
        },
        EquipDef {
            id: "boots", art: "icon_boots", stat: EquipStat::Spd,
            tiers: [
                EquipTier { name: "疾行之靴", desc: "移动速度 +15%", value: 0.15, price: 50 },
                EquipTier { name: "风灵之靴", desc: "移动速度 +30%", value: 0.30, price: 120 },
                EquipTier { name: "影踪之靴", desc: "移动速度 +50%", value: 0.50, price: 250 },
                EquipTier { name: "追风之靴", desc: "移动速度 +75%", value: 0.75, price: 500 },
            ],
        },
        EquipDef {
            id: "pendant", art: "icon_magnet", stat: EquipStat::Mag,
            tiers: [
                EquipTier { name: "磁石吊坠", desc: "拾取范围 +40%", value: 0.4, price: 40 },
                EquipTier { name: "强磁吊坠", desc: "拾取范围 +80%", value: 0.8, price: 100 },
                EquipTier { name: "引力宝珠", desc: "拾取范围 +130%", value: 1.3, price: 200 },
                EquipTier { name: "星辰罗盘", desc: "拾取范围 +200%", value: 2.0, price: 400 },
            ],
        },
    ],
    consumables: [
        // 消耗品：可重复购买囤积，关卡内使用（幸存者模式不可用）
        ConsumableDef { id: "potion", name: "血瓶", desc: "关卡内回复 30 生命", price: 15, art: "potion" },
        ConsumableDef { id: "bomb", name: "炸弹", desc: "关卡内全场敌人受 80 伤害", price: 30, art: "icon_bomb" },
        ConsumableDef { id: "shield", name: "护盾", desc: "关卡内抵挡一次伤害", price: 25, art: "icon_shield" },
    ],
};

/// 武器售价：买断制，购入后进武器栏
pub fn weapon_price(kind: WeaponKind) -> u32 {
    match kind {
        WeaponKind::Knife => 40,
        WeaponKind::Boomerang => 60,
        WeaponKind::Fireball => 80,
        WeaponKind::Orb => 100,
        WeaponKind::Axe => 90,
        WeaponKind::Lightning => 120,
    }
}

// ===== 地形 =====
pub const TERRAIN_TILE_SIZE: f32 = 48.0; // 每砖 48px（16px 贴图 ×3）
pub const TERRAIN_BIOME_SCALE: f32 = 20.0; // 生物群系噪声频率

// ===== 手动技能（按键触发，冷却制）=====
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkillKind {
    Dash,
    Shockwave,
    Ball,
}

pub struct SkillDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub key_label: &'static str,
    pub icon: &'static str,
    pub cooldown: f32,
    pub duration: f32,   // 冲刺激活时长
    pub dash_speed: f32, // 冲刺速度
    pub invuln: f32,     // 冲刺无敌时长
    pub radius: f32,     // 冲击波半径
    pub damage: f32,
    pub knockback: f32,
    pub speed: f32,       // 球速
    pub life: f32,        // 球存在时长
    pub hit_cooldown: f32, // 同一敌人再次命中间隔
    pub scale: f32,       // 绘制倍率
}

pub fn skill_def(kind: SkillKind) -> &'static SkillDef {
    match kind {
        SkillKind::Dash => &SkillDef {
            name: "闪身步", desc: "向移动方向疾冲并获得短暂无敌", key_label: "空格", icon: "dash",
            cooldown: 3.0, duration: 0.15, dash_speed: 900.0, invuln: 0.4,
            radius: 0.0, damage: 0.0, knockback: 0.0, speed: 0.0, life: 0.0, hit_cooldown: 0.0, scale: 1.0,
        },
        SkillKind::Shockwave => &SkillDef {
            name: "狗熊哆嗦毛", desc: "猛地一抖，震开并伤害周围敌人", key_label: "Q", icon: "shock",
            cooldown: 6.0, duration: 0.0, dash_speed: 0.0, invuln: 0.0,
            radius: 140.0, damage: 25.0, knockback: 70.0, speed: 0.0, life: 0.0, hit_cooldown: 0.0, scale: 1.0,
        },
        SkillKind::Ball => &SkillDef {
            name: "浪子踢球", desc: "踢出足球撞飞沿途敌人，撞墙会反弹", key_label: "E", icon: "ball",
            cooldown: 5.0, duration: 0.0, dash_speed: 0.0, invuln: 0.0,
            radius: 0.0, damage: 0.0, knockback: 0.0,
            speed: 620.0, life: 2.4, hit_cooldown: 0.3, scale: 1.5,
        },
    }
}

// ===== 拾取物 =====
pub const GEM_RADIUS: f32 = 9.0;
pub const GEM_XP: u32 = 1;
pub const GEM_MAX_COUNT: usize = 300;
pub const GEM_MAGNET_SPEED: f32 = 700.0; // 被磁吸后飞向玩家的速度

pub const COIN_SURVIVE_SECONDS: f32 = 6.0; // 每生存 6 秒获得 1 金币

pub const POTION_RADIUS: f32 = 10.0;
pub const POTION_HEAL: f32 = 10.0;
pub const POTION_DROP_CHANCE: f32 = 0.04; // 敌人小概率掉落（不受磁吸）

/// 升级所需经验曲线
pub fn xp_curve(level: u32) -> u32 {
    5 + (level - 1) * 3
}

// ===== 敌人 =====
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnemyTypeId {
    Bat,
    Zombie,
    Skeleton,
    Slime,
    SlimeMini,
    Ghost,
    Demon,
}

pub struct EnemyDef {
    pub id: EnemyTypeId,
    pub sprite: &'static str, // 美术键（slime_mini 复用 slime 贴图缩小绘制）
    pub radius: f32,
    pub hp: f32,
    pub speed: f32,
    pub xp: u32,
    pub contact_damage: f32,
    pub unlock_at: f32, // 存活多少秒后登场
    pub weight: f32,    // 刷新权重
    pub split_into: Option<EnemyTypeId>, // 死亡分裂
    pub phase: bool,    // 穿障碍（幽灵）
    pub spawnable: bool, // 是否常规刷新
    // 恶魔自爆
    pub fuse_radius: f32,
    pub fuse_time: f32,
    pub blast_radius: f32,
    pub blast_damage: f32,
    pub blast_enemy_damage: f32,
}

pub static ENEMY_TYPES: [EnemyDef; 7] = [
    EnemyDef { id: EnemyTypeId::Bat, sprite: "bat", radius: 16.0, hp: 15.0, speed: 95.0, xp: 1, contact_damage: 8.0, unlock_at: 0.0, weight: 6.0, split_into: None, phase: false, spawnable: true, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::Zombie, sprite: "zombie", radius: 20.0, hp: 40.0, speed: 60.0, xp: 2, contact_damage: 14.0, unlock_at: 60.0, weight: 3.0, split_into: None, phase: false, spawnable: true, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::Skeleton, sprite: "skeleton", radius: 20.0, hp: 80.0, speed: 45.0, xp: 5, contact_damage: 18.0, unlock_at: 120.0, weight: 2.0, split_into: None, phase: false, spawnable: true, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::Slime, sprite: "slime", radius: 18.0, hp: 45.0, speed: 40.0, xp: 3, contact_damage: 12.0, unlock_at: 150.0, weight: 3.0, split_into: Some(EnemyTypeId::SlimeMini), phase: false, spawnable: true, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::Ghost, sprite: "ghost", radius: 16.0, hp: 30.0, speed: 130.0, xp: 4, contact_damage: 12.0, unlock_at: 180.0, weight: 2.0, split_into: None, phase: true, spawnable: true, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::SlimeMini, sprite: "slime", radius: 9.0, hp: 10.0, speed: 85.0, xp: 1, contact_damage: 6.0, unlock_at: 9999.0, weight: 0.0, split_into: None, phase: false, spawnable: false, fuse_radius: 0.0, fuse_time: 0.0, blast_radius: 0.0, blast_damage: 0.0, blast_enemy_damage: 0.0 },
    EnemyDef { id: EnemyTypeId::Demon, sprite: "demon", radius: 24.0, hp: 320.0, speed: 35.0, xp: 25, contact_damage: 12.0, unlock_at: 300.0, weight: 0.5, split_into: None, phase: false, spawnable: true, fuse_radius: 55.0, fuse_time: 0.8, blast_radius: 100.0, blast_damage: 40.0, blast_enemy_damage: 80.0 },
];

impl EnemyTypeId {
    pub fn def(self) -> &'static EnemyDef {
        &ENEMY_TYPES[self as usize]
    }
}

// ===== 挑战者模式：关卡定义（有界竞技场 + 波次 + BOSS）=====
pub const CHALL_ARENA_W: f32 = 960.0; // 场地尺寸（中心为原点）
pub const CHALL_ARENA_H: f32 = 540.0;

#[derive(Clone, Copy)]
pub struct ChallWave {
    pub etype: EnemyTypeId,
    pub count: u32,
    pub gap: f32, // 每只间隔（秒）
}

#[derive(Clone, Copy)]
pub struct BossDef {
    pub hp: f32,
    pub speed: f32,
    pub radius: f32,
    pub contact: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ObstacleKind {
    Tree,
    Rock,
    Bush,
    Wall,
    Pillar,
}

#[derive(Clone, Copy)]
pub struct ObstacleSpawn {
    pub kind: ObstacleKind,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Dirt,
    Stone,
    Snow,
    Desert,
}

impl Ground {
    /// 地面 16px 砖贴图的素材键
    pub fn tile(self) -> &'static str {
        match self {
            Ground::Grass => "grass",
            Ground::Dirt => "dirt",
            Ground::Stone => "stone",
            Ground::Snow => "snow",
            Ground::Desert => "desert",
        }
    }
}

pub struct ChallLevel {
    pub name: &'static str,
    pub boss_name: &'static str,
    pub base: EnemyTypeId, // BOSS 使用的原型怪贴图
    pub reward: u32,       // 首通奖励（金币）
    pub time_limit: f32,   // 限时（秒），超时失败
    pub ground: Ground,
    pub waves: &'static [ChallWave],
    pub boss: BossDef,
    pub obstacles: &'static [ObstacleSpawn],
}

pub static CHALL_LEVELS: [ChallLevel; 6] = [
    ChallLevel {
        name: "女王之巢", boss_name: "蝙蝠女王", base: EnemyTypeId::Bat, reward: 40, time_limit: 300.0,
        ground: Ground::Grass,
        waves: &[
            ChallWave { etype: EnemyTypeId::Bat, count: 10, gap: 0.7 },
            ChallWave { etype: EnemyTypeId::Bat, count: 15, gap: 0.5 },
        ],
        boss: BossDef { hp: 650.0, speed: 85.0, radius: 28.0, contact: 14.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Bush, x: -400.0, y: -200.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: 400.0, y: -200.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: -400.0, y: 200.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: 400.0, y: 200.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 0.0, y: -110.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 0.0, y: 110.0 },
        ],
    },
    ChallLevel {
        name: "腐潮沼地", boss_name: "腐潮巨人", base: EnemyTypeId::Zombie, reward: 60, time_limit: 330.0,
        ground: Ground::Dirt,
        waves: &[
            ChallWave { etype: EnemyTypeId::Zombie, count: 7, gap: 1.1 },
            ChallWave { etype: EnemyTypeId::Zombie, count: 10, gap: 0.9 },
            ChallWave { etype: EnemyTypeId::Bat, count: 12, gap: 0.45 },
        ],
        boss: BossDef { hp: 1200.0, speed: 42.0, radius: 34.0, contact: 18.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Rock, x: -260.0, y: -120.0 },
            ObstacleSpawn { kind: ObstacleKind::Rock, x: 240.0, y: -60.0 },
            ObstacleSpawn { kind: ObstacleKind::Rock, x: 60.0, y: 180.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: -100.0, y: 60.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: -40.0, y: 60.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 20.0, y: 60.0 },
        ],
    },
    ChallLevel {
        name: "白骨回廊", boss_name: "白骨领主", base: EnemyTypeId::Skeleton, reward: 80, time_limit: 360.0,
        ground: Ground::Stone,
        waves: &[
            ChallWave { etype: EnemyTypeId::Skeleton, count: 6, gap: 1.3 },
            ChallWave { etype: EnemyTypeId::Skeleton, count: 9, gap: 1.1 },
            ChallWave { etype: EnemyTypeId::Zombie, count: 10, gap: 0.7 },
        ],
        boss: BossDef { hp: 1800.0, speed: 55.0, radius: 30.0, contact: 20.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: -240.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 240.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: -240.0, y: 140.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 240.0, y: 140.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 0.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 0.0, y: 140.0 },
        ],
    },
    ChallLevel {
        name: "毒沼王座", boss_name: "毒液史莱姆王", base: EnemyTypeId::Slime, reward: 100, time_limit: 390.0,
        ground: Ground::Grass,
        waves: &[
            ChallWave { etype: EnemyTypeId::Slime, count: 7, gap: 1.2 },
            ChallWave { etype: EnemyTypeId::Slime, count: 10, gap: 0.9 },
            ChallWave { etype: EnemyTypeId::Bat, count: 12, gap: 0.4 },
        ],
        boss: BossDef { hp: 2600.0, speed: 48.0, radius: 38.0, contact: 16.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Wall, x: -180.0, y: 0.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 180.0, y: 0.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: -90.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: 90.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: -90.0, y: 140.0 },
            ObstacleSpawn { kind: ObstacleKind::Bush, x: 90.0, y: 140.0 },
        ],
    },
    ChallLevel {
        name: "幽魂境地", boss_name: "幽魂收割者", base: EnemyTypeId::Ghost, reward: 120, time_limit: 420.0,
        ground: Ground::Snow,
        waves: &[
            ChallWave { etype: EnemyTypeId::Ghost, count: 6, gap: 1.4 },
            ChallWave { etype: EnemyTypeId::Ghost, count: 9, gap: 1.1 },
            ChallWave { etype: EnemyTypeId::Skeleton, count: 8, gap: 1.0 },
        ],
        boss: BossDef { hp: 3600.0, speed: 78.0, radius: 28.0, contact: 18.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: -300.0, y: 0.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 300.0, y: 0.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 0.0, y: -200.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 0.0, y: 200.0 },
        ],
    },
    ChallLevel {
        name: "魔君祭坛", boss_name: "地狱魔君", base: EnemyTypeId::Demon, reward: 150, time_limit: 480.0,
        ground: Ground::Desert,
        waves: &[
            ChallWave { etype: EnemyTypeId::Zombie, count: 10, gap: 0.9 },
            ChallWave { etype: EnemyTypeId::Skeleton, count: 8, gap: 1.1 },
            ChallWave { etype: EnemyTypeId::Demon, count: 4, gap: 2.2 },
        ],
        boss: BossDef { hp: 5200.0, speed: 58.0, radius: 38.0, contact: 22.0 },
        obstacles: &[
            ObstacleSpawn { kind: ObstacleKind::Wall, x: -140.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 140.0, y: -140.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: -140.0, y: 140.0 },
            ObstacleSpawn { kind: ObstacleKind::Wall, x: 140.0, y: 140.0 },
            ObstacleSpawn { kind: ObstacleKind::Pillar, x: 0.0, y: 0.0 },
        ],
    },
];

// ===== 难度曲线：f(存活秒数) =====
pub mod difficulty {
    /// 刷新间隔，1.6s 逐渐压到 0.25s
    pub fn spawn_interval(t: f32) -> f32 {
        (1.6 - t * 0.012).max(0.25)
    }
    /// 每次刷几只
    pub fn spawn_batch(t: f32) -> u32 {
        1 + (t / 45.0) as u32
    }
    /// 敌人血量倍率
    pub fn hp_scale(t: f32) -> f32 {
        1.0 + t / 90.0
    }
    /// 敌人速度倍率
    pub fn speed_scale(t: f32) -> f32 {
        1.0 + t / 300.0
    }
    pub const MAX_ENEMIES: usize = 400;
    pub const MAX_PROJECTILES: usize = 100;
    /// 距玩家多远之外刷新
    pub const SPAWN_DISTANCE: f32 = 720.0;
}

// ===== 幸存者模式全局强化 =====
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpgradeId {
    Damage,
    Haste,
    Move,
    Vitality,
    Magnet,
    Regen,
}

pub struct UpgradeDef {
    pub id: UpgradeId,
    pub name: &'static str,
    pub desc: &'static str,
    pub sprite: &'static str,
}

pub static UPGRADES: [UpgradeDef; 6] = [
    UpgradeDef { id: UpgradeId::Damage, name: "力量之刃", desc: "伤害 +18%", sprite: "icon_attack" },
    UpgradeDef { id: UpgradeId::Haste, name: "疾风攻速", desc: "攻击间隔 -12%", sprite: "icon_haste" },
    UpgradeDef { id: UpgradeId::Move, name: "轻羽之靴", desc: "移动速度 +10%", sprite: "icon_boots" },
    UpgradeDef { id: UpgradeId::Vitality, name: "生命之种", desc: "最大生命 +15 并回复 15", sprite: "icon_heart" },
    UpgradeDef { id: UpgradeId::Magnet, name: "磁石护符", desc: "拾取范围 +30%", sprite: "icon_magnet" },
    UpgradeDef { id: UpgradeId::Regen, name: "生命之泉", desc: "每秒回复 0.2 生命", sprite: "icon_drop" },
];

// ===== 障碍物（按 480×480 分块确定性生成）=====
// tree/rock/bush 用于幸存者无限地图；wall/pillar 为挑战者竞技场专用（arenaOnly）
#[derive(Clone, Copy)]
pub struct ObstacleType {
    pub radius: f32,
    pub solid: bool,
    pub scale: f32,
    pub arena_only: bool,
}

pub fn obstacle_type(kind: ObstacleKind) -> &'static ObstacleType {
    match kind {
        // 碰撞圆取树干位置
        ObstacleKind::Tree => &ObstacleType { radius: 12.0, solid: true, scale: 3.0, arena_only: false },
        ObstacleKind::Rock => &ObstacleType { radius: 14.0, solid: true, scale: 2.0, arena_only: false },
        // 可穿过，纯装饰
        ObstacleKind::Bush => &ObstacleType { radius: 10.0, solid: false, scale: 2.0, arena_only: false },
        // 砖墙块
        ObstacleKind::Wall => &ObstacleType { radius: 13.0, solid: true, scale: 2.0, arena_only: true },
        // 石柱
        ObstacleKind::Pillar => &ObstacleType { radius: 11.0, solid: true, scale: 2.0, arena_only: true },
    }
}

pub const OBSTACLE_CHUNK_SIZE: f32 = 480.0;
pub const OBSTACLE_MIN_PER_CHUNK: u32 = 1;
pub const OBSTACLE_MAX_PER_CHUNK: u32 = 4;
pub const OBSTACLE_KEEP_CLEAR_RADIUS: f32 = 120.0; // 出生点周围不生成，避免开局被卡住
