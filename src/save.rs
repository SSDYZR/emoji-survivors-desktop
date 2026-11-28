//! 存档：save.json 与 exe 同目录（便携，整个文件夹拷走存档跟着走）
//! 字段语义与网页版 localStorage 七键一致；逐域隔离校验（脏档只丢对应部分）；
//! 原子写：临时文件 + rename，防写一半损坏。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::config::{CHALL, CHALL_LEVELS, WeaponKind};

/// 对局设置（震动/伤害数字开关）
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub shake: bool,
    pub damage_numbers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { shake: true, damage_numbers: true }
    }
}

/// 挑战者模式仓库（宽容反序列化：数字一律 f64，校验后由 Game 侧收窄）
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct ChallSave {
    pub weapons: Vec<String>,
    pub equips: BTreeMap<String, f64>,
    pub items: BTreeMap<String, f64>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SaveData {
    pub best_time: f64,
    pub best_kills: f64,
    pub coins: f64,
    pub char_index: f64,
    pub settings: Settings,
    pub chall: ChallSave,
    pub progress: BTreeMap<String, f64>,
}

impl SaveData {
    fn path() -> PathBuf {
        // 与 exe 同目录；取不到时退回当前目录
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("save.json")
    }

    /// 读档（坏档/不存在 → 全默认，不 panic）
    pub fn load() -> SaveData {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => SaveData::default(),
        }
    }

    /// 原子写盘
    pub fn store(&self) {
        let path = Self::path();
        let tmp = path.with_extension("json.tmp");
        let Ok(json) = serde_json::to_string_pretty(self) else { return };
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// 角色下标（校验范围）
    pub fn char_index(&self) -> usize {
        let n = self.char_index as usize;
        if self.char_index < 0.0 || self.char_index.fract() != 0.0 || n >= crate::config::CHARACTERS.len() {
            0
        } else {
            n
        }
    }

    /// 已购武器（校验：合法 id + 上限截断，与网页版一致）
    pub fn chall_weapons(&self) -> Vec<WeaponKind> {
        self.chall
            .weapons
            .iter()
            .filter_map(|k| WeaponKind::from_key(k))
            .take(CHALL.weapon_cap)
            .collect()
    }

    /// 装备阶数（校验：id 在目录内且 0 ≤ 阶 < 4）
    pub fn chall_equips(&self) -> BTreeMap<&'static str, usize> {
        let mut out = BTreeMap::new();
        for (id, t) in &self.chall.equips {
            if let Some(eq) = CHALL.equips.iter().find(|e| e.id == id) {
                let tier = *t as i64;
                if *t >= 0.0 && *t == (*t).trunc() && (tier as usize) < eq.tiers.len() {
                    out.insert(eq.id, tier as usize);
                }
            }
        }
        out
    }

    /// 消耗品囤量（校验：仅目录内、非负整数；脏值会传播进算术，必须拦）
    pub fn chall_items(&self) -> BTreeMap<&'static str, u32> {
        let mut out = BTreeMap::new();
        for (id, n) in &self.chall.items {
            if let Some(c) = CHALL.consumables.iter().find(|c| c.id == id) {
                if *n >= 0.0 && n.fract() == 0.0 && *n < u32::MAX as f64 {
                    out.insert(c.id, *n as u32);
                }
            }
        }
        out
    }

    /// 关卡星级进度（校验：idx 合法且 1~3 星）
    pub fn chall_progress(&self) -> BTreeMap<usize, u32> {
        let mut out = BTreeMap::new();
        for (k, v) in &self.progress {
            let Ok(idx) = k.parse::<usize>() else { continue };
            if idx < CHALL_LEVELS.len() && (1.0..=3.0).contains(v) && v.fract() == 0.0 {
                out.insert(idx, *v as u32);
            }
        }
        out
    }

    pub fn best_time(&self) -> f64 {
        self.best_time.max(0.0)
    }

    pub fn best_kills(&self) -> u32 {
        self.best_kills.max(0.0) as u32
    }

    pub fn coins(&self) -> u32 {
        self.coins.max(0.0) as u32
    }
}
