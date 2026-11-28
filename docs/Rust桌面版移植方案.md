# Rust 桌面版移植方案（像素幸存者 / Emoji Survivors）

> 2026-11-28 完成。用 Rust（macroquad）从零原生重写桌面版，**完整 1:1 复刻网页版全部功能**。
> 交付物：`rust-desktop/target/release/EmojiSurvivors-rust.exe`（8.7MB 单文件，全部素材内嵌）。

## 一、决策记录（已确认）

| 决策点 | 结论 |
|---|---|
| 引擎 | **macroquad 0.4.16**（轻量 2D，窗口/输入/TTF 文字内置，无 C 依赖） |
| 范围 | **完整 1:1**：大厅/幸存者/角色中心/挑战者 6 关 BOSS/商店/装备/消耗品/设置 |
| 美术 | 从网页版 `art-data.ts` 解码 PNG → `include_bytes!` **内嵌单 exe** |
| 存档 | **exe 旁边 save.json**（便携，拷文件夹即带走） |
| 旧桌面版 | Electron 版 exe 已移出工作区，**不碰**；electron/ 配置保留不动 |

## 二、环境搭建（本机实测记录，可复现）

机器初始无 Rust、无 MSVC。方案：**便携 GNU 工具链，全部装在项目内**（不碰 C 盘、不污染全局 PATH）。

```bash
# 1. 下载 rustup-init（USTC 镜像，官方源也通）
curl -L -o rust-desktop/tools/_dl/rustup-init.exe \
  https://mirrors.ustc.edu.cn/rust-static/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe

# 2. 便携安装（RUSTUP_HOME/CARGO_HOME 指向项目内）
export RUSTUP_HOME="E:/GLM Zcode Work Area First/first try/rust-desktop/.rustup"
export CARGO_HOME="E:/GLM Zcode Work Area First/first try/rust-desktop/.cargo"
export RUSTUP_DIST_SERVER="https://mirrors.ustc.edu.cn/rust-static"
export RUSTUP_UPDATE_ROOT="https://mirrors.ustc.edu.cn/rust-static/rustup"
rustup-init.exe -y --default-toolchain stable-x86_64-pc-windows-gnu --profile minimal --no-modify-path
```

装好后（Rust 1.100.0，rust-mingw 自带自包含 MinGW 链接器）。**踩过的坑：**

1. **Git Bash PATH 冒号陷阱**：`PATH="$CARGO_HOME/bin:$PATH"` 中 `E:/...` 的冒号会被 PATH 分隔符拆掉盘符 → PATH 条目必须写 POSIX 风格 `/e/...`（见 `rust-desktop/rust-env.sh`）。
2. **缺 libimm32.a**：rust-mingw 自包含 MinGW 没带 imm32 导入库（miniquad 的 IME 输入要 `-limm32`）。修复 = 把 cargo 缓存里 `winapi-x86_64-pc-windows-gnu-0.4.0/lib/libwinapi_imm32.a` 复制为工具链 `.../lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained/libimm32.a`（该目录本就在链路搜索路径里）。
3. shell 环境用 `source rust-desktop/rust-env.sh` 一键设置；用户双击 `rust-desktop/build.cmd` 即可构建（cmd 版本用 `%~dp0` 自动定位便携工具链）。

## 三、项目结构

```
rust-desktop/
├─ Cargo.toml              # macroquad + serde + image(png)；release: opt3/thin-LTO/strip/abort
├─ build.cmd               # 双击即玩启动器（秒开已编译 exe；未编译先编译；纯 ASCII + CRLF）
├─ rust-env.sh             # Git Bash 环境脚本（source 后可用 cargo/rustc）
├─ .rustup/ .cargo/        # 便携工具链（~1GB，删掉即彻底卸载）；.cargo/config.toml = USTC 镜像
├─ assets/
│  ├─ art/*.png            # 70 张，由 extract-assets.mjs 从网页版 art-data.ts 解码
│  └─ font.ttf             # Fusion Pixel 12px Proportional zh_hans 完整 TTF（7.3MB，含全部简体字形）
├─ tools/extract-assets.mjs# 解码脚本：art-data.ts → assets/art/*.png + src/art_gen.rs
└─ src/
   ├─ main.rs              # 入口：窗口 1280×720 可调 / 固定步长 DT=1/60 / letterbox 相机 / 鼠标派发
   ├─ config.rs            # ← config.ts 全量数值 1:1（武器/敌人/升级/技能/6 关/商店/障碍）
   ├─ types.rs             # ← types.ts（V2 数学类型，逻辑层零宏平台依赖）
   ├─ game.rs              # ← game.ts 1799 行全逻辑（状态机/战斗/BOSS AI/经济/存档调用）
   ├─ render.rs            # ← render.ts（地形/实体/阴影/弹幕/毒圈/浮字，nearest 像素）
   ├─ ui.rs                # ← ui.ts（大厅/角色中心/挑战者/商店/升级/暂停/死亡/结算/HUD + 点击派发）
   ├─ terrain.rs           # ← terrain.ts（JS 32 位位运算 wrapping 语义移植，地图逐砖一致）
   ├─ save.rs              # save.json 读写（原子写 temp+rename；逐域校验 = 网页版七键隔离策略）
   ├─ assets.rs            # include_bytes! 注册表 + 纹理加载 + 字体
   ├─ rng.rs               # xorshift64 PRNG（替代 Math.random）
   ├─ art_gen.rs           # 自动生成（勿手改）：ART_BYTES 注册表
   └─ …
```

## 四、构建与运行

```bash
# 用户（双击）
rust-desktop/build.cmd        # 快速启动器：已编译→秒开；没 exe→自动编译一次再启动；build.cmd rebuild 强制重编
rust-desktop/EmojiSurvivors.lnk  # 游戏快捷方式（可固定到任务栏/开始屏幕，直指 target\release 下的 exe）

# AI/开发者（Git Bash）
source rust-desktop/rust-env.sh
cd rust-desktop
cargo build --release         # 产物 target/release/EmojiSurvivors-rust.exe（8.7MB，无控制台窗口）

# 自动化验证钩子（开发期）
cargo run -- --screenshot shot.png 30       # 跑 30 帧截图退出
cargo run -- --autotest 600 out.png         # 无输入开局跑 10s（升级自动选卡1）截图
cargo run -- --show menu|lobby-menu|chars|challenger|shop|hud|levelup|pause|dead|result|boss1|level1|bought|result-fail
```

release 版含 `#![windows_subsystem="windows"]`（双击无黑框）。调试用 `debug_god`/`debug_kill_boss` 仅测试钩子调用，正常游戏不受影响。

## 五、移植对照与关键实现

| 网页版 | Rust 版 | 要点 |
|---|---|---|
| `localStorage` 七键 | save.json 单文件 | 字段语义一一对应；每域独立校验（坏数据只丢该域）；临时文件+rename 原子写 |
| Math.random | xorshift64 | 地图不用它——地形/障碍用 JS 位运算语义的哈希（wrapping i32/u32），**同一坐标生成完全一致的地图** |
| takePressedKeys | StepInput.pressed | 按键队列只被**首个逻辑步**消费（accumulate 多步时后续步为空） |
| ctx.imageSmoothing=false | 全纹理 Nearest | 含文字图集（set_default_filter_mode(Nearest)） |
| textBaseline='top' | `baseline = y + measure_text().offset_y` | 已实测对齐 |
| Canvas clip 阶梯圆角 | 直角贴图+内描边 | **已知视觉简化**（macroquad 无 clip；圆角盒/升级卡为直角） |
| emoji 表现（💀/⚔️） | 不用 emoji | Fusion Pixel 无彩色 emoji 字形；死亡页去图标、升级卡全部走像素图标（本来就有） |
| shadowBlur 辉光 | 无 | 闪电链弧光只保留折线+淡出 |
| 手机版触屏/摇杆/安全区 | 无 | 桌面键盘鼠标；isMobile=false 恒定 |

**2026-11-28 网页版的 15 项 bug 修复全部按修复后逻辑移植**：BOSS 出生点五候选避障、slideSide 持久绕行方向、damageEnemy 尸体守卫、死亡竞态 + pendingLevels 排队、存档逐域隔离、满血喝药/护盾重复守卫、退出对局仅幸存者记 best、球反弹半径留边、恐惧冲刺反向、冲刺 clampToArena、BOSS 双倍移速禁除等。

## 六、验证记录（全部截图冒烟通过）

| 场景 | 验证点 |
|---|---|
| M0 letterbox | 四角色块贴逻辑视口、黑边、y-down |
| M1 素材 | 70 张内嵌 PNG + 全量中文像素字体（比网页版 latin 子集更好——中文也是像素体） |
| 90s autotest | 刷怪/追击/武器击杀/宝石血瓶掉落/升级选卡/环绕球旋转/死亡结算→best 落盘 |
| 大厅 | 背景画/LOGO/立绘/三木牌/金币/齿轮/最佳纪录读回 |
| HUD | 时间/等级/击杀/HP 分段条/武器栏/三技能槽（键位牌+冷却罩）/XP 条/浮字 |
| 挑战者页 | 装备槽（已购金框）/武器栏/关卡卡解锁锁定/星级菱形 |
| 商店 | 三列条目/价格/已拥有/囤量 ×N/金币扣减精确（500−40−60−50−50−15−15=270） |
| 升级 | 石板卡/图标/键位/描述刻字 |
| 暂停/死亡/结算 | 双页暂停、死亡 ★新纪录★（0:56 刷新 0:35）、通关三星 +60 币（首通+三星奖） |
| BOSS 战 | 「蝙蝠女王 现身！」横幅、420px 血条 + 33%/66% 刻度、避障出生点 |
| 关卡 HUD | 剩余时间、消耗品栏 ×N 键位牌、竞技场围墙+砖缝+场外压暗 |
| 失败结算 | 超时/死亡 → 挑战失败 + 再试/返回 |

**过程中发现并修复的真 bug**：`finish_level` 重写时丢失 `progress.insert(idx, stars)` → 通关后星级不落盘、下一关永不解锁。已修复并用 `progress: {"0": 3.0}` 落盘 + 第 2 关解锁截图双重验证。

## 七、维护与同步规则（重要）

1. **改美术**：只在网页版工程改 `tools/gen-art.mjs` → `node tools/gen-art.mjs`（生成 art-data.ts）→ 在 rust-desktop 跑 `node tools/extract-assets.mjs` 重新解码 → `cargo build`。
2. **改数值**：网页版 `src/config.ts` 与 Rust 版 `rust-desktop/src/config.rs` 需人工对照同步（结构与键名一一对应）。
3. **改逻辑**：网页版 `src/game.ts` 的改动需人工同步到 `rust-desktop/src/game.rs`（函数同名对应，见第五节对照表）。
4. 存档不互通（网页 localStorage / Rust save.json），均为新存档。

## 八、已知差异/限制

- 直角替代阶梯圆角卡（无 clip）、闪电链无辉光、无窗口自定义图标（macroquad 默认图标；后续可加 embed-resource + .ico）
- 随机数序列与网页版不同（种子随时间），表现等价
- 存档位置 exe 旁（调试时 = target/{debug,release}/save.json；交付后随 exe 文件夹）

## 九、重要教训：Camera2D 与截图翻转（2026-11-28 修复记录）

**症状**：窗口画面上下颠倒，但 `--show`/`--autotest` 的自动化截图全部是正的——两套不一致导致冒烟测试漏过。

**根因**：macroquad 0.4.16 的 `Camera2D` **正 zoom 就是「y 向下」约定**（内部已做 GL y-flip 补偿）。按 OpenGL 习惯给 `zoom.y` 加负号 = 多翻一次 → 呈现颠倒；而 `get_screen_data()` 读回时恰好做了相反的翻转，把颠倒的画面"洗正"，截图看不出问题。

**修复**：
1. `zoom: vec2(zx, zx)`（两个都正）——窗口呈现即正确；
2. `save_screenshot` 读回后手动翻 y，让自动化 PNG 与用户所见一致（`tools/capture-window.ps1` 可抓真实窗口做最终裁决）。

**准则**：涉及呈现的验证不能只信 `get_screen_data`——它和窗口呈现不是同一坐标系。用 `powershell -File tools/capture-window.ps1` 抓真实窗口（attach 模式：游戏先用 `--stay` 参数常驻，脚本按进程名截图，CopyFromScreen 结果为最终权威）。

## 十、旋转精灵跑偏：DrawTextureParams.pivot 陷阱（2026-11-29 修复记录）

**症状**：用户报告「武器释放起始点不是在人物上」。飞刀/回旋镖/战斧/足球从人物发出后，视觉位置完全不在逻辑轨迹上。

**根因**：macroquad 0.4.16 `DrawTextureParams.pivot` 是**绝对屏幕坐标**（源码注释明说 "(0,0) rotates around the top left corner of the screen"）。`draw_sprite` 曾传 `pivot: Some(size * 0.5)`——一个 ~12px 的小坐标——导致所有带旋转的精灵被绕**屏幕左上角附近的点**旋转：绘制位置 = pivot + R(θ)·(逻辑位置 − pivot)，随自旋角 θ 变化甩来甩去。逻辑层发射点一直是 `player.pos`（与网页版逐行一致，碰撞/命中全部正常），所以**逻辑类冒烟测试全绿**，只有真实画面能看出来。

**修复**：`pivot: None`。None 时 macroquad 默认取 dest 矩形中心，恰好等于精灵逻辑中心——想绕自身旋转就传 None，不要传任何"小坐标"。

**验证**：autotest 循环内临时 `eprintln!` 打印同一次运行的玩家/投射物逻辑坐标（`Knife (27,-34)→(33,-40)→…→(55,-67)`，严格过原点射线、步速 ≈ config 速度 520px/s ✓），与截图像素对照吻合后移除打印。注意各次运行 RNG 种子取自时间，**跨运行截图不可比**。

## 十一、全面对照排查（2026-11-29）

对 render.rs↔render.ts 全部 17 个绘制函数、ui.rs 动态 HUD/升级页、game.rs 的 BOSS 六关 AI/技能/升级池/消耗品/状态机/受伤链路做了逐行对照，结论：

**发现并修复的语义偏差（2 类）**：
1. **伤害循环快照边界**：网页 `for (const e of this.enemies)` 是**动态迭代**——击杀史莱姆同步分裂 push 两只小史莱姆后，同一轮循环会继续访问它们（冲击波/炸弹/球/环绕球/火球爆炸/穿透弹/恶魔自爆误伤共 7 处都会连带到"本帧刚分裂"的敌人）。Rust 原用 `let n = len(); for i in 0..n` 快照边界，分裂的小史莱姆躲过同帧伤害。已全部改为 `while i < self.enemies.len()` 动态边界（自增放循环顶部兼容 continue；slime_mini 无二级分裂，循环必收敛）。
2. **踢球技能硬编码**：`Ball` 的 `radius: 11.0`/`damage: 35.0` 写死，改为读 `cfg.radius`/`cfg.damage`（数值当前一致，防调参漂移）。

**排查确认无问题的**：设置开关（震动 9 处/伤害数字 2 处全部门控生效）、敌人尸体清理点（两处 retain 与网页 filter 一一对应）、护盾/无敌/死亡结算、updateLevel 波次→BOSS 流程、teleportBoss 重采样、 summonMinions 上限守卫、updateEBullets 延迟结算、经验条/BOSS 血条/消耗品 HUD。

**易误会的非 bug**：挑战者模式裸拳进关（商店没买武器时波次清不掉、只能等超时失败）——网页版行为完全相同，属设计而非移植错误；`--show boss1` 看不到 BOSS 是因为 release 旁的 save.json 是新档，去商店买武器后再进关即可复现 BOSS 战。
