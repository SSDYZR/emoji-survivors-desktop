//! 地形生成：确定性噪声 → 生物群系（全部可通行；与网页版 src/terrain.ts 逐位一致）
//! JS 的 |0 / >>> / Math.imul 均按 32 位 wrapping 语义移植，保证同一坐标生成相同地图。

use crate::config::{Ground, TERRAIN_BIOME_SCALE};
use std::collections::HashMap;

/// 整数格点哈希 → [0,1)
fn hash2(x: i32, y: i32, seed: i32) -> f32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1274126177); // Math.imul
    ((h as u32) >> 16) as f32 / 4294967296.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// 双线性插值的价值噪声，输出 [0,1)
fn value_noise(x: f32, y: f32, seed: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let v00 = hash2(xi, yi, seed);
    let v10 = hash2(xi + 1, yi, seed);
    let v01 = hash2(xi, yi + 1, seed);
    let v11 = hash2(xi + 1, yi + 1, seed);
    let sx = smooth(xf);
    let sy = smooth(yf);
    v00 + (v10 - v00) * sx + (v01 - v00) * sy + (v00 - v10 - v01 + v11) * sx * sy
}

/// 地形种类（按砖坐标，确定性：同一位置永远相同）
pub fn terrain_at(tx: i32, ty: i32, cache: &mut HashMap<(i32, i32), Ground>) -> Ground {
    if let Some(&k) = cache.get(&(tx, ty)) {
        return k;
    }
    // 生物群系：边界加抖动做棋盘混色，避免生硬直线分界
    let b = value_noise(tx as f32 / TERRAIN_BIOME_SCALE, ty as f32 / TERRAIN_BIOME_SCALE, 37);
    let jitter = (hash2(tx, ty, 777) - 0.5) * 0.05;
    let bb = b + jitter;
    let kind = if bb < 0.16 {
        Ground::Desert
    } else if bb < 0.3 {
        Ground::Dirt
    } else if bb < 0.82 {
        Ground::Grass
    } else if bb < 0.92 {
        Ground::Stone
    } else {
        Ground::Snow
    };
    cache.insert((tx, ty), kind);
    kind
}
