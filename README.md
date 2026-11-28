# Emoji Survivors · Rust 桌面版

Vampire Survivors 风格 2D 像素割草游戏的 **Windows 原生版**——用 Rust（macroquad 0.4）从零重写，与网页版完整 1:1 复刻（大厅 / 幸存者模式 / 角色中心 / 挑战者 6 关 BOSS / 商店 / 装备 / 消耗品 / 设置）。

> 姊妹仓库：[emoji-survivors](https://github.com/SSDYZR/emoji-survivors)（网页版） · [emoji-survivors-android](https://github.com/SSDYZR/emoji-survivors-android)（手机 App 版）

## 启动

- 双击 **`build.cmd`**：已编译 → **秒开**；没有 exe → 自动编译一次（约 1~2 分钟）再启动；`build.cmd rebuild` 强制重编
- 产物 `target/release/EmojiSurvivors-rust.exe`：8.7MB 单文件，70 张像素 PNG + 完整中文像素字体全部 `include_bytes!` 内嵌，无控制台窗口
- 存档 exe 旁 `save.json`（便携——整个文件夹拷走即带走进度）

## 构建

仓库不含工具链与构建产物，两条路任选：

1. **无全局 Rust**：按 [docs/Rust桌面版移植方案.md](docs/Rust桌面版移植方案.md) 第二节把 rustup **便携装进本仓库** `.rustup/` + `.cargo/`（约 1GB，删目录即彻底卸载，不碰 C 盘不污染 PATH）；`.cargo/config.toml` 已提交，自带 USTC 镜像（国内提速）
2. **已装 Rust**：直接 `cargo build --release`

## 验证钩子（开发期）

```
cargo run -- --screenshot shot.png 30     # 跑 30 帧截图退出
cargo run -- --autotest 600 out.png       # 无输入开局自动玩 10s（升级选卡1）
cargo run -- --show menu|hud|boss1|...    # 直接摆到指定页面截图
```

## 模块对照（同步网页版改动时按名找）

| 网页版 | 本仓库 |
|---|---|
| `config.ts` | `src/config.rs`（全量数值 1:1） |
| `types.ts` | `src/types.rs` |
| `game.ts` | `src/game.rs`（状态机/战斗/BOSS AI/经济） |
| `render.ts` / `ui.ts` | `src/render.rs` / `src/ui.rs` |
| `terrain.ts` | `src/terrain.rs`（JS 位运算 wrapping 语义，地图逐砖一致） |
| `localStorage` 七键 | `src/save.rs`（exe 旁 save.json，原子写 + 逐域校验） |
| `Math.random` | `src/rng.rs`（xorshift64） |
| `art-data.ts` | `assets/art/*.png` + `src/art_gen.rs`（`tools/extract-assets.mjs` 自动生成） |

完整移植步骤、验证记录与踩坑记录（Camera2D 翻转事故 / macroquad pivot 陷阱 / JS `for..of` 动态迭代语义等）见 **[docs/Rust桌面版移植方案.md](docs/Rust桌面版移植方案.md)**。
