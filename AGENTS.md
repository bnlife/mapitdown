# Maploom 项目规范

基于 Tauri v2 + Vue 3 + shadcn-vue 的桌面地图制图工具。用在线栅格瓦片作底图，批量导入矢量数据绘制历史地图 / 行政区划地图。

网络环境在国内，别访问谷歌和维基百科，GitHub 大概率能访问。

## 技术栈

- **前端**: Vue 3 + TypeScript + Vite
- **UI 组件**: shadcn-vue（基于 Reka UI），style=new-york，baseColor=neutral
- **样式**: Tailwind CSS v4（`@theme inline` + CSS 变量亮暗双主题）
- **地图引擎**: MapLibre GL（npm 包，非本地副本）
- **桌面端**: Tauri v2
- **状态管理**: Pinia

## 项目结构

```
src/
├── components/
│   ├── ui/         # shadcn-vue 组件源码（不要在使用处覆盖样式）
│   ├── app/        # 应用级组件（Toolbar / TasksDialog / OverlayChips / SourceManagerDialog）
│   └── map/        # 地图相关组件（画布 / 图层 / 图源 / 样式 / 画布控件 MapControls）
├── stores/         # Pinia 状态（source / overlay / layer / project / tool / task）
├── bridge/         # Tauri invoke 桥接层，所有命令收口于此
├── lib/            # 工具函数（cn / 格式化 / stack 统一图层栈 / builtin 内置专题数据 / labels 标注字段推断 / handdraw 手绘平滑抽稀与闭合算法 / style 样式解析）
├── types/          # 全局类型
└── styles/         # global.css（CSS 变量 + @theme + 语义类）

src-tauri/src/
├── commands/       # Tauri 命令层（薄控制器）
├── config.rs       # 配置持久化（图源清单 / 视口）
├── tile.rs         # 瓦片下载管线
├── geom.rs         # 球面量测
├── imports.rs      # 批量导入解析
├── tasks.rs        # 任务存储（tasks/index.json + tasks/<id>.json）
├── project.rs      # 工程文件 / 导出
├── state.rs        # 共享状态
├── error.rs        # 统一错误类型
└── lib.rs          # Builder + 命令注册
```

## 构建与测试命令

```bash
npm run dev          # 启动开发服务器
npm run tauri dev    # 启动桌面应用（推荐）
npm run build        # 类型检查 + 前端构建
npm run typecheck    # vue-tsc 类型检查
npm run clippy       # Rust 静态检查
npm run test         # vitest（前端）+ cargo test（后端需手动）
npm run prebuild     # typecheck + clippy
npm run tauri build  # 正式打包（release exe + NSIS 安装包）
```

### 打包规范（正式交付）

- `bundle.targets` 固定为 `["nsis"]`，产物在 `src-tauri/target/release/bundle/nsis/Maploom_<version>_x64-setup.exe`；交付时复制一份到项目根目录，避免 `target/` 被清理后丢失安装包。
- **不要改回 `targets: "all"`**：MSI 需要 Tauri 自动下载 WiX 3.14（`github.com/wixtoolset/wix3/releases/.../wix314-binaries.zip`），本机该大文件下载不通，会卡死在 `Verifying wix package`；而 NSIS 3.13 与 `nsis-tauri-utils` 走 `github.com/tauri-apps/...` 可正常下载，且 `%LOCALAPPDATA%/tauri/NSIS` 已有缓存。
- 安装包是 `currentUser` 模式（无需管理员），装到 `%LOCALAPPDATA%/Maploom`，带 `uninstall.exe`；安装器自动创建桌面与开始菜单快捷方式。
- 安装版与 dev 版共用 `identifier: com.maploom.app`，因此共用 `%APPDATA%/com.maploom.app/config.json` 与瓦片缓存，重装/升级不丢图源配置和缓存。

### 版本管理（2026-12-25 起）

- 本目录 `C:/Users/叙拉古的城主/maploom` 已是 git 仓库，远端 `origin` = <https://github.com/bnlife/mapitdown>，工作分支 `maploom`（`main` 是旧 mapitdown 项目，不要动）。
- 每次阶段性改动完成后：`git add -A && git commit -m "…" && git push`，提交信息写清阶段/回滚原因；砍功能前先提交一次，以后回滚能找回版本（阶段 20 气象功能被整套回滚时就没有历史可查，才补建此仓库）。
- `.gitignore` 已排除 `node_modules/`、`dist/`、`src-tauri/target/`、`src-tauri/gen/schemas/`、`Maploom_*_x64-setup.exe`、`*.miora`；文档 `.progress.md` / `AGENTS.md` / `architecture.md` / `Readme.md` 随代码一起提交。

## Rust 开发规则（强制）

修改 `src-tauri/` 下任何 `.rs` 文件后，**必须运行 clippy 验证**：`npm run clippy`。
有警告就修掉，禁止用 `#[allow(clippy::xxx)]` 抑制（除非有明确理由）。

## 前端开发规则（强制，沿用 talkie 标准）

1. **禁止在使用处覆盖组件样式** — 改组件源码一次，到处生效
2. **禁止使用原生 `<button>` 和 `<input>`** — 必须用 `<Button>` / `<Input>`（色板、文件选择等同样适用）
3. **禁止在 class 中覆盖 variant** — 颜色、hover、shadow 通过 variant prop 控制
4. **禁止手写 UI 组件** — 必须使用 shadcn-vue 提供的组件
5. 新增 shadcn-vue 组件须先通过 CLI 安装到 `src/components/ui/`
6. 所有 Tauri 调用经 `bridge/`，组件和 store 不直接 `invoke`

## 核心设计判断

- **瓦片管线**：`tile://{sourceId}/{z}/{x}/{y}` 协议拦截 → `get_tile(source_id,z,x,y)` 按 id 取模板 → 缓存优先 → 模板渲染拉源站 → 写缓存 → 失败回退旧缓存 → 空瓦片。模板 `{z}/{x}/{y}` 顺序由 URL 自身决定（ArcGIS 常为 `{z}/{y}/{x}`）。改协议签名时务必同时改 buildStyle 里的 tiles 模板与 addProtocol 的参数解析，三者不一致会导致全部图源白屏。
- **动态图层 TTL 已随气象叠加层回滚（2026-12-25）**：阶段 20 为 GIBS 云图加过 `cache_ttl_secs` + `?v=` 刷新参数 + `read_fresh/ttl_expired`，用户实测叠加到底图效果不佳后整套移除；若将来再接需要定时刷新的动态瓦片源，按旧方案重做（Rust 按 mtime 判过期、前端每隔一个 TTL 窗口重建 source），不要把 `?v=` 参数留在协议解析里。
- **缓存按图源 id 分目录**，切换图源不串味。
- **底图 / 叠加层分层**：底图不透明、唯一互斥、锁栈底；叠加层是带 alpha 的透明瓦片，可多个。两者与 GeoJSON 图层共用 `projectStore.stack`（`r:` / `v:` 键，头部在上），MapCanvas 按栈顺序自下而上重建 source/layer。
- **图源目录 = 实测可达的内置预设 + 用户自定义 URL 模板**，不内置任何密钥；坐标偏移问题（GCJ-02 等）暂不处理。
- **新增内置预设必须同时把 `CONFIG_SCHEMA_VERSION` 加 1**：用户 `config.json` 已落盘，默认清单只在配置缺失/损坏时写入，靠 `migrate()` 在版本更低时「按 id 补齐、不覆盖自定义」才能把新预设送进已有安装。只改 `PRESETS` 而不 bump 版本，老用户看不到新图源。
- **删除内置预设同样要 bump 版本**，并把 id 加入 `config.rs` 的 `RETIRED_PRESETS`：`migrate()` 只在版本更低时按 id 移除 `builtin` 项（用户自定义项即使同 id 也不动），否则老安装的 `config.json` 会一直留着已删图源。
- **融合栅格叠加层无法从源站拆分时，在后端瓦片管线按颜色后处理（`src-tauri/src/hydro.rs`）**：`esri-hydro-ref`「水系参考（河流/湖泊）」是 Esri 单张融合栅格（MapServer 仅 1 个融合图层、只能取 `tile/{z}/{y}/{x}`，无子图层/导出接口），瓦片同时烤进蓝色水系（河流/湖泊/水系名，B > R）、淡紫灰行政边界（R≈B>G）、中性灰国名（R=G=B）。需求只要水系 → 下载成功后、写缓存前按 `b <= r` 置透明剔除边界与国名，仅保留蓝青色系水体/河流/水系名；解码/编码失败回退原图，仅对 `HYDRO_REF_SOURCE_ID` 生效。改这类后处理必须 bump `CONFIG_SCHEMA_VERSION` 并在 `load_or_init` 清该源旧缓存（v12 清 `cache/tiles/esri-hydro-ref`）。
- **叠加层预设必须是带 alpha 的透明瓦片**。`google-label-zh`「中文地名标注」用 `grc.io0.co/maps/vt?lyrs=h`（Google 标注层，调色板 PNG 带 `tRNS`，中文、字号大于 Esri 英文层）。**原始 `lyrs=h` 把道路线段 + POI 图标 + 地名一起烤进同一张 PNG**；schema v11 起模板追加 `&apistyle=s.t%3A3%7Cp.v%3Aoff%2Cs.t%3A2%7Cp.v%3Aoff`（关道路几何 `s.t:3` 与 POI `s.t:2`，实测 grc.io0.co 镜像 z8–z19 生效），只留中文地名 / 路名文字 / 水系名，不再与「道路网」叠加层重复画路。路名文字与地名同属标签组 `s.t:1`，apistyle 分不开，只能去掉线条与 POI 图标。**改内置模板必须 bump `CONFIG_SCHEMA_VERSION`（现 12）并在迁移里按旧模板精确匹配替换、同时清掉该源旧缓存目录**（`cache/tiles/google-label-zh`，否则命中旧瓦片仍带道路）；用户改过模板的不动。与 `esri-boundaries`（英文注记、无道路）定位互补、并存不替换。`openrailway-global`「全球铁路网」用 OpenRailwayMap 标准层 `https://a.tiles.openrailwaymap.org/standard/{z}/{x}/{y}.png`（透明调色板 PNG，512×512 按 `tile_size: 256` 渲染，z0–z19 可达，含线路/编号/站名）；按用户要求只收全球网，国内 `tile.renchang.me` 不纳入。高德 `style=8` 虽是中文大字且含国界，但 GCJ-02 偏移，接国内图源/坐标方案时再评估。
- **气象叠加层已于 2026-12-25 回滚**：阶段 20 曾接入三条 NASA GIBS 叠加层（`gibs-himawari-ir` 向日葵-9 红外、`gibs-viirs-truecolor` VIIRS 真彩、`gibs-imerg-precip` IMERG 降水）及动态 TTL，用户实测叠加到底图上效果不好，整套移除；三个 id 进 `config.rs` 的 `RETIRED_PRESETS_V10`，schema v10 迁移只删 `builtin` 项（同 id 的自定义项保留）。**数据源一律只用 WGS84（底图、导入数据、量测、内置文物层），不要再接高德/腾讯（GCJ-02）或百度（BD-09）**，否则会与底图全部错位；用户已明确只用国外源。
- **叠加层预设的顶栏短标签用 `short_name`**（边界 / 道路 / 海洋 / 水系 / 中文标注 / 铁路），空则回退 `name`；新增预设时补上 `short_name`（`Preset` 结构体与 `builtin_sources()` 里同步补），`migrate()` 对老配置只补空字段、不覆盖自定义值。
- **面板不展示 URL 模板正文**，仅保留悬停提示；图源信息靠名称与分组表达。
- **侧栏默认收起**（`sidebarOpen` 初值 false），画布优先；**阶段 34 起侧栏贴右侧以覆盖层叠加在画布上（`.sidebar-dock`，宽 288px、实色不透明、左侧阴影、滑入 180ms），不再挤占画布宽度，地图不 resize 不跳动**；展开后只有一个头部 `sidebar-head`（`图层 | 样式` tab + 右侧收起 ✕；阶段 37 起不再放「＋ 添加」菜单），下面直接是图层/样式内容，**没有独立任务区、没有重复的面板标题、没有内层卡片边框**。「图层」面板开关在顶栏最右（`.topbar-layers-btn`，Layers 图标 + 「图层」文字，展开时高亮，点击开合；阶段 35 从画布右上角移到顶栏，侧栏头 ✕ 同样可收起；专注模式左上角仍是「退出专注」`.canvas-corner-btn`）。侧栏打开时画布右侧控件组（MapLibre 缩放、`.map-controls` 图钉、`.basemap-fab`）整体左移 288px 让位（`right` 同步过渡 180ms）。**自动展开仅在当前无活动图层时触发**（进入绘制模式且 `!layerStore.active` 才展开并定位到图层 tab；已有活动图层不自动弹出，避免盖住右侧画布）。**用户要求合并原先的「任务」「图层」两个角落按钮**。顶栏分段组放几何工具 `手绘 / 橡皮擦 / 点 / 线 / 面`（阶段 28 起手绘在首位，阶段 31 橡皮擦紧挨手绘右侧），不设「浏览」位——再点当前工具或 Esc 回 `pan`。
- **任务管理收进文件菜单（2026-12-25 阶段 25）**：顶栏不再放任务名按钮（`TaskSwitcher.vue` 已删除）——原因：滚动/缩放地图会触发 `dirty`/`saving`，任务按钮里的琥珀保存点出现/消失会让按钮宽度抖动，用户要求去掉。任务管理改为 `文件 ▾ → 管理任务` 打开的 `components/app/TasksDialog.vue`（替代原 `TaskSwitcher` 弹层：标题「任务 n 个」+ `＋ 新建`；每行点击切换、双击条目或铅笔图标就地重命名、垃圾桶图标在行内显示「删除此任务？ 取消 / 删除」确认；当前任务活动态高亮；重命名输入框内 Esc 只取消改名）。任务排序、自动保存、`flush` 逻辑不变。
- **比例尺沿用 MapLibre 原生直角样式**，不要在 `global.css` 覆盖圆角/阴影；`tauri.conf.json` 窗口默认 1200×760 且居中。
- **底图与叠加层入口分开**：底图是画布右下角 `BasemapFab`（手机地图 App 风格的圆角缩略图卡片：`getThumbnail` 取当前底图真实瓦片预览 + 「底图 / 底图名」角标，专注模式隐藏；**阶段 26 起默认展开，滚轮缩放或拖动地图时自动收成 40×40 的缩略图小控件（`.basemap-fab-collapsed`），阶段 27 起改为鼠标悬停（`mouseenter`）临时展开回完整卡片、移开（`mouseleave`）自动收起，展开态点击才唤出 `BasemapPicker`**（`expanded` 常驻展开 + `peek` 悬停临时展开，`isOpen = expanded || peek`；`collapse()` 同时清两者；无 hover 的触屏/键盘第一次点按只展开）——地图交互事件由 `MapCanvas` 的 `wheel`/`dragstart` 触发 `interact` 事件，`App.vue` 调 `fab.collapse()`）唤出的 `BasemapPicker` 底图选择器（标题只写「底图选择」、不显示预设数量徽标与底部说明行，卡片只显示名称、不显示 z 上限）；叠加层在顶栏是一排 `OverlayChips`（数据驱动自 `overlayCatalog`，短标签 `short_name || name`，激活态 `overlayStore.hasSource()`，常驻展开——**阶段 25 已删除右侧折叠 `‹` 按钮与 `OverlayMenu.vue`**，以后工具条变长再考虑折叠），**阶段 37 起叠加层开关只在顶栏 `OverlayChips`，不在任何菜单里重复列出**；内置专题数据集走紧挨其右的 `BuiltinMenu.vue`（分隔线 + `Landmark` 图标按钮 + 下拉菜单，按 `BUILTIN_DATASETS[].group` 分组列出数据集，点击添加/移除，有任一内置层时按钮 `.overlay-chip-active` 高亮，菜单打开时 Tooltip `:disabled`）；导入本地数据只走「文件 ▾ → 导入本地数据」（GeoJSON / JSON / CSV / TSV）。`AddMenu.vue` 与侧栏「＋ 添加 ▾」已于阶段 37 删除，不要再把叠加层列表加回菜单。内置专题数据入栈的是 `v:` 矢量图层，不是 `r:` 瓦片叠加层，不要混进 `OverlayChips`。
- **顶栏结构（2026-12-25 阶段 25 定稿）**：从左到右只有 `文件 ▾`（幽灵按钮，占原任务按钮位）+ 几何工具分段（手绘/橡皮擦/点/线/面）+ 量测分段（测距/测面积）+ `OverlayChips` 叠加层图标 + `BuiltinMenu` 内置专题图标（阶段 37）；**没有 `Maploom` 品牌文字**（`.topbar-brand` 已删，「这个文本标签没意义」）、**没有任务名按钮**、右侧不再单独放文件按钮。文件菜单项：管理任务 / 导入工程文件 / 另存工程副本 / 导入本地数据（阶段 37 前叫「批量导入数据」） / 导出 PNG / 导出 GeoJSON / 管理图源 / 专注模式 / 切换暗色（阶段 31 已删「笔/手指检测（临时）」）。**顶栏不显示「保存中… / 未保存」文字和「n 图层 / n 要素」统计**（统计只在侧栏 `layer-footer`）。用户嫌原任务按钮在滚动缩放时因保存点出现/消失而抖动，故直接移除。
- **底部状态栏已整体移除（2026-12-25 阶段 22）**：`StatusBar.vue` 已删除，`App.vue` 不再渲染底栏，`z / zN`、超限警告、量测文本、绘制顶点数都不再显示（量测数值仍在画布量测气泡/测量卡中，绘制提示在画布顶部提示条）。**不要再把状态栏加回来**——用户明确要求干掉。`BasemapPicker` 标题只保留 `底图选择` 四字，不加徽标/预设数/底部说明。
- **底图选择器卡片与滚动（2026-12-25 阶段 23）**：分类头改为「分类名（12px semibold 前景色）+ 数量（11px muted，无 · 分隔）+ 右侧 1px 分隔线」；卡片名 12px（`text-xs`），**不再显示 z 上限**（`z19` 那行已删）。滚动修复根因：`ScrollArea.vue` 的 `ScrollAreaRoot` 改为 `flex min-h-0 flex-col`、`ScrollAreaViewport` 改为 `min-h-0 w-full flex-1 outline-none`——此前 viewport `h-full` 在 flex 列里百分比高度解析失败，被外框 overflow-hidden 裁掉导致滚轮无效、也无滚动条；`BasemapPicker` 的 `DialogContent` 用 `flex max-h-[90vh] ... overflow-hidden`，`ScrollArea` 用 `min-h-0 flex-1`。改这里时要保证矮窗口下 `viewport.scrollHeight > clientHeight` 且滚轮可滚，别再写死 `max-h-[72vh]`。坐标由 `MapCanvas` 的 `.cursor-coord` 跟随鼠标显示，纯数值 `纬度, 经度`（`formatCoord`，4 位小数），在量测模式与拖动地图（`dragstart`/`dragend`）时隐藏，靠近右/下边缘自动翻转到指针另一侧；鼠标移出画布即清空 `toolStore.cursor` 与 `hoverPoint`。`MapLibre NavigationControl` 固定在右上角（`top-right`）。**地图库自带的版权署名控件（`Yandex ⓘ` / `maplibregl-ctrl-attrib`）已于阶段 26 删除**（`attributionControl: false`，相关 CSS 一并清理——用户明确要求去掉左边那个点；注意部分瓦片源条款要求公开分发时保留署名，若将来对外发布需重新评估）。`Toaster` 改 `bottom-center`；改动这些位置时不要把导航控件挪回右下角。
- **自定义 class 覆盖 shadcn 组件尺寸时写在 `global.css` 无层区**：Tailwind v4 的 `@layer` utility 会压过 `@layer components`，写在 components 里不生效。Button 无 `outline` variant，用 `secondary`。
- **叠加层幂等**：同一目录项最多一层，`addFromSource` 内部先查 `hasSource`；`toggleSource` / `removeBySource` 会同时清掉 `projectStore.stack` 里的 `r:` 键。下拉菜单与图层面板的状态必须闭环。
- **MapCanvas 的 `rebuildTimer`（底图重建）与 `syncTimer`（图层同步）必须分开**，共用定时器会互相取消，导致 `activeId` 已变而地图仍停在旧底图。`activeId` 的 watch 在 `map` 为 null 时直接返回，首次建图交给 `onMounted`。
- **任务 = 完整工程快照**：`app_data_dir/tasks/<task-id>.json` 即 `maploom.project/2`，`tasks/index.json`（`maploom.tasks/1`）存 `last_task_id` + `TaskMeta[]` 摘要；写入走临时文件 + rename 原子替换，`list_tasks` 以磁盘文件 reconcile 索引。任务名同时写入工程文件的 `name` 字段与索引。
- **自动保存只走一条路**：`watch(projectStore.dirty)` → `taskStore.scheduleSave()`（防抖 900ms）→ `saveCurrent()`；任何会切走当前任务的操作（切换/新建/导入/重命名/删除、窗口 blur、`visibilityState === 'hidden'`、`onCloseRequested`）都必须先 `await taskStore.flush()`。不要绕过 `taskStore` 直接清 `projectStore.dirty`；改保存逻辑时保留 `flush()` 里等待在飞 `saving` 的循环，否则并发保存可能把旧快照后写覆盖。
- **关窗保底用 `onCloseRequested`**：`preventDefault()` 后 `await flush()` 再 `destroy()`；`core:window:allow-destroy` 不在默认权限里，已在 `capabilities/default.json` 显式加，别删。
- **切换/新建任务后** `taskStore.applyRevision++` 通知 `MapCanvas` 应用视口（`applyViewport` + `scheduleSync`），底图重建仍只由 `sourceStore.activeId` 触发。
- **顶栏工具按钮一律图标化、悬停用 shadcn `Tooltip` 显字**（不用原生 `title`）：点/线/面用 `CircleDot / Spline / Pentagon`（提示「画点/画线/画面」）；量测与几何工具一样平铺成两个分段直选按钮 `Ruler`（测距）/ `AreaChart`（测面积），再点当前项退出——**阶段 25 删除了量测主按钮右侧的 `⌄` 小下拉**（用户把它看成和叠加层折叠 `‹` 一样的「工具条收起」按钮，要求两个都干掉；测面积不能因此失联，所以改成直接可见的第二个图标）；叠加层 chips 按图源 id 映射 lucide 图标（边界 `Map`、道路 `Route`、海洋 `Waves`、水系 `Droplets`、中文标注 `Languages`、铁路 `TrainFront`，自定义叠加层回退 `Layers`）。**新增内置叠加层预设时记得在 `OverlayChips.vue` 的 `overlayIcons` 里补映射**，否则会显示通用 `Layers`。图标按钮尺寸在 `global.css` 无层区用 `.segmented-item`（30×28）/ `.overlay-chip`（28×28）覆盖；`TooltipProvider` 已在 `App.vue` 根部包好。
- **应用图标源文件是 `src-tauri/icons/icon-source.png`（1024×1024，另有同款 `icon.svg`）**：换图标时替换源图（或改 `make_icon.py` 后跑 `python src-tauri/icons/make_icon.py` 重新生成源图，需要 PIL + numpy），再执行 `npx tauri icon src-tauri/icons/icon-source.png` 重生成全套（ico/icns/png/Square*/android/ios）；exe 内嵌图标随 release 构建更新，改完图标必须重新 `npm run tauri build` 并覆盖安装才生效。注意：`build.rs` 已显式声明 `icons/icon.ico` 等图标的 `cargo:rerun-if-changed`——tauri-build 默认只监听 `tauri.conf.json` / `capabilities`，不补这一句的话只换 `icon.ico` 不会重编 `resource.lib`，exe 会继续嵌旧图标（且 Windows 标题栏/任务栏图标也取自 exe 图标资源）；若换图标后仍见旧图标，先清 `%LOCALAPPDATA%\Microsoft\Windows\Explorer\iconcache_*.db` 或用 `SHChangeNotify(SHCNE_ASSOCCHANGED)` + `ie4uinit.exe -show` 刷新资源管理器图标缓存。
- **数据以导入为主，另有内置专题数据层**：专题数据打包在 `src/data/builtin/*.geojson`（经 `scripts/build_builtin_heritage.py` 由 OSM Overpass 生成），由 `src/lib/builtin.ts` 的 `BUILTIN_DATASETS` 注册，入口在顶栏 `src/components/app/BuiltinMenu.vue`（叠加层图标右侧的 `Landmark` 图标按钮，菜单按 `group` 分组；阶段 37 前在侧栏头部的 `AddMenu.vue`，已删）。添加后就是带 `builtinId` / `attribution` 的普通 `MapLayer`（`v:` 栈键），与导入图层同栈、可调样式。**名称标注固定显示**：`MapCanvas.syncLayers` 对带 `builtinId` 的图层始终追加 `${base}-label` symbol 层（标签字段由 `src/lib/labels.ts` 的 `pickLabelProperty` 推断：`name / NAME / 名称 / title …` 优先，否则取高覆盖字符串字段），样式写死（`#292524` 文字 + 白色描边、随缩放 10.5→13.5px、点层四向 radial offset 避让、线沿走向/面放质心、碰撞自动隐藏重叠），**不要加用户可调的标注开关或样式项**（用户明确要求固定）；普通导入层仍看 `LayerStyle.showLabels`（默认 false）。中文由 MapLibre `localIdeographFontFamily` 本地绘制，不需要在线 glyph（`buildStyle` 里虽有 demotiles glyphs，失败时会自动回退本地绘制）。**任务/工程文件对内置层只写引用**：`taskStore.buildProjectPayload` 经 `stripBuiltinLayer` 把 `collection.features` 清空，打开任务时 `hydrateBuiltinLayers` 按 `builtinId` 回填（未知 id 保留图层并 warn）；因此内置层不得直接 append 用户要素——`layerStore.appendFeature` 遇到活动层带 `builtinId` 会自动新建「绘制图层」。新增内置数据集时：放数据文件 → 在 `builtin.ts` 的 `RAW` 与 `BUILTIN_DATASETS` 注册（`featureCount` 写实际数量，`builtin.spec.ts` 会校验）→ 需要重新打包；数据须有清晰开放许可并在 `attribution` 署名（当前「全国重点文物保护单位」为 OSM 已收录的 562 处，ODbL，非全量 5058 处）。修改任务保存/图层恢复逻辑时保留「内置层只存引用」这一不变量。
- **实时天气读数也已回滚（2026-12-25）**：阶段 20 的状态栏 Open-Meteo 天气（`get_weather` 命令、`commands/weather.rs`、`bridge/weather.ts`、`lib/weather.ts`、`StatusBar.vue` 的 `.weather-pill`、`WeatherNow` 类型、`weather.spec.ts`）已随云图一并移除——用户要求「清理干净」。天气属于「按需再议」：若要重新加回，先确认展示位置（底部状态栏已整体移除，可放画布角落或工具栏）；若标注数据来源须写 `Open-Meteo (CC BY 4.0)`；仍坚持只用 WGS84、免 key 的国外源。
- **工程文件 `.maploom.json` 内嵌要素、样式、视口**（内置专题层同样只存引用）。
- **量测用球面算法**，不用平面近似，并正确处理跨日界线经度归一化。前端实时计算在 `src/lib/measure.ts`（`computeMeasure`：分段/橡皮筋/总长/面积/周长/质心），必须与 `src-tauri/src/geom.rs` 的 Haversine 与经度带面积公式保持一致；改公式两边一起改并跑 `measure.spec.ts`。量测 label/徽标用 MapLibre DOM Marker（不依赖 glyphs），几何画在 `__measure` source 的 fill/casing/line/rubber/point 五层。
- **量测交互约定**：`toolStore.draft` 存点、`measureFinished` 标记完成（完成后保留在画布上，`Esc` 清除退出，`清除` 仅清结果留在当前模式，单击空白直接开始下一次）；拖拽节点需过 4px 移动阈值才算拖动（未移动点击面积起点 = 闭合）；`Backspace/Delete/右键/Ctrl+Z` 撤销上一点（完成后不撤）；双击完成用 320ms + 6px 去重防止二次 click 多加点；绘制/量测期间禁用 `doubleClickZoom`；输入框（任务重命名等）内的键盘事件不抢。进入量测模式不自动展开侧栏（`App.vue` 的 mode watch 跳过 `tool.isMeasure`）。
- **MapCanvas 的图层同步 / 草稿 / 量测同步不要用 `map.isStyleLoaded()` 当门**：MapLibre 在瓦片或 source 加载中也会让它返回 false，会静默跳过同步（曾导致新增图层不显示、完成后总长徽标不刷新）。统一用 map `load` 后置位的 `mapLoaded` 布尔值判断；`rebuildMap()` 开头重置为 false。

## 阶段 28：手绘 / 样式增强 / 禁旋转 / 双指手势 / 视野锁定（2026-12-25；参照磁吸已于阶段 30 移除）

- **手绘（Wacom 数位板 + 鼠标）**：顶栏几何工具首位新增「手绘」（`toolStore.mode === 'freehand'`）。按住笔/左键拖动画线，实时预览在 `__pen` source 的 `__pen-trail / __pen-start` 两层（阶段 30 已去掉参照磁吸的 `case / snap / dot` 三层）（始终置于所有图层之上，`bringDraftToFront` 包含 PEN 层）。**不做压感变宽**（压感字段忽略）；采样用原始 pointer + `getCoalescedEvents()` 按 1.2px 步进。松手 `stitchStroke` → `resolveClosure` → `layerStore.appendFeature`（当前活动层可编辑则并入，否则自动建「绘制图层」）。Ctrl+Z 撤销（阶段 31 起统一 `undoStack`：手绘落笔 / 橡皮擦擦除 / 一键清空共用；草稿存在时仍优先撤草稿点），Esc 取消/退出；手绘时按住空格 / 中键用自有 `pan` 临时平移（笔侧键在 WebView2 里收不到，阶段 29 实测；纯笔导航见阶段 29）。触屏手指在画布上默认不绘制、不落点。
- **自动闭合成面**：主规则是「首尾相交即闭合，闭合外多余的线尾自动裁掉」：笔尾离笔画前段 ≤80px 且 前缀+笔尾 ≤ 全长 1/3、回路 ≥30px、回路为简单多边形且面积 ≥16px² 时取最短有效回路；端点吸附首点（≤12px）只做兜底；命中后生成闭合 Polygon ring 并 toast「已自动闭合成面」。阈值常量集中在 `src/lib/handdraw.ts`，纯算法单测在 `handdraw.spec.ts`。
- **样式解析与渲染**：`src/lib/style.ts` 统一解析点/线/面样式（旧工程缺字段时回退 color/opacity/width；`geoTypeOf` 归一 Multi* 为 geometry-type；`dashArray` 实线/虚线/点线按线宽缩放；`CASING_EXTRA = 1.6` 外描边加宽）。`LayerStyle` 新增可选 `dash / casing / casingColor / fillColor / fillOpacity / strokeColor / strokeOpacity / strokeWidth / strokeDash / strokeCasing`；Rust `styles` 透传 JSON，不改 schema。MapCanvas 每类几何层加 `filter: ['==', ['geometry-type'], geo]`；面拆成 fill（无 outline）+ 可选 `-case` 白/深衬底线 + `-line` 边线；线同理；新绘制面默认「边线 100% + 填充 22%」。`StylePanel` 按图层实际存在的几何类型分「点样式 / 线样式 / 面样式」三组（`focusGroup` 依 `layerStore.lastAppendedKind` 定位；阶段 36 起组头互斥折叠，一次只展开一组，其余仅显示带预览小样的一行组头）；阶段 32 起组内默认只显示档位选项与实时预览（`style-preview` / `style-opt` / `style-icon-opt`），精确 px / 百分比滑块收进每组底部「更多」折叠，详见阶段 32。
- **彻底关闭旋转**：Map 选项 `maxPitch: 0`、`dragRotate: false`、`pitchWithRotate: false`、`touchZoomRotate: false`、`touchPitch: false`、`keyboard: false`；`NavigationControl({ showCompass: false })` 只留 +/−；`applyViewport` 与 `moveend` 强制 bearing/pitch = 0；右键菜单 `preventDefault`。**不要恢复罗盘或任何旋转/俯仰入口**。
- **自实现双指手势**（不用 MapLibre 自带触摸）：容器捕获阶段 `touchstart/touchmove/touchend/touchcancel` 拦截并 `preventDefault`，CSS `touch-action: none`。两指落下记 `d0`、中点与中点下地理点，`z = clamp(zoom0 + log2(d/d0))`，平移按锚点公式换算保持指下地理点不漂移；三指或中途抬指本轮作废（`awaitAllUp`），需两指全部离开才能开始下一轮；不旋转不倾斜。单指触控默认不触发任何地图操作；笔优先（笔按下/刚抬笔 350ms 内丢弃触控）。**硬件前提**：双指手势只响应 Windows 原生触摸输入（笔记本触控屏 / 触控数位屏）；纯笔数位板没有触控传感器（如本机 Wacom Intuos BT M / CTL-6100WL，`VID_056A&PID_0378`，HID 仅有笔与数字化器集合），物理上发不出双指触点，不能靠代码解决。已用系统级触摸注入（`InjectSyntheticPointerInput`）验证 Windows 触摸 → WebView2 → 手势链路可用。
- **图钉（视野锁定）**：画布右上角 `.map-controls` 控件列（缩放按钮下方，`top: 76px`）只有一个 29×29 图钉按钮（`toolStore.viewLocked`，锁定后禁止拖动/滚轮缩放/双击缩放/boxZoom，绘制、样式、量测、切底图、叠加层开关照常；不持久化，再点解锁；磁铁已于阶段 30 移除）。`applyInteractionState()` 统一控制 `dragPan/scrollZoom/boxZoom/doubleClickZoom`，改交互状态只走它。
- **参照磁吸已整套移除（阶段 30）**：用户实测「吸附功能好像没用」，已删除 `src/lib/snap.ts`、`snap.spec.ts`、`toolStore.refSnap`、`MapControls` 磁铁按钮、`MapCanvas` 的 `refIndex / getRefIndex / invalidateRefIndex / featureIntersectsView` 与 `__pen` 吸附高亮层；**不要加回或引用这些符号**。手绘只保留平滑 + RDP 抽稀与 `resolveClosure` 的端点自动闭合兜底（≤12px，非参照线磁吸）。
- **未检测数位板提示**：**不置灰按钮、不弹窗**（鼠标也能手绘）。`toolStore.penSeen` 懒检测——只有收到 `pointerType === 'pen'` 才置 true；进入手绘模式且 `!penSeen` 时在画布顶部手绘操作提示下方显示琥珀色 `.pen-hint` 横幅：「未检测到数位板，可用鼠标绘制」。纯鼠标用户同样可用（只是会看到这行提示），一旦笔上报过原生 pen 事件 `penSeen` 置位，本次会话不再显示。
- ~~**笔/手指检测（临时诊断面板）**~~ **已于阶段 31 整套移除**（用户要求清理）：`toolStore.pointerDebug / pointerInfo`、`MapCanvas` 的 `notePointer / noteWheel / renderDebugInfo / debugHistory`、文件菜单项与 `.pointer-debug` 浮层/CSS 全部删除，不要再恢复这些符号；`toolStore.penSeen` 与手绘顶部「未检测到数位板」提示仍保留。
- **全项目字号统一 14px（阶段 33）**：`global.css` 在 `@theme` 里把 Tailwind 的 `--text-xs / sm / base / lg / xl` 全部覆盖为 `0.875rem`（行高 1.45），所有自写 `font-size` 固定 `14px`；Toast（vue-sonner 默认 13px）也在 `global.css` 覆盖为 14px。**不要再写 `text-[10px]` / `text-xs` 当作小字使用**——字号一律 14px，层级只用字重 / 颜色 / 间距表达。
- **提示文本保持精简（阶段 33）**：Tooltip / 顶部操作条 / 量测卡提示 / toast / 对话框说明只保留「做什么 + 关键快捷键」，不复述实现细节或长解释（例：手绘提示「按住拖动绘制 · 首尾相接自动闭合 · Esc 退出」、橡皮擦提示「按住拖动擦除 · Ctrl+Z 撤销 · Esc 退出」、测距提示「单击起点 · Esc 退出」）。新增提示照此长度控制。
- **测试**：`src/__tests__/handdraw.spec.ts`、`style.spec.ts` 覆盖平滑抽稀/闭合裁剪/样式解析；`MapCanvas` 保持「改渲染字段就同步 `style.ts`」。

## 阶段 29：纯笔导航（2026-12-26）

- **实测结论（Wacom Intuos BT M / CTL-6100WL）**：笔是原生 `pen` 指针（手绘、轻点可用），但**侧键在 WebView2 里完全不可见**——Wacom 驱动把侧键配成 `Pan/Scroll` / `Right Click`，在页面里既没有 `button=2/4/5`、`buttons` 位变化，也没有 `wheel`、没有 `contextmenu`（诊断日志验证）。浏览器里「笔按住拖滚动网页」是 Chromium 原生手势，仅对可滚动页面生效，画布 `touch-action: none` 时不会触发且不产生 DOM 事件，不能复用。**不要**再基于笔侧键设计平移/缩放。
- **非手绘状态笔拖 = 平移地图**（浏览 / 点 / 线 / 面 / 量测都适用，类似浏览器笔拖滚动）：`MapCanvas.onPointerDown` 对 `pointerType === 'pen'` 全部 `preventDefault()` 由应用接管（不再走 MapLibre 自带鼠标拖拽/点击）；主键落下记 `penPanPending`，`pointermove` 超过 4px 才 `startPan(e)`（原有 pan，`map.panBy`），并 `suppressClickUntil = now + 350` 以免松手补点。图钉锁定时不平移。
- **笔轻点加点 / 量测**：未移动的轻点（`<6px`、`<380ms`）由 `handlePenUp` 判定：点/线/面/量测走 `firePenClick(e)` → `map.fire('click', { point: new Point, lngLat, originalEvent })`，由既有 `onMapClick` 加点/量测（与鼠标同一逻辑）；快速两下（330ms / 8px，`penLastClick`）补发 `map.fire('dblclick', …)`（带 `preventDefault()` 空函数）完成线/面/量测。浏览状态轻点只记 `lastPenTap`。
- **笔双击按住上下拖 = 连续缩放（Z1）**：上一击 `lastPenTap` 在 420ms / 24px 内且当前为 浏览 或 手绘、未锁定时，第二击 `pointerdown` 进入 `penZoom`：`z = zoom0 + (y0 − y) × 0.01`（上拖放大、下拖缩小），锚点公式保证双击处地理坐标不动；第二击若没拖（`moved=false`）则 `zoomByKey(1)` 放大一档（替代被拦掉的 MapLibre 双击缩放）。点/线/面/量测里不抢双击（用于完成绘制）。
- **键盘快捷键（Z3，可映射 Wacom ExpressKeys）**：`+` / `=` / `NumpadAdd` 放大 1 档、`-` / `_` / `NumpadSubtract` 缩小 1 档（`zoomByKey`，easeTo 180ms）、方向键平移 90px（`panByKey`，`ArrowUp` 向北、`ArrowLeft` 向西）、`H` 切换 手绘 ↔ 浏览。焦点在输入框 / 侧栏 / 弹窗（`aside,[role=dialog]`）时不抢；`viewLocked` 时缩放与方向键平移无效。手绘工具栏提示改为「手绘（数位板或鼠标，快捷键 H）」，手绘顶部提示加「双击并按住上下拖缩放」。
- **兼容 click / dblclick 拦截（必须保留）**：`pointerdown` 的 `preventDefault()` 不会阻止浏览器在笔结束后补发 `click`/`dblclick`，MapLibre 会因此对笔双击再放大一档（实测叠加 +1）或重复触发点击。处理：笔 `pointerdown` / `pointerup` / `pointercancel` 时置 `penCompatBlockUntil = now + 450~500ms`，容器捕获阶段 `blockPenCompatClick` 拦掉此窗口内的 `click` / `dblclick`（`stopPropagation + preventDefault`）；只影响笔，鼠标双击缩放与画线点击不变。`firePenClick` 内用 `suppressClickUntil` 0→`now+160` 包裹，防止自制 click 与兼容 click 重复加点。
- **笔的交互路径已与鼠标分开**：鼠标仍走 MapLibre 自带 dragPan / 点击（`onPointerDown` 鼠标分支只在手绘模式接管）；笔在非手绘模式的平移/双击缩放/轻点全部在 `MapCanvas` 自有 pointer 管线里（`tryStartPenPan` / `tryStartPenZoom` / `movePenZoom` / `firePenClick` / `firePenDblClick` / `handlePenUp` / `clearPenNav`），改交互时两侧都要同步。`clearPenNav()` 在模式切换、失焦、取消、重建地图时清理；`zoomByKey / panByKey` 与手势一样 `emit('interact')` 收敛底图卡。
- **真机验证（CDP 注入 `pointerType: 'pen'`）**：笔双击 = 精确 +1 档；双击上拖 80px = +0.8 档、下拖 40px = −0.4 档（锚点不动）；浏览/点模式笔拖平移（zoom 不变、不落点）；`=` / `-` 缩放、`ArrowUp`×3 中心向北、`H` 切手绘（顶部提示更新）；手绘笔拖落线；手绘中双击上拖 +0.64 不多出要素；画点模式笔轻点仅 1 个 Point；画线模式 A/B/C 轻点 + C 快速双击 → 3 点 LineString；图钉锁定后笔拖/笔双击/按键/鼠标拖/滚轮全部无效；解锁后鼠标拖 pan、鼠标滚轮 zoom、鼠标画点、鼠标手绘均正常。测试产生的图层与视口从 `backup-stage29` 恢复（用户当时的首尔视口、2 个叠加层、空图层）。

## 阶段 30：去掉参照磁吸（2026-12-26）

- 起因：用户反馈阶段 29 纯笔导航「基本正常」，但「吸附的功能好像没用，感觉没用就去掉算了」。
- 删除：`src/lib/snap.ts`（`SnapIndex` / `makeRefPath`）及 `src/__tests__/snap.spec.ts`；`handdraw.ts` 去掉 `SnapAttach` 与吸附段还原，`stitchStroke(samples)` 仅做 3 点平滑 + RDP(0.9px) + 去重（端点自动闭合 `resolveClosure` 的 `kind:'snap'` 兜底保留，属自动闭合成面，不是参照磁吸）。
- `toolStore.ts` 去掉 `refSnap / toggleRefSnap`；`MapControls.vue` 去掉磁铁按钮、toast 与 `Magnet` 图标，只留图钉；`MapCanvas.vue` 去掉 `refIndex / getRefIndex / invalidateRefIndex / featureIntersectsView`、`SNAP_ENTER / SNAP_LEAVE`、`ActiveStroke.snapped / snapOn / snapIndex`、`altKey` 吸附参数、`__pen-case / __pen-snap / __pen-dot` 三个预览层（`PEN_LAYER_ORDER` 只剩 `__pen-trail / __pen-start`）、`pen-ring-snap` 状态与手绘顶部「参照磁吸已开」提示；`global.css` 删除 `.pen-ring-snap` 并更新注释；`toolStore` 无 `refSnap` 持久化字段，无需数据迁移。
- 验证：`typecheck`、`vitest`（7 文件 50 passed，`handdraw.spec.ts` 13 项）、`npm run build`、`tauri build` 覆盖安装；真机确认右上角仅图钉一个按钮、手绘落线/自动闭合仍正常、无吸附残留。
- 文档：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。

## 阶段 31：橡皮擦 / 一键清空 / 统一撤销栈 / 移除临时诊断（2026-12-26）

- **橡皮擦按钮**：顶栏几何工具新增 `erase`，位置紧跟「手绘」右侧（`modes` 顺序 `手绘 / 橡皮擦 / 点 / 线 / 面`）；`toolStore.mode === 'erase'`，快捷键 `E` 切换、Esc / 再点按钮回 `pan`；App.vue 侧栏模式 watch 跳过 `erase`（不自动展开侧栏）。进入橡皮擦模式禁用 `dragPan / boxZoom`，空格 / 中键拖动仍可临时平移。
- **橡皮擦交互（按住拖动，轨迹触及即删除）**：不再用 `queryRenderedFeatures`（地图渲染瓦片滞后 + 点击要求极精确，用户反馈「点了 1000 多次都点不到」），改为 `MapCanvas` 内自算屏幕空间几何命中：会话开始时把全部可见非内置图层要素经 `map.project` 投影为 `EraseShape`（点 `points` / 线段 `segs` / 面 `polys` + 屏幕 `bbox`），缓存在 `eraseShapes`（`map.on('move')` / 切模式 / 松手时置空）。`pointerdown` 即 `startErase`：建立 `eraseSession`（pointerId、上一点画布坐标、count），对落点做零长度轨迹命中；`pointermove` 用 `getCoalescedEvents()` 沿上一点→当前点的**轨迹小段**逐段 `eraseAlong`，凡 `shapeHitBySegment` 与要素的最小距离 ≤ `ERASE_RADIUS = 10px`（`segsNear` 含线段相交 + 四端点距离；点在半径内；点落面内（环奇偶判定）也算命中）的要素**全部删除**（一次拖动可删多个），每个删除要素各压一条 `kind:'erase'` 撤销项；命中后立即 `refreshEraseSources`（仅对受影响图层 `setData(l.collection)` 即时反馈），完整图层重建交给 `layerStore.revision` 的防抖 `scheduleSync`。松手 `finishEraseSession` 一次性 toast「已擦除 N 个要素 / Ctrl+Z 撤销擦除」。橡皮擦模式下圆环 `.pen-ring-erase`（20px 直径、红色，与 ERASE_RADIUS 对应）跟随鼠标/笔显示命中范围。
- **一键清空当前图层**：橡皮擦提示条 `.erase-bar` 右侧「清空当前图层（n）」→ `clearActiveLayer()` → `layerStore.clearFeatures(l.id)`（保留图层与样式；内置专题层不可清空），整批压入 `kind:'clear'` 撤销项，toast 可 Ctrl+Z 整批恢复。
- **统一撤销栈**：原 `freehandUndo` 替换为 `undoStack: UndoEntry[]`（`UNDO_LIMIT = 100`），`kind: 'add' | 'erase' | 'clear'`；`Ctrl+Z` 在有草稿时先撤草稿点，否则草稿为空且非绘制/非落笔中时 `undoLast()` 逐条恢复（add → `removeFeature`、erase → `insertFeatureAt` 原索引放回、clear → `prependFeatures` 放回最前）。`layerStore` 新增 `removeFeatureAt / insertFeatureAt / clearFeatures / prependFeatures`（均 `revision++` + `markDirty`）。
- **移除临时诊断面板**：删除 `toolStore.pointerDebug / pointerInfo / togglePointerDebug / setPointerInfo`、文件菜单「笔/手指检测（临时）」项与 `Tablet` 菜单图标、`MapCanvas` 的 `debugSeen / debugHistory / debugLast / debugWheel / debugContextCount / notePointer / noteWheel / renderDebugInfo / pointerDebug` watch 与模板诊断浮层、`global.css` 的 `.pointer-debug*` 样式；保留 `toolStore.penSeen / markPenSeen` 与未检测数位板提示。
- **验证（CDP 真机注入，安装版）**：工具栏顺序 `手绘 / 橡皮擦 / 画点 / 画线 / 画面`；橡皮擦下鼠标按住从 (400,420) 拖到 (700,420) 划过测试折线将其删除、其余保留；点要素容差：距点 17px 点击不删、距点 8px 点击删除并 toast「已擦除 1 个要素」；一次拖动横穿两条竖线 → toast「已擦除 2 个要素」；Ctrl+Z 可恢复被擦除要素；橡皮擦圆环 `.pen-ring-erase` 正常跟随；测试数据已从 `.tools/backup-pre-stage31b` 恢复并重启正常安装版。
- 文档：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。

## 阶段 32：样式面板简化（档位 + 实时预览 + 「更多」折叠，2026-12-26）

- **起因**：用户贴出样式面板截图，认为「上个时代工程软件的设计思路」（每组 10 色块重复摆放、px / 百分比连续滑块与数值、外描边开关 + 描边色两步），要求方向「简洁、高效」——「并不是所有样式都需要那么精确」。
- **原则**：颜色保留完整 10 色板（面边线色也保留独立色板）；其余低决策价值维度全部改成有限档位；每组标题右侧放当前样式实时小样；低频精确调整折叠进每组底部「更多」。
- **`src/lib/style.ts`**：新增 `CASING_WHITE / CASING_DARK`、`CasingChoice = 'none' | 'light' | 'dark'`、`casingChoice(on, color)`（开关 + 颜色折叠为 无/白边/深边）；`StylePreset { label, value }` 与档位表 `LINE_WIDTH_PRESETS`（细1/标准2/粗3.5/特粗6）、`AREA_STROKE_PRESETS`（无0/细1/标准2/粗4）、`POINT_SIZE_PRESETS`（小1/中2/大4/特大7，写入 width）、`OPACITY_PRESETS`（不透明0.95/稍淡0.8/半透0.6/很淡0.4）、`FILL_PRESETS`（淡0.12/标准0.22/浓0.38/实0.6）；`presetIndex(presets, value, tol)` 取容差内最近档位，否则 -1（旧工程非标准值不高亮、不修改，点击档位才写入固定值）。**数据模型 / 持久化 / schema 完全不变**。
- **`StylePanel.vue` 重写**：去掉全部滑块与 Switch（移入「更多」）；点样式 = 颜色 + 大小 + 不透明度；线样式 = 颜色 + 粗细 + 线型（实/虚/点线样图标 `style-icon-opt`）+ 不透明度 + 描边（无/白边/深边）；面样式 = 填充色 + 浓度 + 分隔线 + 边线色 + 边线（无/细/标准/粗）+ 线型 + 描边（边线为「无」时隐藏线型/描边两行）。每组 `moreOpen`（`reactive`）底部「更多」展开原精确滑块（点/线 2 个，面 2 个：填充不透明度、边线宽）。标题右侧 `.style-preview` SVG 实时小样（点圆 / 线段含 casing 与 dash / 面填充+边线+外描边），预览宽度与虚线间距各自做了缩放函数 `previewWidth / previewAreaWidth / previewDash / previewPointR / iconDash`。`focusGroup / lastAppendedKind / toolGroup` 逻辑保持。
- **容差**：`TOL_WIDTH = 0.6`、`TOL_OPACITY = 0.08`、`TOL_FILL = 0.09`；档位按钮 `title` 显示真实 px / 百分比（悬停可见）。
- **`global.css`**：删除 `.style-seg* / .style-chip*`，新增 `.style-preview / .style-row / .style-row-label / .style-opts / .style-opt(-active) / .style-icon-opt(-active) / .style-more`，`.style-swatch` 改为 16px 圆形（选中双环），全部走主题语义变量（亮/暗自动适配）。
- **测试**：`src/__tests__/style.spec.ts` 增加 `style panel presets`（档位最近匹配 / 超容差 -1 / casingChoice 三态），全量 7 文件 52 passed；`npm run typecheck`、`npm run build`、`npm run tauri build` 通过。
- **真机验收（安装版，CDP）**：样式面板一屏放下线样式 + 面样式（无需滚动）；点线样式「粗」「虚线」「稍淡」「白边」→ 数据 `width 3.5 / dash dashed / opacity 0.8 / casing true`、预览变为粗虚线带白描边；「更多」展开出现 2 个滑块且显示 80% / 3.5 px；面样式「浓」「粗」「虚线」「深边」→ `fillOpacity 0.38 / strokeWidth 4 / strokeDash dashed / strokeCasing true / casingColor #1f2937`；边线「无」→ 行收起、`strokeWidth 0`；旧值 `fillOpacity 0.2` 高亮「标准」但未被改写（仍 0.2）。测试数据从 `.tools/backup-pre-stage32` 恢复（1 个 Polygon、原视口、原样式）并重启正常安装版。
- 文档：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。

## 阶段 33：全项目统一 14px 字号 + 提示文本精简（2026-12-27）

- **起因**：用户贴出文件菜单截图要求「项目字体都使用这个字号，提示文本全部都要精简，很多提示文本说得太多了」。菜单项是 Tailwind `text-sm` = 14px（截图为 125% 缩放），而此前界面大量使用 10 / 11 / 12 / 13px 小字与长句说明。
- **统一字号 14px**：`src/styles/global.css` 新增 `@theme` 块把 `--text-xs / --text-sm / --text-base / --text-lg / --text-xl` 全设为 `0.875rem`（`--text-*--line-height: 1.45`），覆盖 shadcn-vue / Tooltip / DialogTitle / Button 等所有 `text-xs / text-sm / text-lg` 工具类；自写规则（`.panel-tab / .canvas-corner-btn / .overlay-add-btn / .task-* / .topbar-file-btn / .layer-footer / .measure-pill* / .cursor-coord / .basemap-fab-kicker / .basemap-fab-name / .pen-hint / .erase-bar / .style-row-label / .style-opt / .style-more / .style-value`）全部改为 `font-size: 14px`；vue-sonner toast 增加 14px 覆盖。移除组件里残留的 `text-[10px] / text-[11px] / text-[13px]`。为容纳 14px：`style-row-label` 宽 48px、`style-opt` 高 28px、`style-icon-opt` 40×28、`panel-tab` 高 30px、`task-confirm-btn` / `task-new-btn` 高 28px、`topbar-file-btn` / `canvas-corner-btn` 高 32px、`overlay-add-btn` 高 30px（阶段 37 随 AddMenu 删除）、`task-inline-input` 高 26px、`layer` 百分比列宽 `w-10`；样式面板「不透明度」文案缩为「透明度」、「填充不透明度」缩为「填充浓度」，使四档选项单行放下。AddMenu 宽度 `w-72 → w-80`（阶段 37 删除 AddMenu，`w-80` 由 BuiltinMenu 沿用）。
- **提示文本精简**：
  - 工具栏 tooltip：手绘 `手绘（H）/ 退出手绘（H）`、橡皮擦 `橡皮擦（E）/ 退出橡皮擦（E）`、量测 `测距 / 退出测距`、`测面积 / 退出测面积`；图钉 `锁定视野 / 解锁视野`；底图控件 `切换底图：名称 / 底图控件`；叠加层 `点击叠加 / 点击取消`（去掉瓦片上限 z 行）；文件按钮 `文件与导出` 保留。
  - 画布提示：点模式 `单击放点 · Esc 退出`；橡皮擦条 `按住拖动擦除 · Ctrl+Z 撤销 · Esc 退出`；手绘条 `按住拖动绘制 · 首尾相接自动闭合 · Esc 退出`；数位板提示 `未检测到数位板，可用鼠标绘制`；加载中 `加载中…`。
  - 量测提示：起点 `单击起点 · Esc 退出`；线 `单击加点 · 双击/回车完成 · Esc 取消`；面 `依次单击围出区域 · 双击/回车闭合 · Esc 取消`；完成 `拖动节点微调 · 单击空白重新测量 · Esc 清除`。
  - Toast：自动闭合 `Ctrl+Z 撤销`；擦除 `Ctrl+Z 撤销`；清空 `已清空 N 个要素 / Ctrl+Z 撤销`；复制失败 `复制失败`；视野锁定 `地图不可拖动缩放` / 解锁 `地图可拖动缩放`；侧栏 `稍后自动保存`、任务删除确认 `删除？`。
  - 对话框/菜单：管理图源说明 `自定义图源保存在本机配置`；模板提示 `按模板顺序取瓦片，如 {z}/{x}/{y}`（修掉此前 `{'{z}/{x}/{y}'}` 被原样渲染出引号与大括号的旧 bug）；缓存说明 `瓦片缓存在本地，离线时可用`；顶栏内置专题菜单分组 `文物古迹`（按 `dataset.group` 渲染）；图层空态 `还没有图层 / 点顶栏叠加图标，或从文件菜单导入数据`；样式空态 `图层内还没有要素`；「更多」title `精确调整 / 收起`；边线「无」title `无`；侧栏按钮 `收起图层 / 展开图层`。
- **验证**：`npm run build`（含 vue-tsc）通过、`npm test` 7 文件 52 passed、`tauri build` 覆盖安装；CDP 安装版核对文件菜单项计算字号 14px、Tooltip 14px、样式面板与图层面板一屏无溢出、橡皮擦/量测/点模式提示与新文案一致、量测卡与 MapLibre DOM 标签可读；测试数据从 `.tools/backup-pre-stage33` 恢复并重启安装版。
- 文档：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。


## 阶段 34：侧栏改为右侧贴边叠加 + 控件让位（2026-12-27）

- **起因**：用户指出左侧图层/样式侧栏展开时画布被挤窄、地图向右跳动。讨论后定稿：①侧栏放右侧；②贴边覆盖在画布上（不做推挤布局）；③保持实色不透明（半透明只留给轻量只读浮层，如量测卡 `94% + blur(8px)`）；④「切绘制工具自动展开侧栏」改为仅在当前无活动图层时触发。
- **布局**：`App.vue` 移除 flex 行内的 `aside`，新增 `.canvas-pane`（`position: relative; flex: 1; min-width: 0; min-height: 0; overflow: hidden`）包住 `MapCanvas` + 侧栏 + 角落按钮 + `MapControls` + `BasemapFab`。侧栏 `.sidebar-dock` 绝对定位 `top:0; right:0; bottom:0`、宽 288px、`border-left`、`background: var(--card)`（实色）、`box-shadow: -10px 0 28px rgb(0 0 0 / 0.16)`，`<Transition name="sidebar">` 180ms `translateX(100%) → 0`。地图容器宽度全程 1200px（测试窗口），展开/收起 `.maplibregl-canvas` rect 不变、不触发 resize/重算。
- **控件让位**（`global.css`）：`.canvas-pane.sidebar-open` 时 `.maplibregl-ctrl-top-right { right: 288px }`（原 0）、`.map-controls { right: 298px }`（原 10px）、`.basemap-fab { right: 302px }`（原 14px，原 transition 增加 `right 0.18s ease`），与侧栏滑入同步；地图本身不位移。侧栏打开期间缩放、图钉、底图卡仍可操作。
- **「图层」入口**（阶段 35 已调整）：阶段 34 曾放画布右上角 `.canvas-corner-btn-dock`，用户反馈「放这里很奇怪」后移到顶栏最右 `.topbar-layers-btn`（展开时高亮，不再隐藏）；`.canvas-corner-btn-dock` 已删除；专注模式「退出专注」仍用左上角 `.canvas-corner-btn`。
- **自动展开**：`App.vue` 引入 `useLayerStore`，mode watch 条件增加 `&& !layers.active`；空白任务（无活动图层）按 `H` 自动展开并显示空态 `还没有图层`，已有活动图层（如「绘制图层」）按 `H` 不再弹出侧栏。
- **验证**：`npm run build`（vue-tsc）通过、`npm test` 7 文件 52 passed、`tauri build` 覆盖安装；安装版 CDP 核对：关闭/打开状态 `.maplibregl-canvas` rect 均为 `[0,44,1200,716]`；侧栏 `[912,44,288,716]`、背景 `rgb(255,255,255)` 实色、左侧阴影正常；缩放容器 x `1161→873`、图钉 `1161→873`、底图卡 `1074→786` 同步左移；右上「图层」按钮关闭时 `[1084,54,68,29]`、打开时隐藏；新建空白任务按 `H` 侧栏自动展开并显示「还没有图层」，有活动图层任务按 `H` 不展开；测试后从 `.tools/backup-pre-stage34` 恢复 `config.json` + `tasks/` 并重启正常安装版。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。


## 阶段 35：图层面板入口回顶栏 + 图层行紧凑化（拖动排序 / 折叠透明度，2026-12-27）

- **起因**（用户三条反馈）：①画布右上角缩放旁的「图层」按钮「很奇怪」；②图层上下移动为何不用拖动把手、透明度控件是否需要常驻；③三个图层肉眼难分辨、像好几个，只能靠可见性眼睛图标数图层。
- **入口移到顶栏最右**：`Toolbar.vue` 新增 `props.sidebarOpen` 与 `emit('toggle-sidebar')`，最右放 `.topbar-layers-btn`（`Layers` 图标 + 「图层」，14px/字重 500/高 32，展开态 `.topbar-layers-btn-active` 用 accent 背景，hover 出 Tooltip `收起图层 / 展开图层`）；`App.vue` 传 `:sidebar-open="sidebarOpen" @toggle-sidebar="sidebarOpen = !sidebarOpen"`，删除画布内 `.canvas-corner-btn-dock` 按钮与 CSS、移除 `Layers` 图标导入；`.canvas-corner-btn` 只剩专注模式左上角「退出专注」。
- **拖动排序替代上下箭头**：`LayersPanel.vue` 每行最左新增 `.layer-drag-handle`（`GripVertical`，`draggable="true"`，默认半透明、hover 加深，`cursor: grab`）；`dragstart` 记 `dragKey` 并用 `.layer-row` 作为拖拽影像；`.layer-group` 上 `dragover.prevent` 按指针位于行上半/下半算 `dropTarget { key, pos: 'before'|'after' }`，伪元素 `.layer-drop-before/after` 画 2px 主色插入线，拖动中源行 `.layer-dragging` 半透明；`drop` 用 `from < insert` 修正后调 `projectStore.moveStackTo(key, insert)`。`src/lib/stack.ts` 新增纯函数 `moveKeyTo(keys, key, toIndex)`（先删后插、钳制越界、原位返回原引用），`projectStore` 新增 `moveStackTo`（`dirty = true`）；删除 `ChevronUp / ChevronDown` 按钮（`moveStack` 保留备用）。`src/__tests__/stack.spec.ts` 4 个用例。
- **透明度折叠**：叠加层（raster）不再常驻滑块；行右侧显示 `.layer-opacity-chip`（百分比按钮，`tabular-nums`），点击整行或百分比按钮切换 `expandedRaster`（同时只展开一个，默认全部收起），展开后在该行下方显示 `.layer-opacity`（「透明度 + Slider + 百分比」，左缩进 46px 对齐名称）；矢量行点击仍选为活动图层并收起叠加层展开。矢量活动组 `.layer-group-active`（accent + 左竖条），叠加层展开组 `.layer-group-expanded`（muted 背景），滑块与行同一背景块成组。
- **视觉可数**：每层默认严格一行（列表 `gap-1`，32px 行高，含把手 / 眼睛 / 类型图标 / 名称 / 要素数或百分比），三个图层即三行；行操作仅悬停/选中浮出（缩放到图层、删除）。`layer-footer` 仍显示 `n 叠加层 · n 数据图层 · n 个要素`。
- **验证**：`npm run build`（vue-tsc）通过、`npm test` 8 文件 56 passed、`tauri build` 覆盖安装；CDP 核对：顶栏按钮 rect `[1118,6,70,32]`、14px，点击展开侧栏；三行文本 `道路网 100% / 地名与边界 100% / 绘制图层 2`，默认 `.layer-opacity` 0 个；点叠加层行展开 1 个滑块、再点百分比 chip 收起；原生鼠标拖拽「绘制图层」到首行前 → 顺序 `绘制图层 / 道路网 / 地名与边界`，再拖道路网到末行下半 → `绘制图层 / 地名与边界 / 道路网`；矢量活动组与叠加层展开组背景分别 accent / `rgb(245,245,245)`。测试后从 `.tools/backup-pre-stage35` 恢复 `config.json` + `tasks/` 并重启正常安装版。
- **文档**：四件套同步。

## 阶段 36：样式面板互斥折叠 + 分段控件视觉（2026-12-27）

- **起因**：用户贴出样式面板截图（线样式 + 面样式两组同时展开）：「这还是显得很乱，你有啥优化的想法」。诊断：①同时存线+面的图层两组全平铺，11 行控件等权重；②每个选项是独立灰块 + 黑色选中块，竖排 10 个黑块、按钮长短不齐；③线型/描边两组重复、面组双色板，重复感强。
- **互斥折叠（手风琴）**：`StylePanel.vue` 新增 `expandedGroup`（`ref<GroupKey | null>`），每组组头 `button.style-group-head` 整行可点（图标 + 保持名称 + 实时预览 `.style-preview` + `ChevronDown` 旋转箭头，`aria-expanded`），`toggleGroup` 点另一组自动收起前一组、再点当前组可全部折叠；默认展开 `defaultGroup()`（优先 `lastAppendedKind` / 当前工具对应组，否则第一组），`focusGroup` 展开目标组并 scrollIntoView，`watch(groups)` 在几何类型变化/组失效时回退默认组、`watch(layer.id)` 切图层重置。组内控件与「更多」包在 `<template v-if="expandedGroup === g.key">`。
- **分段控件**：`global.css` 中 `.style-opts` 改为整行浅灰圆角槽（`flex:1; gap:2px; padding:2px; border-radius:8px; background:var(--muted)`），`.style-opt` / `.style-icon-opt` 等分 `flex:1 1 0`、高 26px、透明底灰色文字，选中态 `.style-opt-active / .style-icon-opt-active` 改为 `background: var(--card)` 白底 + 深色字 + `0 0 0 0.5px rgb(0 0 0/.08), 0 1px 2px rgb(0 0 0/.14)` 微阴影（不再用黑底白字重块）；去掉 `flex-wrap`，实测 4 档宽 207px 槽内每格 49px、3 格 66px 均无溢出（「不透明」49/49）。新增 `.style-group-head`（hover 时预览边框加深）。
- **未改**：数据模型 / 档位值 / 「更多」精确滑块 / 10 色色板 / 属性数量全部保留；未把任何明面属性收进「更多」。
- **验证**：`npm run build`（含 vue-tsc）通过、`npm test` 8 文件 56 passed、`tauri build` 覆盖安装；安装版 CDP 核对：默认只展开 1 组（线样式）且 `.style-row` 4 行、面样式折叠为一行组头（带虚线预览），点面样式组头 → 线折叠/面展开 4 行且槽宽 207/207 无溢出、面样式「更多」展开 2 个滑块；点回线 → 面折叠/线展开；点「特粗」→ 激活态与组头预览（stroke-width 5.6）同步更新且仅 width 字段变化；再点组头全部折叠（0 行控件、两组均 aria-expanded=false）。测试数据从 `.tools/backup-pre-stage36` 恢复（config + tasks）并重启正常安装版。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 同步。


## 阶段 37：内置专题入口移到顶栏 + 删除侧栏「＋ 添加」（2026-12-27）

- **起因**：用户截图侧栏头部「＋ 添加 ▾」展开后列出叠加层（地名与边界 / 道路网 / 海洋注记 / 水系参考 / 中文地名标注 / 全球铁路网）并覆盖侧栏列表，问「这个添加的控件做在这里合适吗？它不是和图二（顶栏叠加层图标）有重叠吗？优化时注意全国重点文物保护单位等数据集」。诊断：叠加层开关在顶栏 `OverlayChips` 已有，菜单里再列一遍功能重复；导入本地数据在「文件 ▾ → 批量导入数据」也有；侧栏头 288px 宽放 320px 下拉还会向左盖住画布和图层列表。
- **改动**：删除 `src/components/map/AddMenu.vue` 与 `App.vue` 侧栏头的 `<AddMenu>`（侧栏头只剩 `图层 / 样式` tab + 收起 ✕）及 `.overlay-add-btn / .overlay-thumb` CSS；新增 `src/components/app/BuiltinMenu.vue` 放在 `Toolbar.vue` 的 `<OverlayChips />` 右侧（分隔线 + `.overlay-chip` 样式 `Landmark` 图标按钮，Tooltip「内置专题」，菜单打开时 Tooltip `:disabled`）。菜单按 `BUILTIN_DATASETS[].group` 分组（当前「文物古迹」），每项显示名称 / 描述 / `featureCount` / 勾选，点选调用 `layers.addBuiltin` / `layers.remove` 并 `project.markDirty()`，`@select` 里 `preventDefault` 保持菜单打开可连续操作；有任一内置层时按钮高亮 `overlay-chip-active`。导入本地数据统一只走「文件 ▾ → 导入本地数据」（原「批量导入数据」，`open` 过滤器不变）；图层空态改为 `还没有图层 / 点顶栏叠加图标，或从文件菜单导入数据`。
- **验证**：`npm run typecheck`、`npm test` 8 文件 56 passed、`npm run build`、`npx tauri build` 覆盖安装；安装版 CDP 核对顶栏按钮顺序 `… 6 个叠加层 chip [496..524] / 分隔线 / 内置专题 [539,8,28,28] / 图层 [1118,6,70,32]`；侧栏头只剩 `图层|样式|收起侧栏`（无「添加」按钮）；悬停出现 Tooltip「内置专题」，打开菜单后 Tooltip 消失；菜单显示「文物古迹 / 全国重点文物保护单位 / OSM 已收录 · 含批次与类别 / 562」；点选后图层列表新增「全国重点文物保护单位 562」、底部 `2 叠加层 · 2 数据图层 · 562 个要素`、按钮高亮、菜单勾选出现且保持打开；再点移除（`1 数据图层 · 0 个要素`、高亮消失）再点恢复；Esc 关闭菜单。测试数据从 `.tools/backup-pre-stage37` 恢复并重启正常安装版。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 与记忆日志 `2026-12-27.md` 同步。


## 阶段 38：面样式「内部没有填充」修复 + 小样/多几何渲染修正（2026-12-27）

- **起因**：用户反馈「面样式出错了。内部没有填充了」。排查：任务里保存的面样式有填充（青色、浓度约 38%），地图上画面实际正常；真正显空的是样式面板「面样式」组头右侧的 60×22 预览小样——直接按真实浓度画，`淡 12%` / `标准 25%` 在小框里几乎透明。另发现同一图层 kinds 同时含 `Polygon` 与 `MultiPolygon` 时，旧代码按 kind 各建一套填充/边线层，MapLibre 的 `geometry-type` 又把 Multi 归一到 Polygon，导致同一要素被叠画两遍、浓度翻倍。
- **改动**：
  - `src/lib/style.ts` 新增 `uniqueFamilies(kinds)`：同一几何大类（`geoTypeOf`）只保留第一个 kind，附带单测（`style.spec.ts` 新增 1 例）。
  - `MapCanvas.vue` 的 `syncLayers()` 改用 `uniqueFamilies(l.kinds)` 建填充/边线/点/标注层，每类只建一次。
  - `StylePanel.vue`：新增 `previewFill(f)`（`clamp(f * 1.4 + 0.18, 0.32, 0.8)`）只用于组头小样，让任何档位都看得出填充；`styleOf(g)` 改为在组内找第一个存在的样式键（避免 Multi* 组读不到样式回退默认）；`watch(layers.lastAppendedKind)` 在面板已展开时画完自动 `focusGroup` 切到对应分组。
- **验证**：`npm run typecheck`、`npm test` 8 文件 57 passed、`npm run build`、`npx tauri build` 覆盖安装；CDP 复测：面板展开时画面后自动切到面样式，地图水色填充正常，组头小样显示填充。测试数据从 `.tools/backup-pre-stage38` 恢复并重启正常安装版。
- **文档**：`AGENTS.md`、`architecture.md`、`.progress.md` 与记忆日志同步。


## 阶段 39：右键切橡皮擦 + 多绘制图层 / 重命名（2026-12-27）

- **右键切橡皮擦**：`toolStore` 新增 `DRAW_TOOLS = ['freehand','point','line','polygon']`、`eraseReturn` 状态与 `toggleEraseFromDraw()`（作画模式 → `erase` 并记住原画笔；`erase` → 回到 `eraseReturn`，没有则 `pan`）；`setMode` 会清空 `eraseReturn`，所以点顶栏 / 按 `E` / 按 `Esc` 进入或离开橡皮擦不带记忆。`MapCanvas.vue` 在 `pointerdown` 记录鼠标右键位置 `rightDown`（pointerType 仅 `mouse`），`pointerup` 时位移 ≤ `RIGHT_CLICK_SLOP = 4px` 才调用 `toggleEraseFromDraw`（右键拖动不触发），`pointercancel` / 窗口失焦清空；`onContextMenu` 在 `canRightClickErase || isMeasure` 时 `preventDefault`。提示文案：点「单击放点 · 右键切橡皮擦 · Esc 退出」、线/面「单击加点 · 双击/回车完成 · 右键切橡皮擦 · Esc 取消」、手绘「… · 右键切橡皮擦 · Esc 退出」；橡皮擦条从作画模式进入时带「右键返回画笔 · 按住拖动擦除 · Ctrl+Z 撤销 · Esc 退出」，手动进入时无首段。单测 `src/__tests__/toolStore.spec.ts` 4 例。
- **多绘制图层**：`layerStore` 新增 `nextDrawLayerName(layers)`（第一个「绘制图层」，之后「绘制图层 2 / 3 …」避开已有名）、`newDrawLayer()`（`addLayer` 空 FeatureCollection + `kinds: []`，置顶并设为活动层，`markDirty()`）；`appendFeature` 自动建层也改用 `nextDrawLayerName`。`rename()` 加 trim / 空名不写 / 同名跳过，并 `markDirty()` 触发自动保存。
- **界面**：`LayersPanel.vue` 顶部新增 `.layer-new-btn`「＋ 新建图层」虚线按钮（空态时同样可见）；矢量图层行双击名称或点行内铅笔（`Pencil` 图标，仅 vector）进入行内编辑 `.layer-name-input`（Enter 保存、Esc 取消、失焦保存、空名不保存）；新建 / 重命名都即时反映到列表与自动保存；`removeRow` 清理正在编辑的行；叠加层（参考瓦片）不可新建命名 / 不可改名。空态文案「点上方『新建图层』，或顶栏叠加图标」。
- **验证**：typecheck、9 文件 61 tests、build、`tauri build` 覆盖安装；安装版 CDP 核对：`H` 手绘右键单击 → 橡皮擦（条含「右键返回画笔」）→ 再右键回手绘；右键拖动 70px 不切换；画面模式右键 → 橡皮擦 → 再右键回画面；`E` 手动进入橡皮擦右键回浏览；点「新建图层」出现「绘制图层 2」并激活，画面后该层要素 1、底部 `2 叠加层 · 2 数据图层 · 1 个要素`；双击名进入输入框改名「水系笔记」Enter 保存、Esc 取消、铅笔进入清空后 Enter 空名不保存；任务自动保存文件含改名后的图层与要素。测试数据从 `.tools/backup-pre-stage39` 恢复并重启正常安装版。
- **文档**：四件套 + 记忆日志同步。


## 阶段 40：前端体检 + 样式面板「合并同类项」抽取（2026-12-27）

- **体检结论**：产物 JS 1.66 MB（gzip 约 468 KB，Maplibre GL 占大头）+ CSS 约 134 KB，Tauri 本地加载，加载负担不重；真正偏重的是源码：`MapCanvas.vue` 2320 行占 `.vue` 总行数近四成，`global.css` 1061 行，`StylePanel.vue` 样式控件模板（`.style-row / .style-opts / .style-swatch`）大量手写重复。清理 3 个无人引用的废弃 CSS 类（`.zoom-limit / .tool-btn / .tool-btn-active`）。
- **抽取公用样式控件**（`src/components/style/`，行为与 class 名不变）：`SegmentedRow.vue`（标签 + 分段槽，props `label / options / active / icon`，`icon` 时渲染 22×12 虚实图标，emit `select(index)`）、`SwatchPicker.vue`（标签 + 10 色色板，props `label / modelValue / palette?`，emit `update:modelValue`）、`SliderField.vue`（标签 + 值 + Slider，emit `update:modelValue(number)`）。`StylePanel.vue`（542 → 421 行 + 三控件合计 98 行）改为复用三者，并把点 / 线共用的颜色、粗细、透明度处理合并为 `setColor / setWidthPreset / setOpacityPreset / setWidth / setOpacity`，选项数组集中到 `POINT_SIZE_OPTS / LINE_WIDTH_OPTS / AREA_STROKE_OPTS / OPACITY_OPTS / FILL_OPTS / CASING_OPTS / DASH_OPTS`。
- **暂未拆、留作后续体检项**（按收益/风险排序）：① `MapCanvas.vue` 拆分——图层→MapLibre 样式同步（可纯函数化）、橡皮擦命中、量测、双指/笔手势各成模块；② 弹窗壳 `AppDialog`（TasksDialog / SourceManagerDialog 仅头部差异）；③ 顶栏两段图标工具循环共用 `ModeGroup`；④ 提示条 `MapHintBar`（手绘 / 橡皮擦 / 量测）。原则：出现 ≥2 处且行为一致才抽，每步 typecheck + 单测 + 真机回归。
- **验证**：`npm run typecheck`、9 文件 61 tests、`npm run build`、`npx tauri build` 覆盖安装；CDP 核对：样式面板默认展开线组、预览小样 1 个，线组 10 色板选中 `#2563eb`、点青色后选中变 `#0891b2`，互斥展开面组（20 个色块，选中填充 `#0891b2` / 边线 `#dc2626`），点「浓」后激活项 `浓 / 细 / 点线 / 无`，展开「更多」有 2 个滑块（`38% / 1 px`）。测试数据从 `.tools/backup-pre-stage40` 恢复并重启正常安装版。
- **文档**：`AGENTS.md`、`architecture.md`、`.progress.md` 与记忆日志同步。


## 阶段 41：修复图层拖动排序在 Windows 失效（Pointer Events 重写，2026-12-27）

- **问题**：用户反馈「图层顺序不能拖动」。复现：安装版里对把手拖动时 `dragstart` / `dragover` 会触发，但 `drop` 永远不到达、松手即取消。根因是 Windows 上 Tauri WebView2 默认 `dragDropEnabled: true` 会替换 WebView2 的拖放处理器（`node_modules/@tauri-apps/cli/config.schema.json` 原文：*Disabling it is required to use HTML5 drag and drop on the frontend on Windows since we replace the drag drop handler of WebView2*），HTML5 DnD 收不到 `drop`；且 HTML5 DnD 本身不兼容触控笔/触摸。
- **改动**（`src/components/map/LayersPanel.vue`）：删除 `draggable` / `dragstart` / `dragover` / `drop` 那套，改为 Pointer Events 自实现——把手 `pointerdown` 记 `DragState { key, pointerId, startX, startY, active, handle }` 并 `setPointerCapture`，`window` 上挂 `pointermove / pointerup / pointercancel / keydown`；位移 ≤ 4px 不算拖动，超过才置 `draggingKey`（源行 `.layer-dragging`）；`locateDrop(clientY)` 扫描 `listEl` 下带 `data-key` 的 `.layer-group`，按 `.layer-row` 上半/下半维护 `dropTarget { key, pos }`（继续用 `.layer-drop-before/after` 插入线）；松手走 `applyDrop(key, target)` → `project.moveStackTo`（`moveKeyTo` 先删后插），`Esc` / `pointercancel` 直接 `endDrag()` 放弃；把手加 `touch-action: none; user-select: none;` 与 `.layer-drag-handle-active`（抓取中光标 `grabbing`）。不改 `tauri.conf.json`（保留以后用 Tauri 文件拖入导入的可能）。
- **验证**：`npm run typecheck`、9 文件 61 tests、`npm run build`、`npm run tauri build` 覆盖安装；安装版 CDP（真实指针事件）：2px 微移不进入拖动；首行拖到第 3 行下半出现 `.layer-dragging` + `.layer-drop-after` 插入线，松手顺序变为 `绘制图层 2 / 道路网 / 绘制图层 3 / 地名与边界 / 绘制图层`；末行拖到首行上半后为 `绘制图层 / 绘制图层 2 / 道路网 / 绘制图层 3 / 地名与边界`；拖动中按 Esc 顺序不变且 `layer-dragging / layer-drop-*` 类清理干净；只点不拖顺序不变；自动保存 `task-*.json` 的 `stack` 与界面顺序一致。测试数据从 `.tools/backup-pre-stage41` 恢复并重启正常安装版。
- **顺手**：阶段 40 提交 `d0f2818` 已补推成功（本机 DNS 把 github.com 解析到不可达的 `20.247.166.64`，临时用 `.tools/gh_tunnel.py` 本地 CONNECT 隧道转 `140.82.112.4:443` 推送，未改系统 hosts）。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 与记忆日志同步。


## 阶段 42：中文地名标注只留地名文字（apistyle 去道路与 POI，2026-12-29）

- **问题**：用户问「中文地名标注除了地名还有道路线段，这两个必须一起吗？工具条已经有道路了，只想用中文地名，查一下源链接数据」。核查：源 `https://grc.io0.co/maps/vt?lyrs=h&x={x}&y={y}&z={z}`（Google 标注层镜像）一张瓦片里同时烤了道路线段、路名文字、POI 图标/名称、行政区/村镇/桥梁/山名、水系名，非透明像素约 36%，道路和地名不可用 URL 参数拆开。
- **解法**：Google 内部样式参数 `apistyle` 在 grc.io0.co 镜像上生效（用应用 UA 实测 z8–z19）。`s.t:3` 是道路几何、`s.t:2` 是 POI、`s.t:6` 是水系文字、`s.t:1` 是地名+路名文字（二者同组无法分开）、`s.e:l|p.v:off` 关该类标签。新模板：`https://grc.io0.co/maps/vt?lyrs=h&x={x}&y={y}&z={z}&apistyle=s.t%3A3%7Cp.v%3Aoff%2Cs.t%3A2%7Cp.v%3Aoff` → 去掉道路线段和 POI 图标/名称，保留中文地名、路名文字、水系名（对比样本：非透明像素 36% → 9%，与 Esri「地名与边界」英文「Wuxi」相比仍中文优先）。局限：路名文字（人民路/长街等）与地名同属标签组，apistyle 删不掉，只能去掉线条；若用户也不想要漂浮路名，需要换纯地名源（暂无免密钥且中文纯地名的候选：CARTO 现需 API Key、Esri 为英文）。
- **改动**：`src-tauri/src/config.rs`：新增 `GOOGLE_LABEL_TEMPLATE_V10`（旧模板）/ `GOOGLE_LABEL_TEMPLATE`（新模板），`PRESETS` 的 `google-label-zh` 改用新模板；`CONFIG_SCHEMA_VERSION` 10→11；`migrate()` 里仅对 `builtin && id == google-label-zh && template == 旧模板` 的项替换（改过模板的不动）；`load_or_init()` 在 `version_before < 11` 时删 `cache/tiles/google-label-zh`（旧缓存瓦片带道路）。单测新增 `chinese_label_preset_is_styled_without_roads_or_poi`、`migrate_v11_upgrades_builtin_chinese_label_template_only`。
- **验证**：`cargo test` 44 passed；`npm run typecheck`、9 文件 61 tests、`npm run tauri build` 覆盖安装；真机：备份数据（`.tools/backup-pre-stage42`）→ 启动后 `config.json` 自动变 schema 11、`google-label-zh` 模板带 apistyle、旧缓存目录清空；顶栏点「中文标注」chip 激活，应用重新拉取 24 张新瓦片（66 KB）并在地图上只显示地名文字、无道路线段；测试后恢复 config + tasks 备份并正常重启（重新迁移为 v11，任务栈 `['v:layer-1798472422628-0']` 未被测试污染）。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 与记忆日志同步。


## 阶段 43：水系参考只留水系（后端按色剔除行政边界与国名，2026-12-29）

- **问题**：用户反馈顶栏「水系参考」按钮叠出来的内容除了水系，还有颜色不一致的行政边界；随后补充「除了水系名字还标注了国别，也不想要」。核查 Esri `Esri_Hydro_Reference_Overlay/MapServer`：`singleFusedMapCache: true`、`capabilities: Map,TilesOnly`、仅 1 个融合图层（id 0），没有子图层或导出接口可以关掉某一类要素；`VectorTileServer` / `World_Hydro_Reference_Overlay` 在该路径均为 404。下载瓦片实测一张 PNG 里同时烤进三类内容：水系（河流线条、湖泊青色填充、水系名称，全属蓝青色系，蓝通道 > 红通道）、行政边界（淡紫灰 `199,178,199` / 深紫灰 `148,128,148`，R≈B>G）、国名/地区名（中性灰 `80,80,80`，R=G=B）；乌克兰区域截图里的 `UKRAINE` 字样确在叠加层瓦片内，不在底图（maps-for-free 底图瓦片无文字）。
- **解法**：在 Rust 瓦片管线下载成功、写缓存之前对 `esri-hydro-ref` 的 PNG 做颜色过滤（新模块 `src-tauri/src/hydro.rs`：`maybe_strip_non_water` → `strip_non_water_png`）。规则：`a > 0 && b <= r` 的像素置透明（覆盖 R≈B 的紫灰边界与 R=G=B 的灰国名）；蓝青色系水系像素 B−R 实测 > 20 成簇，全球多区域（中国 z4/z5/z8/z10、欧洲 z5/z6、美国 z8/z10）两类几乎完全分离。非 RGBA / 解码编码失败回退原图；仅该图源 id 生效。`Cargo.toml` 加 `png = "0.18"`（Cargo.lock 原有传递依赖，无需联网）。
- **缓存**：`CONFIG_SCHEMA_VERSION` 11→12；`load_or_init` 在 `version_before < 12` 时删 `cache/tiles/esri-hydro-ref`（旧缓存是未过滤原图），不影响其它源缓存。
- **验证**：`cargo test` 48 passed（新增 `hydro` 2 例色过滤单测、`v12_upgrade_clears_stale_hydro_reference_cache`、`hydro_reference_preset_matches_tile_filter_id`）；typecheck、前端 9 文件 61 tests、`tauri build` 覆盖安装。真机：启动后 schema 自动 11→12、旧缓存清空；顶栏开「水系参考」后缓存瓦片 124 个全部检查 `B<=R` 的残留像素为 0（288795 个不透明像素全为蓝青水系）；截图核对欧洲（原 `UKRAINE` 国名与紫灰边界消失，只剩蓝色河流与水系名）、东亚（黄河/长江/汉水水系名与青色湖泊保留）；底图自带的浅灰行政边界不属叠加层，保持原样。测试后从 `.tools/backup-pre-stage43` 配置 + `.tools/backup-pre-stage42` 任务文件重建恢复（stage43 备份时应用占用任务文件未拷到，已用 08:29 记录的视口 `26.411, 48.568 / z4.65`、底图全球地形、无叠加层重建）并正常重启，核对 schema 12、任务无测试叠加层。
- **文档**：`AGENTS.md`、`architecture.md`、`Readme.md`、`.progress.md` 与记忆日志同步。
