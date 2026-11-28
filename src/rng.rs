//! 轻量 PRNG（替代网页版 Math.random；逻辑层不依赖宏平台，可 cargo test）
// 工具方法集，个别暂未用到
#![allow(dead_code)]

pub struct Rng {
    s: u64,
}

impl Rng {
    /// 非 0 种子（0 会被 xorshift 吸死）
    pub fn new(seed: u64) -> Rng {
        Rng { s: seed | 1 }
    }

    pub fn from_time() -> Rng {
        Rng::new(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E3779B97F4A7C15),
        )
    }

    pub fn next_u64(&mut self) -> u64 {
        // xorshift64
        let mut x = self.s;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.s = x;
        x
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// [0, 1)
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() as f64 / (u32::MAX as f64 + 1.0)) as f32
    }

    /// [a, b) 区间浮点
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f32() * (b - a)
    }

    /// [a, b) 区间整数
    pub fn range_i(&mut self, a: i32, b: i32) -> i32 {
        a + (self.next_u32() as i64 % ((b - a) as i64).max(1)) as i32
    }

    /// 从切片等概率选一个
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.next_u32() as usize % slice.len()]
    }
}
