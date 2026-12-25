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
│   └── map/        # 地图相关组件（画布 / 图层 / 图源 / 样式）
├── stores/         # Pinia 状态（source / overlay / layer / project / tool / task）
├── bridge/         # Tauri invoke 桥接层，所有命令收口于此
├── lib/            # 工具函数（cn / 格式化 / stack 统一图层栈 / builtin 内置专题数据 / labels 标注字段推断）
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
- **叠加层预设必须是带 alpha 的透明瓦片**。`google-label-zh`「中文地名标注」用 `grc.io0.co/maps/vt?lyrs=h`（Google 标准纯标注，调色板 PNG 带 `tRNS`，默认中文、字号大于 Esri 英文层，z3–z19 可达）；与 `esri-boundaries` 定位互补、并存不替换。`openrailway-global`「全球铁路网」用 OpenRailwayMap 标准层 `https://a.tiles.openrailwaymap.org/standard/{z}/{x}/{y}.png`（透明调色板 PNG，512×512 按 `tile_size: 256` 渲染，z0–z19 可达，含线路/编号/站名）；按用户要求只收全球网，国内 `tile.renchang.me` 不纳入。高德 `style=8` 虽是中文大字且含国界，但 GCJ-02 偏移，接国内图源/坐标方案时再评估。
- **气象叠加层已于 2026-12-25 回滚**：阶段 20 曾接入三条 NASA GIBS 叠加层（`gibs-himawari-ir` 向日葵-9 红外、`gibs-viirs-truecolor` VIIRS 真彩、`gibs-imerg-precip` IMERG 降水）及动态 TTL，用户实测叠加到底图上效果不好，整套移除；三个 id 进 `config.rs` 的 `RETIRED_PRESETS_V10`，schema v10 迁移只删 `builtin` 项（同 id 的自定义项保留）。**数据源一律只用 WGS84（底图、导入数据、量测、内置文物层），不要再接高德/腾讯（GCJ-02）或百度（BD-09）**，否则会与底图全部错位；用户已明确只用国外源。
- **叠加层预设的顶栏短标签用 `short_name`**（边界 / 道路 / 海洋 / 水系 / 中文标注 / 铁路），空则回退 `name`；新增预设时补上 `short_name`（`Preset` 结构体与 `builtin_sources()` 里同步补），`migrate()` 对老配置只补空字段、不覆盖自定义值。
- **面板不展示 URL 模板正文**，仅保留悬停提示；图源信息靠名称与分组表达。
- **侧栏默认收起**（`sidebarOpen` 初值 false），画布优先；展开后只有一个头部 `sidebar-head`（`图层 | 样式` tab；图层 tab 下右侧是 `AddMenu`「＋ 添加」和收起 ✕），下面直接是图层/样式内容，**没有独立任务区、没有重复的面板标题、没有内层卡片边框**。画布左上角只有一个「图层」按钮（`.canvas-corner-btn`，展开时加 `.canvas-corner-btn-open` 高亮、再点收起；专注模式该位置是「退出专注」），进入绘制模式自动展开并定位到图层 tab。**用户要求合并原先的「任务」「图层」两个角落按钮**。顶栏分段组只放几何工具 `点 / 线 / 面`，不设「浏览」位——再点当前工具或 Esc 回 `pan`。
- **任务管理收进文件菜单（2026-12-25 阶段 25）**：顶栏不再放任务名按钮（`TaskSwitcher.vue` 已删除）——原因：滚动/缩放地图会触发 `dirty`/`saving`，任务按钮里的琥珀保存点出现/消失会让按钮宽度抖动，用户要求去掉。任务管理改为 `文件 ▾ → 管理任务` 打开的 `components/app/TasksDialog.vue`（替代原 `TaskSwitcher` 弹层：标题「任务 n 个」+ `＋ 新建`；每行点击切换、双击条目或铅笔图标就地重命名、垃圾桶图标在行内显示「删除此任务？ 取消 / 删除」确认；当前任务活动态高亮；重命名输入框内 Esc 只取消改名）。任务排序、自动保存、`flush` 逻辑不变。
- **比例尺沿用 MapLibre 原生直角样式**，不要在 `global.css` 覆盖圆角/阴影；`tauri.conf.json` 窗口默认 1200×760 且居中。
- **底图与叠加层入口分开**：底图是画布右下角 `BasemapFab`（手机地图 App 风格的圆角缩略图卡片：`getThumbnail` 取当前底图真实瓦片预览 + 「底图 / 底图名」角标，专注模式隐藏；**阶段 26 起默认展开，滚轮缩放或拖动地图时自动收成 40×40 的缩略图小控件（`.basemap-fab-collapsed`），阶段 27 起改为鼠标悬停（`mouseenter`）临时展开回完整卡片、移开（`mouseleave`）自动收起，展开态点击才唤出 `BasemapPicker`**（`expanded` 常驻展开 + `peek` 悬停临时展开，`isOpen = expanded || peek`；`collapse()` 同时清两者；无 hover 的触屏/键盘第一次点按只展开）——地图交互事件由 `MapCanvas` 的 `wheel`/`dragstart` 触发 `interact` 事件，`App.vue` 调 `fab.collapse()`）唤出的 `BasemapPicker` 底图选择器（标题只写「底图选择」、不显示预设数量徽标与底部说明行，卡片只显示名称、不显示 z 上限）；叠加层在顶栏是一排 `OverlayChips`（数据驱动自 `overlayCatalog`，短标签 `short_name || name`，激活态 `overlayStore.hasSource()`，常驻展开——**阶段 25 已删除右侧折叠 `‹` 按钮与 `OverlayMenu.vue`**，以后工具条变长再考虑折叠），在侧栏图层面板里统一走 `AddMenu.vue`（头部「＋ 添加 ▾」）：菜单分「叠加层 · 参考瓦片」（带缩略图、可连续勾多个）、「内置专题数据 · 矢量图层」（添加/移除内置专题层）与「导入本地数据」（GeoJSON / CSV）三段。`BuiltinMenu.vue` 已并入 `AddMenu` 并删除。两者都不常驻侧栏，画布优先。内置专题数据入栈的是 `v:` 矢量图层，不是 `r:` 瓦片叠加层，不要混进 `OverlayChips`。
- **顶栏结构（2026-12-25 阶段 25 定稿）**：从左到右只有 `文件 ▾`（幽灵按钮，占原任务按钮位）+ 几何工具分段（点/线/面）+ 量测分段（测距/测面积）+ `OverlayChips` 叠加层图标；**没有 `Maploom` 品牌文字**（`.topbar-brand` 已删，「这个文本标签没意义」）、**没有任务名按钮**、右侧不再单独放文件按钮。文件菜单项：管理任务 / 导入工程文件 / 另存工程副本 / 批量导入数据 / 导出 PNG / 导出 GeoJSON / 管理图源 / 专注模式 / 切换暗色。**顶栏不显示「保存中… / 未保存」文字和「n 图层 / n 要素」统计**（统计只在侧栏 `layer-footer`）。用户嫌原任务按钮在滚动缩放时因保存点出现/消失而抖动，故直接移除。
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
- **数据以导入为主，另有内置专题数据层**：专题数据打包在 `src/data/builtin/*.geojson`（经 `scripts/build_builtin_heritage.py` 由 OSM Overpass 生成），由 `src/lib/builtin.ts` 的 `BUILTIN_DATASETS` 注册，入口在侧栏头部的 `AddMenu.vue`（「＋ 添加 ▾」→ 内置专题数据）。添加后就是带 `builtinId` / `attribution` 的普通 `MapLayer`（`v:` 栈键），与导入图层同栈、可调样式。**名称标注固定显示**：`MapCanvas.syncLayers` 对带 `builtinId` 的图层始终追加 `${base}-label` symbol 层（标签字段由 `src/lib/labels.ts` 的 `pickLabelProperty` 推断：`name / NAME / 名称 / title …` 优先，否则取高覆盖字符串字段），样式写死（`#292524` 文字 + 白色描边、随缩放 10.5→13.5px、点层四向 radial offset 避让、线沿走向/面放质心、碰撞自动隐藏重叠），**不要加用户可调的标注开关或样式项**（用户明确要求固定）；普通导入层仍看 `LayerStyle.showLabels`（默认 false）。中文由 MapLibre `localIdeographFontFamily` 本地绘制，不需要在线 glyph（`buildStyle` 里虽有 demotiles glyphs，失败时会自动回退本地绘制）。**任务/工程文件对内置层只写引用**：`taskStore.buildProjectPayload` 经 `stripBuiltinLayer` 把 `collection.features` 清空，打开任务时 `hydrateBuiltinLayers` 按 `builtinId` 回填（未知 id 保留图层并 warn）；因此内置层不得直接 append 用户要素——`layerStore.appendFeature` 遇到活动层带 `builtinId` 会自动新建「绘制图层」。新增内置数据集时：放数据文件 → 在 `builtin.ts` 的 `RAW` 与 `BUILTIN_DATASETS` 注册（`featureCount` 写实际数量，`builtin.spec.ts` 会校验）→ 需要重新打包；数据须有清晰开放许可并在 `attribution` 署名（当前「全国重点文物保护单位」为 OSM 已收录的 562 处，ODbL，非全量 5058 处）。修改任务保存/图层恢复逻辑时保留「内置层只存引用」这一不变量。
- **实时天气读数也已回滚（2026-12-25）**：阶段 20 的状态栏 Open-Meteo 天气（`get_weather` 命令、`commands/weather.rs`、`bridge/weather.ts`、`lib/weather.ts`、`StatusBar.vue` 的 `.weather-pill`、`WeatherNow` 类型、`weather.spec.ts`）已随云图一并移除——用户要求「清理干净」。天气属于「按需再议」：若要重新加回，先确认展示位置（底部状态栏已整体移除，可放画布角落或工具栏）；若标注数据来源须写 `Open-Meteo (CC BY 4.0)`；仍坚持只用 WGS84、免 key 的国外源。
- **工程文件 `.maploom.json` 内嵌要素、样式、视口**（内置专题层同样只存引用）。
- **量测用球面算法**，不用平面近似，并正确处理跨日界线经度归一化。前端实时计算在 `src/lib/measure.ts`（`computeMeasure`：分段/橡皮筋/总长/面积/周长/质心），必须与 `src-tauri/src/geom.rs` 的 Haversine 与经度带面积公式保持一致；改公式两边一起改并跑 `measure.spec.ts`。量测 label/徽标用 MapLibre DOM Marker（不依赖 glyphs），几何画在 `__measure` source 的 fill/casing/line/rubber/point 五层。
- **量测交互约定**：`toolStore.draft` 存点、`measureFinished` 标记完成（完成后保留在画布上，`Esc` 清除退出，`清除` 仅清结果留在当前模式，单击空白直接开始下一次）；拖拽节点需过 4px 移动阈值才算拖动（未移动点击面积起点 = 闭合）；`Backspace/Delete/右键/Ctrl+Z` 撤销上一点（完成后不撤）；双击完成用 320ms + 6px 去重防止二次 click 多加点；绘制/量测期间禁用 `doubleClickZoom`；输入框（任务重命名等）内的键盘事件不抢。进入量测模式不自动展开侧栏（`App.vue` 的 mode watch 跳过 `tool.isMeasure`）。
- **MapCanvas 的图层同步 / 草稿 / 量测同步不要用 `map.isStyleLoaded()` 当门**：MapLibre 在瓦片或 source 加载中也会让它返回 false，会静默跳过同步（曾导致新增图层不显示、完成后总长徽标不刷新）。统一用 map `load` 后置位的 `mapLoaded` 布尔值判断；`rebuildMap()` 开头重置为 false。
