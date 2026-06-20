# MapWorkbench 重写 — 实施方案

> **日期**：2026-06-19
> **状态**：方案定稿，可进入实施阶段
> **用途**：跨会话、跨 AI 接手的实施蓝图。"怎么干"以本文为准。
> **配套文档**：`docs/2026-06-19_阶段讨论备忘.md`（GLM5.2 撰写，"决策是什么"以此为准）
> **分工**：备忘 = 决策档案；**本文 = 执行手册**

---

# 第一部分：本文档怎么读（接手必看）

## 三条铁律（任何接手 AI 必须先读）

1. **扁平化目录是第一红线**。本文件第四部分锁定了目录结构，**任何"建议新建子目录"的冲动都必须先征得用户书面同意**。inkTrans 失败的根因之一就是 AI 自作主张建了 4 层嵌套目录。再犯就是重蹈覆辙。
2. **逐阶段验证、不跳步**。每阶段都有"可见产物 + 验收标准"。没验收不让进下一阶段。inkTrans 教训："一次赌多个未验证方向 = 灾难"。
3. **两步修不好换方向**。同一技术点连续两次踩坑，停下来找用户讨论换方向，不要硬怼。

## 接手流程

1. 先读本部分（三条铁律）
2. 读第四部分（目录红线）
3. 读第八部分（进度看板，判断当前做到哪一步）
4. 找到"下一个待办阶段"，读它的【前置】【做什么】【产物】【验收标准】【风险】
5. 动手前，把该阶段方案向用户复述确认

## 进度看板状态约定

每个阶段状态：`未开始` / `进行中` / `已验收` / `卡住` / `已放弃`
卡住或已放弃必须写明原因。

---

# 第二部分：本轮（2026-06-19）决策归档

> 这些是对 GLM5.2 备忘的补充决策，与备忘同效。

## 矛盾修正（已直接改入备忘）

| 编号 | 矛盾 | 修正后 |
|---|---|---|
| 1 | 缓存逻辑前后冲突（备忘第六部分"预览优先走源站" vs 第七部分 tile.rs"先查缓存"） | 统一为 M1 合并方案（见下） |
| 2 | 项目路径指向 `MapWorkbench\docs\planning`（实为旧项目根） | 修正为 `C:\Users\bigdick\MapitDown` |

## 本轮新决策

### M1 缓存合并方案（已定）
请求瓦片 `(z,x,y)` 的处理顺序：
1. **先查缓存**（命中直接返回，省流量 + 快）
2. **未命中走源站**拉取
3. **源站失败用旧缓存兜底**（已缓存区域才有效）
4. 真没有则返回空

### M2 导出底图来源（已定）
- 导出的 PNG / SVG 内嵌底图 = **`tile.rs` 供瓦片，`export.rs` 用 Skia 现拼渲染**。
- **不是** MapLibre 画布截图。
- 屏幕框选的作用：**用户对所需地理范围的锚定**，决定 `tile.rs` 下载瓦片的坐标范围。

### R1 Skia 风险（已定）
- 用户决定：**硬上**，走不通就当一次教训。
- 工程对策：在阶段 1.5 做一次性冒烟验证（spike），不入正式代码。验证失败按"两步换方向"切备选（见第七部分备选方案）。

### D1 比例尺控件（已定）
- 角色：**导出参数输入控件**（非纯显示元件）。
- 框选锚定地理范围 + 比例尺设定清晰度 → 算出导出 PNG 像素尺寸和瓦片 zoom。
- 原项目有完整方法可参考。

### D2 时期选择器作用域（已定）
- 只影响 **CHGIS / AWMC / DARMC**。
- 不影响 NE 自然地理、用户图层。

### D3 NE 精度的三正交维度（已定）
| 维度 | 由什么决定 | 备注 |
|---|---|---|
| NE 精度（10m/50m/110m） | **框选范围宽度** | 备忘既定规则（<2000km→10m / 2000-5000km→50m / >5000km→110m） |
| 导出 zoom / 像素分辨率 | **比例尺控件**（用户设定） | 与 NE 精度无关 |
| 预览时 NE 显示 | **当前视口宽度**（动态） | 粗略预览，缩放会跳变可接受；NE 默认关 |

### D4 FeatureKind 枚举（已定，替代原 is_territory bool）
来历说明：旧项目 `is_territory` 是 AI 起的命名，作用是区分多边形该不该按疆域样式画（湖泊 vs 唐朝疆界都是多边形，渲染器不认）。

```rust
enum FeatureKind {
    Normal,    // 普通地物：湖泊、河流、城市点、道路
    Territory, // 疆域/势力范围：罗马版图、唐朝疆界
}
// Feature 结构里：kind: FeatureKind
```
- 不用 `borders`（会被误解成"边界线"，那是另一种东西）。
- 关联链路不变：数据源打标记 → export.rs 据此分支渲染 → style.rs 配合。

### D5 GeoJSON 持久化（已定）
- GeoJSON 作为正式导出格式保留，必做。
- 真实用途 = **矢量层可编辑备份**，与单独 PNG（底图备份）合称"项目恢复包"。
- 场景：在 Inkscape 改废 SVG 后，从 GeoJSON + PNG 重新合成，不回头找可能失效的源站底图。
- 推论：`geom.rs` 的 Feature→GeoJSON 反向函数**必须实现**。

### 导出产出表（最终版，含 GeoJSON）
| 触发条件 | 产出文件 | 各文件用途 |
|---|---|---|
| 框选 + 无图层 | PNG（底图） | 直接用 / GIMP 精修 / 底图备份 |
| 框选 + 有图层 | SVG（底图内嵌第一层 + 矢量）+ PNG（同底图）+ GeoJSON（纯矢量） | SVG→Inkscape；PNG→GIMP；GeoJSON→矢量备份/项目恢复 |

---

# 第三部分：测试方案

## 测试哲学（继承 inkTrans 两句金句）

> "单元测试测的是逻辑，不是质量。"
> "证据比测试数字有说服力。"

推论：
- **不追求覆盖率数字**
- **每个开发阶段必须产出眼睛能看到的东西**
- 测试只守"纯逻辑"这条底线，渲染质量靠人眼 + 回归保护

## 分层策略

| 层 | 对象 | 手段 | 时机 |
|---|---|---|---|
| ① 纯逻辑 | 坐标换算 / 几何翻译 / 时期容差过滤 / NE精度自适应 / bbox 计算 | Rust `#[test]` 单元测试 | 边写边测，函数完成即测 |
| ② 数据源解析 | CHGIS(GBK) / AWMC(16层) / NE(Shapefile) / DARMC(6时期) | 集成测试 + 黄金样本（小份真实数据入仓库） | 每个源接入时 |
| ③ 渲染输出 | Skia PNG / SVG | 参考图回归：首次人眼确认→存图像哈希→回归比对哈希 | 阶段性 |
| ④ 网络 | 源站拉瓦片 / NE 在线下载 | 单元层 mock；真实网络测试标 `#[ignore]` | 随功能 |
| ⑤ Tauri 命令桥 / 前端 | 前后端事件、UI 交互 | 手动点，不自动化 | 每阶段验收 |

## 三个已定取舍（T1–T3）

- **T1 参考图回归：做**。只覆盖"关键 bbox 的导出"几张，不贪多。
- **T2 黄金样本：做**。每个数据源放一小份真实数据（如 AWMC 一个政区、CHGIS 一个朝代）进仓库供解析测试。
- **T3 测试节奏**：纯逻辑边写边测、数据源/渲染阶段性回归、网络/UI 手动。不搞"全部写完再补测"。

## 黄金样本存放位置（已定）

**建在项目根目录，不建子目录**（用户决定）。Rust 集成测试和样本文件平铺在根：

```
MapitDown/
├── tests/                        ← Rust 集成测试（#[test] 在这里，或 src 内 #[cfg(test)]）
├── fixtures/                     ← 黄金样本：小份真实数据
│   ├── awmc_one_region.geojson   ← AWMC 一个政区样本
│   ├── chgis_one_dynasty.shp*    ← CHGIS 一个朝代样本（.shp/.shx/.dbf 一组）
│   ├── darmc_one_period.geojson  ← DARMC 一个罗马时期样本
│   └── ne_coast_sample.shp*      ← NE 一小段海岸线样本
└── ...
```

> ⚠️ `tests/` 和 `fixtures/` 是**本方案的预批准目录**（用户已在 2026-06-19 对话中明确同意建在根目录）。除此之外的任何新文件夹仍需单独征求用户同意。

## 测试用例与验收标准管理流程（核心约束）

> 本节是项目质量管理的硬约束，每个阶段必须遵守。

### 谁定测试用例和验收标准

- **每个阶段的测试用例清单和验收标准，由主控 AI（orchestrator）在派活前定好，写进本文件对应阶段的章节里。**
- fixer 照着写实现和测试代码，不自己定测试用例。
- 原因：fixer 自己定测试用例 = "AI 测 AI 写的代码" = 回声室（备忘既定反对）。

### 代码 review 分工

- **关键纯逻辑代码**（坐标换算、几何翻译、时期过滤、精度自适应、bbox 计算等）：主控 AI 亲自 read 文件 review，不依赖 fixer 自报。
- **UI/交互/渲染效果**：靠用户眼睛看（备忘既定"产物用眼睛看"）。
- **架构合理性/技术决策**：必要时派 oracle 做独立 review。

### 日志规范

- 错误日志必须详细清晰，能直接定位问题：包含模块名、操作、具体错误信息。
- Rust 侧用 `println!("[模块名] 操作描述: 具体信息")` 格式，例如 `[tile] 瓦片获取失败 z=5 x=10 y=20: 连接超时`。
- 前端侧用 `console.error('[模块名] 操作: 信息')`，关键错误同时显示在页面上（用户不用开 F12 就能看到）。
- 不允许静默吞异常（旧项目的坏习惯，新项目禁止）。
- **调试可见性原则**：调试信息和运行时状态必须优先通过页面内可见元素（浮层、状态栏、弹窗等）或 Rust 侧终端输出/日志文件展示，不依赖浏览器开发者工具（F12 / devtools / console），因为用户不操作浏览器控制台。如果确实没有更好的办法，需先向用户说明——用户可以硬着头皮检查，但这是最后手段。

### 阶段验收流程

1. 主控 AI 定测试用例清单 + 验收标准 → 写进本文件对应阶段章节
2. fixer 照着写实现 + 测试代码
3. fixer 自检后报告
4. 主控 AI read 关键文件 review（纯逻辑代码必读）
5. 用户运行看效果（UI/渲染类验收）
6. 全部通过 → 主控 AI 让 fixer 提交 git
7. 任一环节不通过 → 修复或讨论换方向（同一技术点两次踩坑就停）

### 技术债管理

> 详细规程在 `docs/技术债/readme+清单.MD`（唯一索引）。本节是该规程的硬约束指针，**改动时两处保持一致**。

- **技术债集中登记在 `docs/技术债/` 目录**：一个看板（`readme+清单.MD`，管状态+指向）+ 若干详情文件（每条债一个 .md，平铺，文件名 `类别-说明-日期.MD`）。
- **每条债有全局唯一编号 TD-N，永不复用**（已处理/已放弃的编号不回收）。
- **还债的标准动作（三步，同一 commit 内完成，缺一不算还完）**：① 改代码并提交，commit message 带 `还债 TD-N`；② 更新看板清单该行状态（`已处理 @commit号`）；③ 必要时更新详情文件。
- **登记新债**：分配编号 → 建详情文件 → 看板加一行，commit message 带 `登记 TD-N`。
- **已处理/已放弃的详情文件不删**（留作档案），只改看板状态。
- 接手 AI 进 `docs/技术债/` 先读 `readme+清单.MD` 顶部规程和「当前清单」判断现在欠什么。

---

# 第四部分：目录红线（扁平化，最高约束）

## 锁定的目录结构

```
MapitDown/                       ← 项目根
├── MapWorkbench重写_实施方案.md ← 本文件
├── CLAUDE.md                    ← 剃刀版规则（阶段 0 建）
├── src/                         ← 前端（平铺，5 文件）
│   ├── index.html
│   ├── map.js
│   ├── style.css
│   ├── maplibre-gl.js           ← MapLibre GL 本地副本（npm install 安装，断网可用）
│   └── maplibre-gl.css
├── src-tauri/
│   └── src/                     ← Rust 后端
│       ├── main.rs              ← 入口
│       ├── lib.rs               ← Tauri Builder + command 注册
│       ├── tile.rs              ← 瓦片（源站拉取 + 缓存），单文件暂不拆
│       ├── sources/             ← 数据源（用户已审核，保留此文件夹）
│       │   ├── mod.rs           ← 抽象 trait + GeoJSON→Feature 翻译函数
│       │   ├── natural_earth.rs
│       │   ├── chgis.rs
│       │   ├── awmc.rs
│       │   ├── darmc.rs
│       │   └── user_source.rs
│       ├── models.rs            ← 纯数据结构（含 FeatureKind 枚举）
│       ├── geom.rs              ← 几何格式翻译（GeoJSON↔Feature 双向）
│       ├── style.rs             ← 默认样式仓库 + 查询合并
│       ├── export.rs            ← PNG/SVG/GeoJSON 渲染输出（Skia）
│       └── config.rs            ← JSON 配置仓库
├── tests/                       ← Rust 集成测试（根目录，用户已同意）
├── fixtures/                    ← 黄金样本：各源小份真实数据（根目录，用户已同意）
├── cache/                       ← 数据源缓存（gitignore，项目根下）
│   └── sources/                 ← NE Shapefile / CHGIS / AWMC / DARMC
└── docs/                        ← 文档目录，一级平铺，按日期前缀放文件
    └── 2026-06-19_阶段讨论备忘.md ← GLM5.2 决策档案

※ 瓦片缓存路径说明：
  方案原图画在项目根 cache/tiles/，阶段 2 实施时改为 Tauri 官方推荐的
  app_data_dir/cache/tiles/（Windows: AppData\Roaming\com.mapitdown.app\cache\tiles\）。
  原因：Tauri 官方推荐将运行时数据放在 app_data_dir 而非安装目录，
  符合平台规范（用户数据与程序文件分离，卸载清理更干净）。
  config.json 同理，也在 app_data_dir 下。详见 config.rs。
```

## 红线规则

1. **根目录下最多 1 层子目录**（src/、src-tauri/src/、sources/、cache/、docs/），不再嵌套。
2. **文件夹由用户主动决定何时建**，AI 不擅自建。
3. **GLM5.2 审核过的 sources/ 结构不动**。
4. 任何阶段若 AI 觉得"需要新建文件夹"，必须先在对话里向用户提出并获同意，**禁止直接 `mkdir`**。
5. **例外预批准清单**（这些目录在方案内，可建，无需再问）：
   - `src/` `src-tauri/src/` —— 阶段 0 必建
   - `sources/` 及其 6 个 `.rs` 文件 —— 阶段 4 必建（用户已审核）
   - `cache/tiles/` `cache/sources/` —— 运行时自动生成（可程序创建）。注：cache/tiles/ 实际放在 Tauri app_data_dir 下（见目录树注释），cache/sources/ 在项目根下
   - `tests/` `fixtures/` —— 用户已同意建在根目录（黄金样本，见第三部分）

## Git 提交约定

- 用户已安装 Git，但**不会操作，提交一律由 AI 代劳**（备忘既定）。
- 节奏：每个阶段验收通过后提交一次，提交信息写清阶段名+做了什么。
- 提交前先 `git status` 给用户看将要提交什么。
- `cache/`、`target/`、`node_modules/`、`*.log` 进 .gitignore，不提交。

## Tauri/Cargo 自动生成的目录（非 AI 主动建，属工具链）

`src-tauri/target/`、`src-tauri/gen/`、`node_modules/`（若用）、`.git/` 等由工具链生成，纳入 .gitignore，不算"AI 建目录"。

---

# 第五部分：技术选型锁定

| 项 | 选型 | 备注 |
|---|---|---|
| 后端 | Rust + Tauri v2 | inkTrans 验证可行 |
| 前端 | 纯 HTML/JS + MapLibre GL，5 文件（含 maplibre-gl.js/.css 本地副本） | 不用框架，用户看得懂 DOM |
| 瓦片预览 | MapLibre GL（GPU 加速） | 按视口加载，不拼大图 |
| 导出渲染 | Rust + Skia（skia-safe crate） | 离线精确输出；R1 风险点 |
| 瓦片源 | ArcGIS 地形阴影直连源站 | URL 已确认：server.arcgisonline.com，国内可直连 |
| 图源切换 | 多源可选（ArcGIS/谷歌代理/Yandex等） | 菜单栏提供切换入口 |
| 配置 | JSON | config.rs 读写 |
| 图层抽象 | Rust 枚举 Geometry + FeatureKind | 编译期类型安全 |

---

# 第六部分：分步实施（核心）

## 阶段总览

| 阶段 | 目标 | 可见产物 | 风险 |
|---|---|---|---|
| 0 | 脚手架 | 空白 Tauri 窗口 | 低 |
| 1 | 核心预览链路 | 能看到世界地图 | 中 |
| **1.5** | **Skia 冒烟（spike）** | **一张 Skia 生成的 PNG** | **高（最大赌注）** |
| 2 | 缓存 + 图源切换 | 断网看缓存 + 换图源菜单 | 低 |
| 3 | 纯逻辑层 | cargo test 全绿 | 低 |
| 4 | 数据源（从易到难） | 每源解析成 Feature | 低-中 |
| 5 | 预览叠加 + 文件树 + 时期 | 勾图层→地图实时显示 | 低 |
| 6 | 完整导出 | 导出 PNG/SVG/GeoJSON | 中 |
| 7 | 样式系统 | 调样式实时预览 | 低 |
| 8 | 收尾 | 完整可用工具 | 低 |

---

## 阶段 0：脚手架

| 项 | 内容 |
|---|---|
| **目标** | Tauri v2 空壳跑起来，前端能开窗口 |
| **前置** | 装好 Rust 工具链、Node.js、Tauri CLI |
| **做什么** | ① `npm create tauri-app`（选 Rust + vanilla HTML/JS）<br>② 把前端模板清理成 `src/index.html` `src/map.js` `src/style.css` + MapLibre GL 本地文件<br>③ 写最小 `lib.rs`：Tauri Builder + 一个 hello command<br>④ 建 `.gitignore`（target/、cache/、node_modules/）<br>⑤ 建 `CLAUDE.md` 剃刀版（见第九部分） |
| **产物** | `cargo tauri dev` 能开一个空白窗口 |
| **验收标准** | ① 窗口能开 ② 目录是锁定的扁平结构 ③ `git init` 并首次提交 |
| **风险** | 低。Tauri 模板本身成熟 |
| **建文件夹** | 仅 src/、src-tauri/（工具链建），无新增 |

---

## 阶段 1：核心预览链路（核心技术验证）

| 项 | 内容 |
|---|---|
| **目标** | 验证 MapLibre + 本地 HTTP server + 源站瓦片这条链路跑通 |
| **前置** | 阶段 0 已验收 |
| **做什么** | ① `tile.rs` 段1：起一个 HTTP server，监听**动态端口**，路由 `/z/x/y.png`，返回图片字节，加 CORS 头<br>② `tile.rs` 段2：拿到 (z,x,y) 按 M1 方案拉取（此阶段暂只实现"未命中走源站"，缓存先 stub）<br>③ **图源 URL 已确认**：ArcGIS 地形阴影 `https://server.arcgisonline.com/ArcGIS/rest/services/World_Shaded_Relief/MapServer/tile/{z}/{y}/{x}`（ArcGIS z/y/x 格式，国内可直连，不需 Referer）<br>④ 端口通过 Tauri command 传给前端<br>⑤ `index.html` 引入 MapLibre GL（CDN 或本地）<br>⑥ `map.js`：new maplibregl.Map，raster source 指向 `http://127.0.0.1:{port}/{z}/{x}/{y}.png` |
| **产物** | **能看到世界地图**，能平移缩放 |
| **验收标准** | ① 默认能看到全球底图 ② 缩放到希腊区域瓦片正常加载 ③ MapLibre 控制台无瓦片 404 报错（源站可用） |
| **风险** | 低。URL 已确认，国内可直连 |
| **卡壳预案** | 若源站两步连不上，停下来找用户讨论（不要瞎试） |

---

## 阶段 1.5：Skia 冒烟验证（spike，不入正式代码）

| 项 | 内容 |
|---|---|
| **目标** | 验证 skia-safe 在 Windows + Tauri 工具链下能编译、能画图、能存 PNG |
| **前置** | 阶段 0（不依赖阶段 1） |
| **为什么提前** | R1 是全项目最大技术赌注。越早暴露越省成本（inkTrans"10 分钟换模型 > 4 天改管线"）。 |
| **做什么** | ① 新建一个独立的小 Rust 项目（不入 MapitDown 仓库，或放仓库根的临时 spike 文件夹，验证完删）<br>② Cargo.toml 加 skia-safe<br>③ 写 30 行代码：创建 surface → 画矩形/圆 → 画一段线 → surface 保存成 PNG<br>④ `cargo build` 看能否编译（Windows 下需 gn/ninja，可能要装 VS Build Tools）<br>⑤ 运行，检查 PNG 文件 |
| **产物** | 一张 Skia 生成的 PNG（哪怕只是几个色块） |
| **验收标准** | ① 编译通过 ② 跑出 PNG ③ PNG 用图片查看器能打开 |
| **风险** | **高**。skia-safe 在 Windows 编译环境苛刻 |
| **失败处理** | 若两次尝试编译失败/跑不起来 → 启动备选方案（见第七部分），找用户讨论 |
| **重要** | spike 代码**不进主干**。验证成功后，正式的 Skia 用法在阶段 6 才进 export.rs |

---

## 阶段 2：缓存 + 图源切换

| 项 | 内容 |
|---|---|
| **目标** | 完整实现 M1 缓存方案 + 图源切换入口 |
| **前置** | 阶段 1 已验收 |
| **做什么** | ① `tile.rs` 段3：瓦片按 app_data_dir/cache/tiles/z/x/y.jpg 存盘（Tauri 官方推荐路径，见第四部分目录树注释）<br>② 补全 M1 完整逻辑：先查缓存→未命中走源站→源站失败旧缓存兜底→返回空<br>③ `config.rs`：存当前图源 URL（可读写），config.json 放 app_data_dir<br>④ 前端菜单栏加"图源切换"入口（弹出输入框改 URL，存 config） |
| **产物** | ① 第一次看希腊：从源站拉，落盘缓存<br>② 断网重开软件：希腊区域仍显示（走缓存）<br>③ 未缓存区域断网：空白<br>④ 菜单能换图源 URL |
| **验收标准** | 上述四个场景都能复现 |
| **风险** | 低 |

---

## 阶段 3：纯逻辑层

| 项 | 内容 |
|---|---|
| **目标** | 建 models.rs + geom.rs + 纯函数 + 单元测试 |
| **前置** | 阶段 0 |
| **做什么** | ① `models.rs`：Geometry 枚举（Point/LineString/Polygon/MultiPoint/MultiLineString/MultiPolygon）、Feature 结构（含 `kind: FeatureKind`）、Layer、ExportConfig、bbox 等<br>② `geom.rs`：GeoJSON→Feature（正向）、Feature→GeoJSON（反向，D5 需要）<br>③ 坐标换算纯函数：经纬度↔墨卡托↔瓦片编号、Haversine 距离、bbox 面积（参考旧 core.py）<br>④ NE 精度自适应函数（按宽度选 10m/50m/110m）<br>⑤ 时期容差过滤函数（±200 年）<br>⑥ 每个纯函数配 `#[test]` |
| **产物** | `cargo test` 全绿 |
| **验收标准** | ① 坐标换算往返一致 ② GeoJSON↔Feature 往返无损 ③ 精度自适应边界正确 ④ 容差过滤命中正确 ⑤ 快速缩放希腊区域（连续放大缩小5次），内存不持续增长，瓦片请求无丢失。|
| **风险** | 低 |
| **建文件夹** | 无新增 |

---

## 阶段 4：数据源（从易到难）

| 项 | 内容 |
|---|---|
| **前置检查** | ~~确认阶段3 models.rs 的 Feature 结构是否预留投影坐标缓存字段。若未预留，先回阶段3补 projected_geometry: Option<ProjectedGeometry> 字段，再进入阶段4。~~ **2026-06-20 判定：不需要现在预留。** 阶段4只做解析不碰渲染，投影坐标缓存是阶段6导出渲染时才需要；现在定 ProjectedGeometry 类型为时过早，阶段6开始前再评估是否需要。即使阶段6要加，Option 字段默认 None 不影响阶段4解析代码。
| **目标** | 5 个数据源解析成统一 Feature（不含渲染） |
| **前置** | 阶段 3 已验收 |
| **顺序**（按难度递增） | ① `user_source.rs`（用户 GeoJSON，自动检测几何，Polygon→Territory）<br>② `natural_earth.rs`（在线下载 naciscdn.org，Shapefile 解析，精度自适应，过滤）<br>③ `darmc.rs`（纯本地 GeoJSON，6 罗马时期，全部 Territory）<br>④ `awmc.rs`（纯本地 GeoJSON，16 层，infrastructure→Normal / political→Territory，±200 年容差）<br>⑤ `chgis.rs`（纯本地 Shapefile，**GBK 编码**，朝代年份过滤）—— 最难放最后 |
| **mod.rs** | 抽象 trait（只定义"解析成 Feature"接口，不提下载）+ GeoJSON→Feature 共享翻译（调 geom.rs） |
| **每个源的验收** | 配集成测试 + 黄金样本（见下「测试用例清单」） |
| **测试用例清单** | **4a user_source**：①解析 Point 样本→断言数量正确、kind 全 Normal、geometry 是 Point ②解析 Polygon 样本（势力范围）→断言数量正确、kind 全 Territory、geometry 是 Polygon ③properties 原样保留（name/name_en 等字段在）④.geo.json 和 .json 后缀都支持<br>**4b natural_earth**：①解析 ne_50m_coastline→断言要素数>0、几何 LineString、kind=Normal ②精度自适应边界：<2000km→10m / 2000-5000km→50m / >5000km→110m ③kind 标记：admin_0_countries→Territory / coastline→Normal ④bbox 空间过滤生效（只返回相交要素）⑤110m 在线下载标 `#[ignore]`（需网络）<br>**4c darmc**：①解析 117CE→断言要素数>0、全 Territory、几何 MultiPolygon ②时期过滤：year=117 命中 / year=500 不命中（500-117=383>200 容差）③6 个文件各对应年份正确映射<br>**4d awmc**：①解析 roads→断言 MultiLineString、kind=Normal ②解析某 political 层→断言 MultiPolygon、kind=Territory ③MultiLineString 不拍平（保留原类型）④infra 组不过滤时期 / political 组按时期过滤<br>**4e chgis**：①解析 prefectures(GBK POLYGON)→中文属性不乱码（府名可读，肉眼硬指标）、全 Territory ②解析 capitals_all(GBK POINT)→中文不乱码、全 Normal ③时期过滤：BEG_YR/END_YR（CHGIS v6系列）+ START_YEAR/END_YEAR（HGC系列rivers）+ ±200 年容差 ④kind 标记：prefectures→Territory / counties+capitals+rivers→Normal ⑤rivers 是 POINT 不是线（17个点状地名） |
| **产物** | 每个源能独立解析出 Feature 列表 |
| **风险** | 中。CHGIS 的 GBK 解码、Shapefile 解析（Rust crate 选择）是新点 |
| **建文件夹** | `sources/` 及 6 个 .rs（**用户已审核，预批准**） |
| **卡壳预案** | Rust Shapefile 库（如 shapefile crate / gdal）若两步搞不定，找用户讨论 |

---

## 阶段 5：预览叠加 + 文件树 + 时期

| 项 | 内容 |
|---|---|
| **目标** | MapLibre 叠 GeoJSON layer 粗略预览 + 文件树 + 时期选择器（UI 布局见第七部分） |
| **前置** | 阶段 4（至少 user_source + 1 个开源源）已验收 |
| **做什么** | ① 文件树：Windows 资源管理器风格，两折叠组"用户导入"/"开源数据"，眼睛图标控制可见性<br>② 开源数据下按源分（NE/CHGIS/AWMC/DARMC）<br>③ 时期选择器（D2：只影响 CHGIS/AWMC/DARMC），改了刷新下面图层<br>④ 前端读图层数据（经 Tauri command 从 Rust 拿 Feature），转 GeoJSON 喂 MapLibre<br>⑤ 粗略预览（D6 备忘既定：只看位置+可见性，不追求样式精度） |
| **产物** | 勾选图层 → 地图实时显示位置和形状 |
| **验收标准** | ① 勾/取消图层地图立即响应 ② 换时期 CHGIS/AWMC/DARMC 刷新，NE 不受影响 ③ 缩放/平移不丢图层 |
| **风险** | 低。MapLibre 叠 GeoJSON 是原生能力 |
| **建文件夹** | 无新增 |

---

## 阶段 6：完整导出（核心功能）

| 项 | 内容 |
|---|---|
| **目标** | 框选 + 导出 PNG/SVG/GeoJSON（导出按钮状态机见第七部分） |
| **前置** | 阶段 1.5（Skia 验证过）+ 阶段 4 + 阶段 5 |
| **做什么** | ① 框选交互：右键拖拽画框，实时显示选框，记录 bbox<br>② `export.rs`：所有函数**强制接受 bbox 参数**（Rust 强类型保证无框选编译期报错）<br>③ export 流程：bbox → 向 tile.rs 要瓦片 → Skia 拼成底图 PNG<br>④ 导出按钮状态机：未框选→禁用 / 框选无图层→PNG / 框选有图层→SVG+PNG+GeoJSON<br>⑤ SVG：底图 base64 强制内嵌第一层（无开关）+ 矢量层（按 FeatureKind 分支渲染）<br>⑥ GeoJSON：调 geom.rs Feature→GeoJSON<br>⑦ 弹窗（备忘待讨论项3）：选路径+文件名，config 记上次路径，文件名自动生成（日期+范围）可改<br>⑧ 单独 PNG = SVG 内嵌的同一张（一次渲染，避免重复） |
| **产物** | 能导出 PNG / SVG（含底图+矢量）/ GeoJSON |
| **验收标准** | ① 未框选点导出被拦 ② 无图层只出 PNG ③ 有图层出 SVG+PNG+GeoJSON 三件套 ④ SVG 在浏览器/Inkscape 打开底图可见 ⑤ PNG 和 SVG 内嵌底图视觉一致 ⑥ 参考图回归（T1）：关键 bbox 存参考图哈希 |
| **风险** | 中。Skia 渲染 + bbox→瓦片范围算法 + SVG 拼装 |
| **建文件夹** | 无新增 |

---

## 阶段 7：样式系统

| 项 | 内容 |
|---|---|
| **目标** | style.rs 默认 + config.rs 覆盖 + 合并 + 样式区 TAB（UI 布局见第七部分） |
| **前置** | 阶段 5 + 阶段 6 |
| **做什么** | ① `style.rs`：每个图层默认颜色/线宽/点大小硬编码（具体颗粒度**写代码时分析开源数据后定**）<br>② 查询接口：图层名→默认样式<br>③ 合并：默认(style.rs) + 用户覆盖(config.rs) → 最终样式<br>④ 前端样式区：Y 形态，TAB 按选中图层几何类型自动激活，点/线/面/文本一行横向平铺<br>⑤ 用户调样式 = 覆盖默认存 config<br>⑥ 开源和用户图层都可编辑（备忘既定，取消旧版二分法） |
| **产物** | 调样式 → 画布和导出实时反映 |
| **验收标准** | ① 改颜色/线宽画布立即变 ② 重启软件样式保留（存了 config） ③ 不同几何类型 TAB 正确激活 |
| **风险** | 低 |

---

## 阶段 8：收尾

| 项 | 内容 |
|---|---|
| **目标** | 完善状态栏、菜单栏、导出按钮、整体打磨（UI 布局见第七部分） |
| **做什么** | ① 状态栏（进度/坐标/缩放）<br>② 菜单栏完善（图源切换已在阶段 2）<br>③ 导出按钮状态机 UI 化<br>④ 打包（`cargo tauri build`）<br>⑤ 端到端走一遍完整流程 |
| **产物** | 一个完整可用的地图工具 |
| **验收标准** | 从打开软件→框选→叠图层→调样式→导出，全流程顺畅 |

---

# 第七部分：UI 布局（初稿确定）

## 主窗口布局（用户确认版）

```
┌─────────────┬─────────────────────────────┐
│  文件树      │         画布（MapLibre GL）    │
│ (类Windows  │         （大面积，主力区域）    │
│  资源管理器) │                               │
│             ├─────────────────────────────┤
│ ▼ 用户导入   │ [点] [线] [面] [文本]          │ ← 一行文本高度，横向平铺
│  👁 城邦.geo │ 颜色■  线宽●─● 2px            │
│  👁 势力.geo ├─────────────────────────────┤
│ ▼ 开源数据   │ 状态栏                        │
│  👁 NE海岸线  │                               │
│  👁 CHGIS唐  │                               │
└─────────────┴─────────────────────────────┘
```

| 区域 | 说明 |
|---|---|
| 左侧面板 | 统一文件树（Windows 资源管理器风格），分"用户导入"和"开源数据"两个折叠组 |
| 右上画布 | MapLibre GL 地图预览，大面积，主区域 |
| 右下样式区 | 3-4 个 TAB（点/线/面/文本），**一行文本高度横向平铺**，给画布留足够空间 |
| 底部 | 状态栏 |

## 文件树设计

- 类 Windows 资源管理器风格
- 分两大折叠组："用户导入" / "开源数据"
- **底层完全一样**：开源图层和用户图层在数据模型上是平等的，都是"一个 GeoJSON + 一份样式"
- UI 上分组只是为了分类管理，不意味着二者有本质区别

## 样式区设计（Y 形态，用户确认）

- **每个图层独立样式**，不是全局几何默认
- **TAB 根据选中图层的几何类型自动激活**：选中线图层 → 线TAB 显示，其他 TAB 隐藏/灰掉
- 点/线/面/文本 TAB **全部一行文本高度横向平铺**，UI 不杂乱
- 图层加载时 = 默认样式表（style.rs）打底
- 用户调整 = 覆盖默认，存 config.rs
- **开源和用户图层都一样可编辑**，旧项目的"开源=只读默认，用户=可编辑"二分法被取消

## 导出按钮设计

- **单窗口常驻**：没有页面切换的概念（GIS 工具就该如此）
- **导出按钮状态机**：用一个按钮 + 状态自动判断，不堆多个按钮
- **状态**：
  - 未框选 → 按钮禁用/提醒
  - 框选无图层 → 导出底图 PNG
  - 框选有图层 → 导出 SVG(含底图) + PNG + GeoJSON（三件套，见第二部分导出产出表）

## 菜单栏

- **图源切换入口**：已实现（阶段 2 验收），无需重做
- 其他菜单项待定

---

# 第八部分：备选方案（仅当主方案卡壳时启用）

## Skia 走不通的备选（R1 失败时）

| 备选 | 做法 | 取舍 |
|---|---|---|
| A | SVG 字符串拼接（手写 SVG XML）+ `image` crate 处理 PNG | 无外部渲染依赖，但 SVG 复杂图形要自己算坐标；PNG 需瓦片拼接 |
| B | 用 `resvg`/`usvg`（Rust SVG 渲染库）渲染 SVG 成 PNG | 比 Skia 轻，但仍需验证编译 |
| C | 让 MapLibre 截图当底图 PNG（违背 M2，最后手段） | 违反"导出底图=Skia 现拼"，仅作应急 |

**启用任何备选前必须找用户讨论**（符合"两步换方向"）。

---

# 第九部分：进度看板

> 每个阶段完成后回来更新本表。接手 AI 看这里判断当前状态。

| 阶段 | 状态 | 完成日期 | 备注 |
|---|---|---|---|
| 0 脚手架 | 已验收 | 2026-06-19 | 空白窗口跑通 |
| 1 核心预览链路 | 已验收 | 2026-06-20 | MapLibre直连ArcGIS，去掉本地HTTP server（axum路由问题待阶段2） |
| 1.5 Skia 冒烟 | 已验收 | 2026-06-20 | 预编译命中，3分钟编译，技术风险降至最低 |
| 2 缓存+切换 | 已验收 | 2026-06-20 | 方案B（MapLibre addProtocol + Tauri invoke）落地。M1 缓存四步全通：首次拉源站落盘、断网命中缓存、未缓存区域断网空白、图源切换菜单可用——四场景用户肉眼验收通过。已知小瑕疵：cache 文件扩展名写死 `.jpg`（ArcGIS 实际返回字节由 MapLibre 按内容识别，不影响功能），后续统一清理 |
| 3 纯逻辑层 | 已验收 | 2026-06-20 | models.rs（Geometry/Feature/FeatureKind/Layer/Bbox/ExportConfig）+ geom.rs（墨卡托/瓦片/Haversine/NE精度自适应/时期容差/GeoJSON双向翻译/日期线探测）落地。过程中自查修正2个真bug：①瓦片公式 atanh(sin) 误写应为 atan(sinh)（查OSM官方公式确认）；②时期容差改为单边语义（避免双重放宽）。极值防御已做（纬度越界报错、日期线探测）。**2026-06-20 体检后续**：按第三方体检报告（docs/2026-06-20_Kimiv2.7对geom.rs的体检.md）做低风险加固——解析函数签名改切片、parse_position/crosses_date_line 注释完善、补 MultiLineString/MultiPolygon/仅end 三测试。当前 24 单元测试全绿（geom 20 + models 2 + tile 2）。体检中暂缓项（Web墨卡托半径、Feature.id往返、bbox跨日界线等）登记在 docs/技术债/2026-06-20_geom.rs体检与技术债.md，留待阶段4/6 |
| 4 数据源 | 已验收 | 2026-06-20 | 5个数据源全实现，44单元测试全绿（+1在线下载占位ignored）。4a user_source（Polygon→Territory）/4b natural_earth（Shapefile解析+精度自适应+bbox过滤）/4c darmc（6罗马行省图层）/4d awmc（16图层infra/political分组）/4e chgis（GBK Shapefile中文不乱码+要素级时期过滤）。跳过：provinces（HGC克里米亚误放chgis目录，与项目无关）、capitals_prov/pref（与capitals_all逐字节重复）。小瑕疵不阻塞：chgis.rs parse_chgis_shapefile的start_key/end_key参数未用、period_filter测试有冗余代码 |
| 5 预览叠加+文件树+时期 | 未开始 | — | |
| 6 完整导出 | 未开始 | — | |
| 7 样式系统 | 未开始 | — | |
| 8 收尾 | 未开始 | — | |

## 阶段 4 子步进度（数据源，分 5 步）

| 子步 | 源 | 状态 | 备注 |
|---|---|---|---|
| 4a | user_source | 未开始 | 数据已搬（无预置数据，运行时读用户文件）。样本结构已摸清：8个Point+1个Polygon势力范围，properties有name/name_en/category/polity_type/period。详见交接文档第二节 |
| 4b | natural_earth（在线/缓存） | 未开始 | 数据已搬（cache/sources/ne/，14个数据集，10m+50m共156M）。110m未搬，运行时按需从naciscdn.org下载。GBK不涉及 |
| 4c | darmc | 未开始 | 数据已搬（cache/sources/mediterranean/darmc/，6个geojson共2.4M）。纯GeoJSON，无Shapefile，最简单 |
| 4d | awmc（16层） | 未开始 | 数据已搬（cache/sources/mediterranean/awmc/，16个geojson共21M）。注意：MultiLineString不要拍平（旧项目拍平了，新项目保留原类型） |
| 4e | chgis（GBK） | 未开始 | 数据已搬（cache/sources/chgis/，8个子目录共90M）。最大坑：dbf属性表GBK编码需encoding_rs解码，中文不乱码是验收硬指标。**2026-06-20 调研定稿**：6个category去掉2个——capitals_prov/capitals_pref与capitals_all逐字节相同删除；provinces是HGC(克里米亚历史地名)数据误放chgis目录，与CHGIS v6无关，与项目主题不直接相关，**跳过不接入，来龙去脉待查**。最终5个category：prefectures(GBK POLYGON Territory)/counties(UTF-8 POINT Normal)/capitals_all(GBK POINT Normal)/capitals_cnty(GBK POINT Normal)/rivers(UTF-8 POINT Normal)。编码混合：provinces/rivers/counties用UTF-8，prefectures/capitals_all/capitals_cnty用GBK。时期字段：CHGIS v6用BEG_YR/END_YR，HGC用START_YEAR/END_YEAR |

---

# 第十部分：CLAUDE.md 剃刀版（阶段 0 落地内容）

> 放 `MapitDown/CLAUDE.md`。3 条墙，不是 14 条缝。

```markdown
# CLAUDE.md

## 1. 扁平化是第一红线
目录结构见《MapWorkbench重写_实施方案.md》第四部分。任何新建文件夹的冲动
必须先征得用户书面同意，禁止直接 mkdir。已审核的 sources/ 结构不动。

## 2. 逐阶段验证，不跳步
每阶段有可见产物和验收标准。没验收不进下一阶段。同一技术点两次踩坑，
停下来找用户讨论换方向，不要硬怼。

## 3. 用户不写代码
用户掌控模块级别，不看具体实现。每步动手前把方案向用户复述确认。
产物用眼睛看（截图/文件/效果），不要用测试数字当唯一证据。
```

---

# 第十一部分：给接手 AI 的交接清单

接手时按此清单自查：

- [ ] 读了本文第一部分三条铁律？
- [ ] 读了第四部分目录红线？
- [ ] 看了第九部分进度看板，知道当前在哪个阶段？
- [ ] 找到当前阶段，读了它的前置/做什么/产物/验收/风险？
- [ ] 动手前，把该阶段方案向用户复述确认了？
- [ ] 如果要建文件夹——确认它在"例外预批准清单"里，或已获用户同意？
- [ ] 如果要碰 Skia——确认阶段 1.5 的验证结果（成败决定阶段 6 走法）？
- [ ] 记住：git 提交由 AI 代劳（用户不会操作），每阶段验收后提交，提交前给用户看 status？

---

**本方案与 `docs/2026-06-19_阶段讨论备忘.md` 共同构成 MapWorkbench 重写的完整蓝图。
备忘管"决策是什么"，本方案管"怎么干"。**
