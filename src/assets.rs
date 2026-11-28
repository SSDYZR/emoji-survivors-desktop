//! 资产注册表：全部美术与字体 include_bytes! 内嵌进 exe（单文件分发）
//! 键名沿用网页版 assets.ts 的 URLS 键（文件名去 .png）；打错键名直接 panic 尽早暴露

use crate::art_gen; // 自动生成（tools/extract-assets.mjs）：ART_BYTES 注册表
use macroquad::prelude::*;
use std::collections::HashMap;

pub struct Assets {
    tex: HashMap<&'static str, Texture2D>,
    pub font: Font,
}

impl Assets {
    /// 启动时一次性加载全部内嵌资产
    pub fn load() -> Assets {
        let mut tex = HashMap::new();
        for (name, bytes) in art_gen::ART_BYTES {
            let t = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
            t.set_filter(FilterMode::Nearest);
            tex.insert(*name, t.clone());
        }
        let font = load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf"))
            .expect("内置像素字体加载失败");
        Assets { tex, font }
    }

    pub fn tex(&self, name: &str) -> Texture2D {
        self.tex
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("未知素材键名: {name}"))
    }

    /// 像素字体文字（y 为文字基线；12px 的整数倍最锐利）
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text_ex(
            text,
            x,
            y,
            TextParams {
                font: Some(&self.font),
                font_size: size as u16,
                color,
                ..Default::default()
            },
        );
    }
}
