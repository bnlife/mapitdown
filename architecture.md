# Maploom — 架构地图

## 概览

Maploom 是桌面端地图制图工具：以在线栅格瓦片为底图，批量导入矢量数据，绘制历史地图 / 行政区划地图，并保存为工程文件、导出成果。基于 Tauri v2（Rust 后端 + Vue 3 前端）。

与老项目 mapitdown 的关系：**仅借鉴下载管线与球面量测的设计逻辑，代码全部重写**；老项目的内置数据源（NE / CHGIS / 地中海）与原生 JS 前端均不沿用。前端工程标准参照 talkie。

## 前端架构

```
src/
├── main.ts                  ← 入口：Vue app + Pinia + 全局错误捕获
├── App.vue                  ← 根组件：Toolbar + 侧栏（单头部 tab + 图层/样式内容）+ 画布 + 浮层（底部状态栏已移除）
├── components/
│   ├── app/
│   │   ├── Toolbar.vue      ← 顶栏：文件菜单（最左）/ 分段绘制模式（手绘、橡皮擦、点、线、面，橡皮擦紧挨手绘右侧）/ 分段量测 / 叠加层图标 chips
│   │   ├── TasksDialog.vue  ← 任务管理弹窗（文件 → 管理任务）：切换/新建/就地重命名/行内删除确认
│   │   ├── OverlayChips.vue ← 顶栏叠加层图标开关（chips，常驻展开，悬停 Tooltip 显字）
│   │   ├── BuiltinMenu.vue  ← 顶栏内置专题数据集入口（Landmark 图标 + 按 group 分组下拉，添加/移除内置专题层）
│   └── SourceManagerDialog.vue ← 自定义图源 / 缓存统计 / 清空缓存
│   ├── map/
│   │   ├── MapCanvas.vue    ← 核心：MapLibre 实例、tile:// 拦截、统一栈同步、名称标注 symbol 层、光标坐标提示、绘制与量测渲染/交互、手绘采样平滑抽稀与闭合、橡皮擦屏幕空间轨迹擦除与统一撤销栈、自实现双指手势、纯笔导航（笔拖平移/双击拖缩放/键盘）、测量卡
│   │   ├── LayersPanel.vue  ← 统一图层栈：瓦片叠加层 + 数据图层混合排序（无独立面板头，头部操作在 App.vue 侧栏头）
│   │   ├── BasemapFab.vue   ← 画布右下角底图切换控件（当前底图缩略图 + 底图名，点按打开 BasemapPicker）
│   │   ├── BasemapPicker.vue ← 底图缩略图控件唤出的网格卡片浮层（单选底图）
│   │   ├── MapControls.vue  ← 画布右上角控件列（缩放下方）：图钉视野锁定
│   │   └── StylePanel.vue   ← 活动图层样式：按几何类型分点/线/面三组，档位选项 + 实时预览 + 「更多」折叠精确滑块
│   ├── style/               ← 样式面板公用小控件（阶段 40 抽取）：SegmentedRow（分段槽 + 线型图标选项）、SwatchPicker（色板行）、SliderField（更多里的滑块行）
│   ├── ui/                  ← shadcn-vue 组件源码
│   └── (无 Toolstrip / SourcesPanel，图标条与图源面板已移除)
├── stores/
│   ├── sourceStore.ts       ← 图源目录（底图 + 叠加层）、当前底图、缓存统计
│   ├── overlayStore.ts      ← 已实例化的透明瓦片叠加层
│   ├── layerStore.ts        ← 图层集合、批量导入、内置专题层、样式、绘制追加、revision 标记
│   ├── projectStore.ts      ← 工程名 / 路径 / 视口 / 脏标记 / 统一图层栈
│   ├── taskStore.ts         ← 任务列表 / 当前任务 / 自动保存（防抖）/ flush / 新建 / 导入 / 重命名 / 删除
│   └── toolStore.ts         ← 工具模式（含 erase）、暗黑/专注模式、光标、量测文案、草稿坐标、视野锁定/笔检测
├── bridge/                  ← Tauri invoke 收口层
│   ├── tiles.ts             ← 图源与瓦片命令
│   ├── geom.ts              ← 量测命令
│   ├── imports.ts           ← 批量导入命令
│   ├── project.ts           ← 工程 / 导出命令
│   ├── tasks.ts             ← 任务命令
│   └── log.ts               ← 前端日志转发
├── lib/utils.ts             ← cn() + 距离/面积/字节/坐标格式化
├── lib/stack.ts             ← 统一图层栈纯函数（r:/v: 键、排序、reconcile）
├── lib/builtin.ts           ← 内置专题数据集注册、bbox、strip/hydrate（任务只存引用）
├── lib/labels.ts            ← 标注字段推断 pickLabelProperty（feature 属性 → 名称字段，找不到返回 null）
├── lib/style.ts             ← 样式解析/默认值：点/线/面样式、线型 dashArray、外描边加宽、geoTypeOf、defaultStyleForKind、样式面板档位（PRESETS / presetIndex / casingChoice）
├── lib/handdraw.ts          ← 手绘笔画：平滑/抽稀 stitchStroke、自动闭合裁剪 resolveClosure
├── data/builtin/            ← 内置专题 GeoJSON（heritage-cn-national.geojson：OSM 国保 562 点）
├── types/index.ts           ← 全局类型与默认样式/调色板
└── styles/global.css        ← Tailwind v4 @theme inline + 亮暗双主题 + 语义类
```

## 后端架构（Rust）

```
src-tauri/src/
├── main.rs                  ← 入口
├── lib.rs                   ← Builder、日志插件、AppState 初始化、命令注册
├── state.rs                 ← 共享状态：配置 Mutex、data_dir、瓦片管线
├── error.rs                 ← AppError 统一错误 + Serialize（供 Tauri 命令返回）
├── commands/                ← 薄控制器
│   ├── tiles.rs             ← 图源 CRUD / 视口 / get_tile / 缓存统计与清空
│   ├── geom.rs              ← 量测命令
│   ├── imports.rs           ← 批量导入 / 文本解析 / bbox 过滤
│   ├── project.rs           ← 工程读写 / 导出 / 日志转发
│   ├── tasks.rs             ← 任务命令：list / load / save / create / rename / delete / set_last
├── config.rs                ← 图源清单与视口持久化；缓存路径按图源分目录
├── tile.rs                  ← 瓦片下载管线（核心）
├── hydro.rs                 ← 水系参考瓦片后处理：按颜色剔除行政边界与国名，只留水系
├── geom.rs                  ← 球面量测算法
├── imports.rs               ← 批量导入解析（GeoJSON / CSV）
├── tasks.rs                 ← 任务存储（tasks/index.json + tasks/<id>.json、原子写、reconcile）
└── project.rs               ← 工程文件 schema（含 validate_project）与 PNG/GeoJSON 导出
```

## 关键链路

### 瓦片下载

```
MapLibre 请求 tile://{sourceId}/{z}/{x}/{y}
  → addProtocol('tile') 拦截，解析 sourceId + z/x/y
  → bridge/tiles.getTile(sourceId,z,x,y) → invoke('get_tile')
  → commands/tiles::get_tile 按 source_id 从目录取模板
  → tile::TilePipeline::fetch
      ① 查 cache/tiles/{source_id}/{z}/{x}/{y}.tile → 命中（非空文件）直接返回
      ② 同瓦片并发去重（避免缩放时打爆源站）
      ③ render_template 替换 {z}/{x}/{y} → reqwest 拉源站（12s 超时）
      ④ 成功后原子写缓存（`esri-hydro-ref` 水系参考先经 `hydro::maybe_strip_non_water` 按色剔除非水系像素）
      ⑤ 源站失败 → 回退旧缓存
      ⑥ 彻底失败 → 空 Vec（前端按空瓦片抛错）
  → 返回字节 → Uint8Array → { data: ArrayBuffer } 交给 MapLibre
```

**图源 id 必须写在协议 URL 里**：后端不再读「当前激活图源」，否则一个协议只能服务一个源，底图与叠加层无法并存。缓存路径早已按图源 id 分目录，所以下载管线本体一行不用动。

模板占位符顺序由 URL 自身决定：ArcGIS 常用 `{z}/{y}/{x}`，标准 XYZ 用 `{z}/{x}/{y}`，Google / Yandex 的 `&x={x}&y={y}&z={z}` 查询式同样直接可用，无需额外枚举。

## 底图与叠加层分层模型

底图和图层是两类东西，判据是**瓦片有没有 alpha 通道**（实测解像素，不靠服务名猜）：

| 角色 | 数量 | 瓦片 | 行为 |
|---|---|---|---|
| 底图 basemap | 唯一、互斥 | JPEG / 不透明 PNG | 锁在栈底，切换时上层全部保留 |
| 叠加层 overlay | 可多个 | PNG RGBA，约 90%+ 透明像素 | 进统一图层栈，可调显隐 / 透明度 / 顺序 |

内置 17 个预设（配置 schema v12）：11 个底图（地形 / 影像 / 街道 / 专题，按 `category` 分组，含「全球地形」maps-for-free relief）＋ 6 个叠加层（地名与边界、中文地名标注、道路网、海洋注记、水系参考、全球铁路网 OpenRailwayMap）。只有实测可达的源进预设；不达的（OSM 官方、CARTO、Google 直连等）不纳入。叠加层预设带 `short_name` 作顶栏 chip 短标签。按用户要求精简后不再提供「素底」类底图。阶段 20 加过的 3 条 NASA GIBS 气象叠加层因叠加到底图观感不佳已整套回滚（schema v10 移除）。阶段 42 起「中文地名标注」模板带 `apistyle`（关道路几何 + POI），只显示中文地名文字、不再画道路线段。阶段 43 起「水系参考」瓦片在下载后按颜色只保留蓝青色水系（河流/湖泊/水系名），去掉同张融合瓦片里的行政边界与国名。

### 底图 / 叠加层的入口语义

按「自媒体视频制图」场景重排后，两者不再共用面板：

| 对象 | 入口 | 交互 | 状态来源 |
|---|---|---|---|
| 底图 | 画布右下角 `BasemapFab`（当前底图缩略图卡片）→ `BasemapPicker` 网格卡片浮层（标题「底图选择」，无多余徽标/说明） | 单选，实色边框 + 角标高亮，点选即切换并收起 | `sourceStore.activeId` |
| 叠加层 | 顶栏 `OverlayChips` 一排快捷开关（常驻展开，折叠按钮已删）；**阶段 37 起只此一处入口，不再在菜单重复** | 点 chip 即切换单个叠加层 | `overlayStore.hasSource(sourceId)` |
| 内置专题 | 顶栏 `BuiltinMenu`（叠加层右侧 `Landmark` 图标下拉，按 `dataset.group` 分组） | 点数据集添加/移除内置专题矢量层；`@select` 里 `preventDefault` 保持菜单打开；按钮有内置层时高亮 | `layerStore.hasBuiltin(datasetId)` |

底图卡片缩略图由 `src/lib/thumbnail.ts` 取 z2 的 8 张真实瓦片拼成，走现有 `get_tile` 缓存，不新增数据源、不给 `TileSource` 加字段、不需要 schema 迁移；加载失败降级为分类图标占位。叠加层点一下就作为 `r:` 行进统一栈，与数据图层同面板排序/显隐/透明度/删除，闭环不跨面板。同一目录项最多一层（`addFromSource` 幂等）；切换底图时上层全部保留。

**统一图层栈** `projectStore.stack`：`r:<overlayId>` 与 `v:<layerId>` 混排，数组头部 = 渲染最上。MapCanvas 按 `bottomUp(stack)` 自下而上重建 MapLibre 的 source/layer：`r:` 建 `tile://<目录源id>/...` 的 raster source，`v:` 建 geojson source + fill/line/circle 层。这样「地名注记压在省界色块上」和「压在下面」都能做。

工程文件 v2（`maploom.project/2`）存 `basemap_id` + `overlays` + `stack`，组合随保存打开；后端 `project.rs` 对 v1（只有 `source_id` + `layers`）自动升级。配置 v12 通过 `schema_version` 按 id 补齐内置预设（v8 补 `openrailway-global`；v11 把仍为旧模板的内置 `google-label-zh` 换成 apistyle 模板并清掉 `cache/tiles/google-label-zh` 旧缓存；v12 清掉 `cache/tiles/esri-hydro-ref` 旧缓存，让水系参考瓦片走新的去边界过滤）、按版本移除淘汰的内置项（`RETIRED_PRESETS` 于 v6 起；`RETIRED_PRESETS_V10` 于 v10 起移除三条 GIBS 气象叠加层，只删 builtin），并把 `normalize()` 后的有效底图回写落盘；用户自定义项与改过模板的内置项一律不覆盖。

### 气象功能（阶段 20，2026-12-25 已整套回滚）

- **气象叠加层已回滚**：阶段 20 曾接入三条 NASA GIBS 气象图层（向日葵-9 红外、VIIRS 真彩、IMERG 降水）与配套动态缓存 TTL（`cache_ttl_secs`、`?v=floor(now/ttl)`、Rust `read_fresh/ttl_expired`、前端 15s 签名轮询）。用户实测叠加到底图效果不好，先回滚叠加层与 TTL（schema v10 移除三条预设）。
- **实时天气读数也已移除**：状态栏 Open-Meteo 天气（`get_weather` / `commands/weather.rs` / `bridge/weather.ts` / `lib/weather.ts` / `WeatherNow` / `.weather-pill` 样式 / `weather.spec.ts`）按用户「清理干净」要求一并删除；`reqwest` 仍被 `tile.rs` 使用，`/v1/forecast` 等外部调用不再存在。
- **底部状态栏移除与底图选择器精简（2026-12-25 阶段 22）**：`StatusBar.vue` 删除（`z / zN`、超限警告、量测文本、绘制顶点数全部不再显示），画布直抵窗口底边；`BasemapPicker` 标题只留「底图选择」，去掉「恰好选一」徽标、预设数与底部「缩略图取 z2… / 选中即切换并收起」说明行。
- **画布控件与光标坐标（2026-12-25 阶段 21）**：坐标改为 `MapCanvas` 内 `.cursor-coord` 跟随鼠标的纯数值提示（`formatCoord` 返回 `纬度, 经度`），量测与拖动地图时隐藏、贴边翻转；底图切换入口迁到画布右下角 `BasemapFab`（112×96 缩略图卡片，`getThumbnail` 取当前底图预览，专注模式隐藏），`MapLibre NavigationControl` 移到右上角，`Toaster` 改 `bottom-center`。
- **顶栏与侧栏控件重构（2026-12-25 阶段 24）**：画布左上角原「任务」「图层」两按钮合并为单个「图层」切换按钮（展开态高亮；再点收起）。侧栏删掉 `TasksPanel` 任务区和各面板自带的重复标题/内层卡片边框，只留单头部 `.sidebar-head`（`图层 | 样式` tab + 图层 tab 下的 `AddMenu`「＋ 添加 ▾」+ 收起 ✕），菜单里合并叠加层 / 专题数据 / 导入本地数据三个入口（`BuiltinMenu.vue` 已删除）；内容区 `LayersPanel` / `StylePanel` 直接铺满侧栏，`layer-footer` 是唯一显示「n 叠加层 · n 数据图层 · n 个要素」的地方，图层行操作按钮改为悬停/选中时浮在右侧不占位。任务管理移到顶栏 `TaskSwitcher.vue`：任务名按钮（附保存状态琥珀点）+ 下拉任务列表；顶栏左侧为品牌 + 分隔线 + 任务下拉，右侧只留幽灵样式 `文件 ▾`，移除保存文字与图层/要素统计，新建任务收进任务弹层。

- **顶栏精简（2026-12-25 阶段 25）**：删除 `Maploom` 品牌文字（`.topbar-brand`）与顶栏任务名按钮（`TaskSwitcher.vue`，滚动/缩放触发保存点时按钮宽度抖动），`文件 ▾` 移到顶栏最左原任务位，任务管理收进「文件 → 管理任务」的 `TasksDialog.vue`（行内删除确认）。删除两个「看起来像收起工具条」的按钮：量测右侧 `⌄` 下拉（改为 `测距 / 测面积` 两个分段直选图标）与叠加层右侧 `‹` 折叠（`OverlayMenu.vue` 删除，叠加层 chips 常驻展开）。

- **画布更简洁（2026-12-25 阶段 26）**：删除 MapLibre 自带的版权署名控件（`attributionControl: false`，去掉右下角 `Yandex ⓘ` 与 `margin-right: 136px` 让位样式）。`BasemapFab` 默认展开，`MapCanvas` 在 `wheel` / `dragstart` 时向 `App.vue` 发 `interact` 事件，`App.vue` 调 `fab.collapse()` 把卡片收成 40×40 的缩略图小控件（`.basemap-fab-collapsed`，隐藏角标和名字、只留缩略图）；点击小控件先展开回完整卡片，展开态点击才打开底图选择器。
- **底图小控件悬停展开（2026-12-25 阶段 27）**：`BasemapFab` 把「常驻展开」`expanded` 与「临时展开」`peek` 拆开，`isOpen = expanded || peek`；收起的 40×40 控件 `mouseenter` 置 `peek=true` 临时展开回 112×96 完整卡片，`mouseleave` 清回收起；展开态点击仍打开 `BasemapPicker`。无 hover 场景（触屏/键盘）第一次点按只展开。

### 任务与自动保存

一个任务就是一份自包含的工程快照，用户在「文件 → 管理任务」弹窗（`TasksDialog`）里切换继续（阶段 24 起不再放侧栏，阶段 25 起顶栏任务名按钮也移除，收进文件菜单）。

```
config.json（schema v12，图源目录 / 视口）
data_dir/tasks/
├── index.json                  ← maploom.tasks/1：last_task_id + TaskMeta[]（id,name,时间,basemap_id,layer_count,feature_count）
└── <task-id>.json              ← maploom.project/2 工程文件（视口、底图、叠加层、栈、数据图层与样式）
```

```
启动 → taskStore.init() → tasks.list(磁盘为准 reconcile)
  → 有 last_task_id 则 tasks.load，否则 create 一个「未命名地图」
  → 工程 payload 回填 source/overlay/layer/project stores → applyRevision++ → MapCanvas 应用视口
编辑 → projectStore.dirty = true → watch → scheduleSave() 防抖 900ms → saveCurrent()
  → tasks.save(id, 当前 payload) → projectStore.dirty = false（保存期间又脏则再存一轮）
切换/新建/导入/重命名/删除 / blur / 页面隐藏 / onCloseRequested
  → await taskStore.flush()：取消防抖定时器、等在飞 saving、仍脏立即存
  → 切换成功后 applyRevision++ → MapCanvas applyViewport + scheduleSync
```

- 写入临时文件再 `rename`，避免半截 JSON；`list_tasks` 以磁盘文件（含任务名/图层数）为准校正索引，手删文件不会让列表漂移。
- 删除当前任务：切到 `updated_at` 最近的其他任务；没有则新建空白任务。删除非当前任务不影响正在编辑的内容。
- 顶栏文件菜单的「导入工程文件」= 读 `.maploom.json` 后作为新任务落库，不再覆盖当前任务；「另存工程副本」仍可导出单文件。

### 批量导入

```
前端多选文件 → bridge/imports.importFiles(paths)
  → invoke('import_files') → imports::import_batch
  → 逐文件：读文本 → 按扩展名分派 GeoJSON / CSV
  → 规范成 FeatureCollection（补 id / properties）
  → summarize：几何类型、要素数、bbox（递归遍历嵌套坐标）
  → 返回 ImportResult[]（单文件失败不影响其余）
  → layerStore 逐个建图层 → revision++ → MapCanvas 同步 addSource/addLayer
```

### 绘制与量测

```
顶栏量测分段直接点选：测距 / 测面积（阶段 25 起不再有下拉 ▾），或点/线/面分段
  → MapCanvas 的 click 收集草稿坐标（双击/回车完成、Backspace/右键撤销、Esc 取消）
  → 普通绘制：draft GeoJSON 预览 → finishDraft → layerStore.appendFeature（或 geomBridge 算长度/面积写入顶部提示）
  → 量测：computeMeasure()（lib/measure.ts，与 geom.rs 公式一致）实时算分段/总长/面积/周长/质心
       → 几何写 __measure source（fill / casing / line / rubber / point 五层）
       → 分段/总长/面积/光标提示用 DOM Marker
       → 底部测量卡：进行中「撤销/完成/×」；完成后保留结果「复制/清除」，可拖动节点微调
  → 切换/完成/清除时 syncDraft() 重绘（以 mapLoaded 为门，不用 isStyleLoaded）
```

`measureFinished`、`draft` 在 `toolStore`；量测不写入工程，不触发任务保存。

### 手绘、双指手势与视野控制（阶段 28）

```
顶栏「手绘」→ toolStore.mode = 'freehand'
  pointerdown(pen/mouse) → ActiveStroke（pointerId / samples）
    每点：getCoalescedEvents() 按 1.2px 步进 → 预览写 __pen source（trail / start），rAF 合批
  空格 / 笔侧键 / 中键 + 拖动 → 自有 pan（map.panBy），不走 MapLibre dragPan
  pointerup → stitchStroke(samples)：3 点加权平滑 + RDP(0.9px) → dedupeXY(0.05)
    → resolveClosure：首尾相交自动闭合（裁掉闭合外多余线尾）/ 端点吸附（≤12px）/ 开放 / 丢弃
    → map.unproject → LineString 或闭合 Polygon → layerStore.appendFeature → undoStack 压栈（kind:'add'）
  Ctrl+Z → 有草稿撤点，否则 undoLast()（统一撤销 add / erase / clear）
  Esc → cancelStroke / 退出；toast 反馈「已自动闭合成面」

双指手势（touch 事件在容器捕获阶段拦截，MapLibre 自带触摸全关）：
  touchstart 两指 → 记 d0、中点、中点下地理点 MercatorCoordinate、zoom0
  touchmove → rAF 合并：zoom = clamp(zoom0 + log2(d/d0))，按锚点公式算 center → map.jumpTo({bearing:0,pitch:0})
  三指 / 中途抬指 → 本轮作废（awaitAllUp），两指全离才开启下一轮；单指触控不做任何地图操作
```

- **双指手势的硬件前提**：只响应 `pointerType === 'touch'` 的指针（Windows 触摸屏 / 触控数位屏）。纯笔数位板（如 Wacom Intuos / Intuos BT 系列）没有触控传感器，双指手势在它上面物理上不可用；需要双指时用笔记本触控屏或触控数位屏，纯笔导航见下节「纯笔导航（阶段 29）」。
- **无旋转 / 无俯仰不变量**：`maxPitch: 0`、`dragRotate / pitchWithRotate / touchZoomRotate / touchPitch / keyboard` 全关，罗盘不渲染，`applyViewport` 与 `moveend` 强制 `bearing = pitch = 0`。
- **视野锁定**：`toolStore.viewLocked` 只改 `applyInteractionState()`（dragPan / scrollZoom / boxZoom / doubleClickZoom），绘制/样式/量测/底图/叠加层不受影响。
- **参照磁吸已于阶段 30 整套移除**：不再有 `SnapIndex` / `refSnap` / 磁铁按钮；手绘只保留平滑 + RDP 抽稀与 `resolveClosure` 的端点自动闭合兜底。
- **样式渲染映射**：`src/lib/style.ts` 解析 → `MapCanvas.syncLayers` 生成每个 kind 的 fill/circle 层 + 可选 `-case`（白/深衬底外描边）+ 线层（dash 按线宽缩放），面同时有 fill 与 line 两类层，靠 `filter: ['==', ['geometry-type'], geo]` 分区。

### 纯笔导航（阶段 29）

实测 Wacom Intuos BT M 的侧键（Pan/Scroll、Right Click）在 WebView2 中不产生任何 pointer 按键或 wheel 事件；浏览器里「笔拖滚动网页」是 Chromium 原生手势，被画布 `touch-action: none` 禁用且不产生 DOM 事件。因此应用内自实现纯笔导航：

```
pointerdown(pen) → 全部 preventDefault 自行接管（不走 MapLibre 自带鼠标拖拽/点击）
  1) 双击检测：lastPenTap（上一击 pointerup 时记录，窗口 420ms / 24px）
     且当前为 浏览(pan) 或 手绘(freehand)、未锁定 → 进入 penZoom（第二击）
        pointermove → z = zoom0 + (y0 - y) * 0.01（上拖放大/下拖缩小），
                      锚点公式保持双击处地理坐标不动，jumpTo(bearing:0, pitch:0)
        pointerup   → 若第二击没拖动（moved=false）按双击放大 1 档（zoomByKey(1)）
  2) 手绘模式：空格按住 / 中键 → startPan；否则 startStroke（原有手绘管线）
  3) 非手绘（浏览 / 点 / 线 / 面 / 量测）：
        pointerdown → penPanPending；pointermove 超过 4px → startPan（笔拖平移地图）
        未移动的轻点（pointerup，<6px、<380ms）：
           点/线/面/量测 → firePenClick()：map.fire('click', {point, lngLat, originalEvent})
                          快速两下（330ms / 8px）再 firePenDblClick() → 完成线/面/量测
           浏览 → 只记 lastPenTap（供双击缩放）
  兼容 click/dblclick：pointerdown preventDefault 不会阻止它们，MapLibre 仍会因笔双击触发
    doubleClickZoom；笔 down/up 后设 penCompatBlockUntil(+450~500ms)，容器捕获阶段
    blockPenCompatClick 拦掉 click/dblclick（只影响笔，鼠标不受影响）

键盘（Z3，可映射 Wacom ExpressKeys；焦点在输入框/侧栏/弹窗不抢）：
  + / = / NumpadAdd → zoomByKey(+1)；- / _ / NumpadSubtract → zoomByKey(-1)
  ArrowUp/Down/Left/Right → panByKey(±90px)；H → 切换 手绘 ↔ 浏览
  viewLocked（图钉）时缩放与方向键平移无效；zoomByKey / panByKey 也统一 emit('interact')
```

- 笔在画布上的全部输入走自有 pointer 管线，**不要**再让 MapLibre 的 mousedown dragPan / click / dblclick 处理笔；`firePenClick` 合成的 click 由 `onMapClick` 消费（与鼠标共用加点/量测逻辑）。
- 笔双击缩放只在浏览 / 手绘启用（点/线/面/量测里双击用于完成绘制）；`penLastClick` 仅服务于笔的双击完成。


### 橡皮擦 / 一键清空 / 统一撤销栈（阶段 31）

```
顶栏「橡皮擦」（紧跟手绘右侧，toolStore.mode='erase'，快捷键 E 切换；Esc / 再点回 pan）
  applyInteractionState：dragPan / boxZoom 禁用；空格 / 中键拖动仍走自有 pan
  光标：.erase-cursor（crosshair）+ .pen-ring-erase 红色圆环（直径 20px = 2 × ERASE_RADIUS）
  pointerdown(鼠标/笔) → startErase：
      建 eraseSession { pointerId, lastX, lastY, count }（画布 CSS px）
      eraseShapes = buildEraseShapes()：全部可见非内置要素经 map.project → EraseShape
        { points[], segs[[a,b]], polys[[rings]], bbox }（屏幕缓存，map move / 切模式 / 松手失效）
      eraseAlong(x0,y0,x0,y0) 处理落点
  pointermove → 取 getCoalescedEvents() 逐事件：eraseAlong(lastX,lastY → x,y) 后更新 last
      shapeHitBySegment：bbox 粗筛 → 点距轨迹段 ≤10px / 线段与轨迹段距离 ≤10px
        （segsNear：相交 + 四端点到对方线段）/ 轨迹端点落在面内（环奇偶）
      命中要素全部删除：layerStore.removeFeatureAt + pushUndo(kind:'erase', 原索引)
        → eraseShapes 去掉命中项 → refreshEraseSources(受影响图层 setData(l.collection) 即时刷新)
        完整图层重建由 layerStore.revision → scheduleSync（40ms 防抖）收尾
  pointerup → finishEraseSession：count>0 时 toast「已擦除 N 个要素 / Ctrl+Z 撤销擦除」
  提示条 .erase-bar：「清空当前图层（n）」→ clearActiveLayer：
      layerStore.clearFeatures（保留图层与样式，内置层拒清）→ pushUndo(kind:'clear')

统一撤销栈 undoStack（上限 100）：
  kind:'add'   → layerStore.removeFeature(按对象身份)
  kind:'erase' → layerStore.insertFeatureAt(原索引)
  kind:'clear' → layerStore.prependFeatures(整批放回最前)
  Ctrl+Z：有草稿先撤草稿点；否则 !isDrawing && !stroke 时 undoLast()
```

- **命中不依赖 `queryRenderedFeatures`**：地图瓦片更新滞后且点击要求极精确，改为屏幕空间自算；`ERASE_RADIUS` 与 `.pen-ring-erase` 直径成对修改，拖动时只更新受影响 source，不在每帧重建图层。
- **移除临时诊断面板（阶段 31）**：`pointerDebug / pointerInfo`、`notePointer / noteWheel / renderDebugInfo / debugHistory`、文件菜单项与 `.pointer-debug` 浮层/CSS 已删，不要再加回；`penSeen` 保留用于手绘「未检测到数位板」提示。

### 样式面板：档位 + 预览 + 「更多」（阶段 32）

```
StylePanel.vue（按 layer.kinds 分 点 / 线 / 面 三组）
  标题行：组图标 + 组名 | .style-preview 实时 SVG 小样（点圆 / 线含 casing+dash / 面填充+边线+外描边）
  点样式：颜色 10 色板 · 大小（POINT_SIZE_PRESETS 小/中/大/特大）· 不透明度（OPACITY_PRESETS 4 档）
  线样式：颜色 · 粗细（LINE_WIDTH_PRESETS 细/标准/粗/特粗）· 线型（3 个线样图标）· 不透明度 4 档 · 描边（无/白边/深边）
  面样式：填充色 · 浓度（FILL_PRESETS 淡/标准/浓/实）· 边线色 · 边线（AREA_STROKE_PRESETS 无/细/标准/粗）
          · 线型 · 描边（边线=无 时隐藏后两行，预览同步去边线）
  「更多」折叠（moreOpen）：原精确滑块（点/线：不透明度 + 点径/线宽；面：填充不透明度 + 边线宽）+ 真实数值
  档位写入固定值到原 LayerStyle 字段（数据模型不变）；presetIndex 容差内最近匹配才高亮，非标准旧值不高亮也不改
  实时预览：MapCanvas 渲染逻辑的缩略版（casing 加宽 + dashArray 按预览线宽缩放），全部用当前解析后样式 computed
```

- **样式数据不变**：`LayerStyle` / Rust `styles` 透传 / schema 均未改；档位只是 UI 写入固定值（细1 / 标准2 / 粗3.5 / 特粗6，点 1/2/4/7，不透明 0.95/0.8/0.6/0.4，填充 0.12/0.22/0.38/0.6，面边线 0/1/2/4）。
- **容差**：`TOL_WIDTH = 0.6`、`TOL_OPACITY = 0.08`、`TOL_FILL = 0.09`；`presetIndex` 返回 -1 时该行无高亮，点档位才改写。
- **描边三态**：`casingChoice(on, color)` → `none / light / dark`；`CASING_WHITE = #ffffff`、`CASING_DARK = #1f2937`，替代原 Switch + 描边色两行。
- **不要退回**：面板里不要再塞回默认常驻的 px / 百分比滑块或文字 Switch；精确调整只能放在「更多」折叠里，预览与档位用 `global.css` 的 `.style-*` 语义变量样式。
- **阶段 36 起**：三组互斥折叠（一次只展开一组，其余组头带预览小样）；选项行是分段槽（浅灰槽 + 选中白底微阴影），不要改回独立灰块 + 黑底白字。

### 内置专题数据层

```
顶栏内置专题图标（`BuiltinMenu.vue`，叠加层图标右侧）→ 下拉里的数据集
  → 点选数据集 → layerStore.addBuiltin(meta)（幂等：已有同 builtinId 层则选中）
  → loadBuiltin(id) 解析打包的 GeoJSON（import raw from '*.geojson?raw'，会话内缓存）
  → addLayer({ builtinId, attribution, color, collection, kinds:['Point'], bbox }) → 压入统一栈顶
  → 自动保存：taskStore.buildProjectPayload → stripBuiltinLayer 清空该层 features（只留引用+样式）
  → 下次打开任务：hydrateBuiltinLayers 按 builtinId 从打包数据回填 collection / bbox / attribution
  → 内置层激活时绘制：appendFeature 检测到 builtinId → 自动新建「绘制图层」并置顶
```

数据由 `scripts/build_builtin_heritage.py` 从 Overpass（OSM，ODbL）生成：筛选中国范围内 `protection_title` 含全国重点或 `ref:heritage:CN` 合规的点，输出名称/英文名/类别/批次/年份/编号/世界遗产标记/wikidata/osm/source。当前为部分覆盖（562 / 5058），数据集可替换。

名称标注（固定样式，无用户开关）：`MapCanvas.syncLayers` 在每类几何层后追加 `usr-<layerId>-<kind>-label` symbol 层（`labelLayerSpec`），字段由 `pickLabelProperty` 推断（`name` 等常见字段优先，否则高覆盖字符串字段）。点层用 `text-variable-anchor` + `text-radial-offset: 0.75` 绕开圆点，线层 `symbol-placement: line`，面层置于质心；`text-size` 随 zoom 10.5→13.5，`#292524` 字 + 白色 halo，`text-allow-overlap: false` 由 MapLibre 做碰撞避让。带 `builtinId` 的图层始终显示标注，普通导入层仅在 `LayerStyle.showLabels` 为 true 时显示（默认 false）。中文由 `localIdeographFontFamily` 本地字形绘制，离线也能显示。

## 关键设计判断

1. **图源目录 = 内置预设 + 用户自定义 URL 模板**，不内置任何密钥；预设只收实测可达的源，按 `kind`/`category` 分组；坐标偏移（GCJ-02 等）暂不处理，后期接入国内图源时再解决。
2. **缓存按图源 id 分目录**，切换图源不串味（老项目缓存路径不含图源，是已知缺陷）。
3. **量测用球面算法**：Haversine 距离、经度带积分算多边形面积、球带面积算 bbox；经度差归一化到 [-180,180] 支持跨日界线。
4. **工程文件自包含**：`.maploom.json` 内含视口、底图 id、叠加层组合、统一栈顺序、图层数据与样式，不依赖外部数据目录；唯一例外是内置专题层——文件里只存 `builtinId` 引用与样式，要素由应用内打包数据回填（保持任务文件轻量、数据可随应用升级）。
5. **bridge 收口** 所有 invoke，组件与 store 不直接调用 Tauri API。
6. **CSP** 允许 `https:` 连接与 `blob:` worker，保证 MapLibre 与瓦片链路可用。
7. **任务自动保存**：编辑后 900ms 防抖落盘 `tasks/<id>.json`；切任务、关窗、失焦前必须 `flush()`（`onCloseRequested` 里先 flush 再 `destroy()`，capability 需显式 `core:window:allow-destroy`）。任务列表以磁盘文件为准 reconcile 索引。

## 目录与数据约定

- 配置：`app_data_dir/config.json`
- 瓦片缓存：`app_data_dir/cache/tiles/{source_id}/{z}/{x}/{y}.tile`
- 任务索引：`app_data_dir/tasks/index.json`（`maploom.tasks/1`）
- 任务数据：`app_data_dir/tasks/<task-id>.json`（`maploom.project/2`）
- 工程文件：用户自选路径，扩展名 `.maploom.json`
- 内置专题数据：`src/data/builtin/*.geojson`（随前端打包；由 `scripts/build_builtin_heritage.py` 生成，OSM ODbL 需署名）

### 全项目字体与提示规范（阶段 33）

- **统一字号 14px**：`src/styles/global.css` 的 `@theme` 覆盖 Tailwind 字号变量（`--text-xs / sm / base / lg / xl = 0.875rem`，行高 1.45），自写 class 的字号全部 `14px`，vue-sonner toast 额外覆盖 14px；组件内不再写 `text-[10px]/[11px]/[13px]` 之类小字。层级用字重 / 颜色 / 间距表达，不靠缩小字号。
- **全局语义 / 工具类**：TooltipContent、DialogTitle/Description、Button、Input、DropdownMenu 等 shadcn-vue 组件的 `text-xs/sm/lg` 由 `@theme` 覆盖自动变为 14px，无需逐个改组件。
- **提示文案原则**：操作提示只写「做什么 + 关键快捷键」，一行内说完；Toast 的 description 只留撤销快捷键等必要补充；不把实现细节/长解释写进用户提示。主要提示：手绘「按住拖动绘制 · 首尾相接自动闭合 · Esc 退出」、橡皮擦「按住拖动擦除 · Ctrl+Z 撤销 · Esc 退出」、测距/测面积/逐点绘制「单击加点 · 双击/回车完成 · Esc 取消」、量测完成「拖动节点微调 · 单击空白重新测量 · Esc 清除」。
- **适配尺寸**：`.style-row-label` 48px、`.style-opt` 28px、`.style-icon-opt` 40×28、`.panel-tab` 30px、`.task-new-btn / .task-confirm-btn` 28px、`.topbar-file-btn / .canvas-corner-btn` 32px、BuiltinMenu `w-80`、图层透明度列 `w-10`；改字号时一并检查这些行高与列宽。


### 侧栏叠加定位与控件让位（阶段 34）

- `App.vue` 的 `.canvas-pane` 是唯一画布容器（`position: relative; flex: 1; min-width: 0; min-height: 0; overflow: hidden`），`MapCanvas` 占满；图层/样式侧栏 `.sidebar-dock` 以 `position: absolute; top: 0; right: 0; bottom: 0; width: 288px; z-index: 20` 覆盖在右侧，`background: var(--card)` 实色不透明、左侧阴影、`<Transition name="sidebar">` 180ms 滑入滑出。**不要再把 `aside` 放回 flex 行内**（那会让地图容器宽度变化 → MapLibre resize → 地图跳动）。
- 侧栏打开（`.canvas-pane.sidebar-open`）时，MapLibre 缩放控件 `.maplibregl-ctrl-top-right` 的 `right` `0 → 288px`、`.map-controls` `10 → 298px`、`.basemap-fab` `14 → 302px`，统一 `transition: right 0.18s ease`；地图本身不参与位移。
- 「图层」入口阶段 35 起在顶栏最右 `.topbar-layers-btn`（`Toolbar.vue` 的 `sidebarOpen` prop + `toggle-sidebar` emit，展开时高亮）；原画布右上 `.canvas-corner-btn-dock` 已删；专注模式「退出专注」仍用左上 `.canvas-corner-btn`。
- 切工具的自动展开只在 `!layerStore.active` 时发生；已有活动图层保持侧栏现状，避免覆盖右侧画布。
- **半透明策略**：编辑面板（图层/样式）保持实色；半透明 + blur 只用于轻量只读浮层（量测卡 `color-mix(card 94%, transparent)` + `backdrop-filter: blur(8px)`、坐标提示、提示条等）。


### 图层列表交互（阶段 35）

- **拖动排序**：`LayersPanel.vue` 每行左侧 `.layer-drag-handle`（`GripVertical`）是唯一排序入口，上下箭头已删。阶段 41 起改用 **Pointer Events 自实现**（不再用 HTML5 DnD：Tauri WebView2 默认 `dragDropEnabled: true` 会接管系统拖放，导致 `drop` 收不到、松手即取消）：`pointerdown` 记录起点并 `setPointerCapture`，位移超过 `DRAG_SLOP = 4px` 才进入拖动（`draggingKey` → 源行 `.layer-dragging` 半透明）；`pointermove` 用 `locateDrop(clientY)` 扫描 `.layer-group[data-key]` 的 `.layer-row` 矩形，按上半/下半给出 `dropTarget { key, pos }`，`.layer-drop-before/after` 伪元素画 2px 主色插入线；`pointerup` 调 `applyDrop(key, target)` 计算插入下标（向下的 `from < insert` 先减一）后写回 `projectStore.moveStackTo(key, toIndex)` → `moveKeyTo(keys, key, toIndex)`（先删后插，原位返回原引用）；`pointercancel` 或拖动中按 `Esc` 直接 `endDrag()` 放弃。鼠标、触控笔、触摸通用（把手 `touch-action: none`），也不影响后续用 Tauri 文件拖入导入。`stack.spec.ts` 覆盖 `moveKeyTo`。
- **透明度折叠**：叠加层行右侧 `.layer-opacity-chip` 显示 `n%`，点击行或 chip 切换 `expandedRaster`（同时只展开一个，默认全收起），展开行下方渲染 `.layer-opacity`（透明度滑块）；矢量行点击切换 `layerStore.activeId` 并收起展开行。`.layer-group-active`（矢量活动，accent）与 `.layer-group-expanded`（叠加层展开，muted）区分两种态，滑块与行共享组背景。**默认每个图层一行**，避免滑块让人误以为图层更多。
- **面板入口**：顶栏最右 `.topbar-layers-btn`（`Layers` 图标 + 图层，展开态 `.topbar-layers-btn-active`）；`App.vue` 传 `sidebarOpen`、收 `toggle-sidebar`。


### 样式面板折叠与分段控件（阶段 36）

- **互斥折叠**：`StylePanel.vue` 的 `expandedGroup: Ref<GroupKey | null>` 控制同一时间只展开一组；组头 `.style-group-head` 是整行 `<button>`（图标 + 名称 + `.style-preview` 实时小样 + 旋转 `ChevronDown`，`aria-expanded`），点另一组自动切换、再点当前组可全部收起。`defaultGroup()` 优先 `lastAppendedKind` / 当前工具对应组，`focusGroup` 展开并滚动到该组；`watch(groups)` 处理组失效回退，`watch(layer.id)` 切图层时重置。折叠组的预览小样仍实时反映样式。
- **分段槽**：每行 `.style-opts` 是一个整行浅灰圆角槽（`background: var(--muted)`，padding 2，gap 2，圆角 8）；`.style-opt` 与 `.style-icon-opt` 等分宽度（`flex: 1 1 0`，height 26），未选中透明底，选中态白底卡片色 + 微阴影。行标签列宽 48px，槽可用宽 207px（4 档每格 49px，3 档 66px），不要给按钮加会改变宽度的 font-weight。
- **保留**：10 色色板、档位数值、每组「更多」里的精确滑块与 `presetIndex` 容差高亮逻辑均未改。


### 内置专题入口与侧栏头部清理（阶段 37）

- 侧栏头部 `sidebar-head` 只保留 `图层 / 样式` tab 与右侧收起 ✕，不再有「＋ 添加」`AddMenu.vue`（组件与 `.overlay-add-btn / .overlay-thumb` CSS 已删）；后续不要因新增数据入口再把下拉菜单塞回 288px 侧栏头。
- 顶栏顺序：`文件 ▾` → 绘制分段 → 量测分段 → `OverlayChips` 叠加层图标 → 分隔线 → `BuiltinMenu`（`Landmark` 图标，`.overlay-chip` 尺寸 28×28，有内置层高亮，Tooltip「内置专题」且菜单打开时 `:disabled`）→ 弹性空白 → 图层按钮。
- `BuiltinMenu.vue` 用 `computed` 把 `BUILTIN_DATASETS` 按 `group` 分组渲染（`DropdownMenuLabel` 为分组名，当前只有「文物古迹」）；数据项沿用 `layers.addBuiltin` 幂等添加 / 已有则 `layers.remove`，`@select` 里 `preventDefault()` 让菜单保持打开，方便连续勾选；菜单宽 `w-80`、`align="start"`。
- 导入本地数据只留在「文件 ▾ → 导入本地数据」（`Toolbar.vue: doImport`，GeoJSON / JSON / CSV / TSV），不要在别处再复制入口。
- 图层空态文案：`还没有图层` / `点顶栏叠加图标，或从文件菜单导入数据`。


### 面样式填充修复与几何大类去重（阶段 38）

- **预览小样不是真实渲染**：`StylePanel.vue` 组头 `.style-preview` 里的面填充用 `previewFill(fillOpacity)` 抬高（`clamp(f * 1.4 + 0.18, 0.32, 0.8)`），否则 `淡 12%` 在 60×22 小框里像空心；地图上的填充仍走 `resolveAreaStyle` 原值，不要改真实值迁就小样。
- **几何大类只建一次**：`MapCanvas.vue: syncLayers()` 用 `uniqueFamilies(l.kinds)`，同一 `geometry-type`（Point / LineString / Polygon）只建一套 fill / case / line / circle / 标注层；以前按 `l.kinds` 逐个 kind 建层，图层同时含 `Polygon` + `MultiPolygon` 时会叠两套、浓度翻倍。
- `StylePanel.vue: styleOf(g)` 在组内按 `g.kinds` 找第一个存在的 `l.styles[k]`，不要只读 `kinds[0]`；`watch(layers.lastAppendedKind)` 让面板开着直接画时自动展开对应分组。


### 右键切橡皮擦与多绘制图层（阶段 39）

- **右键判定在 `MapCanvas.vue`**：只在 `pointerType === 'mouse'`、`button === 2` 时记录 `rightDown`，`pointerup` 位移 ≤ 4px 视为右键单击调用 `toolStore.toggleEraseFromDraw()`；右键拖动（>4px）不触发。`onContextMenu` 在 `toolStore.canRightClickErase || toolStore.isMeasure` 时 `preventDefault`。手绘 / 橡皮擦的临时平移仍靠空格、中键、笔侧键，不依赖鼠标右键。
- **`toolStore.eraseReturn`**：右键从作画模式进橡皮擦时记住原画笔，再右键返回；任何显式 `setMode()`（顶栏按钮 / 快捷键 / Esc）都会清空它，手动进橡皮擦再右键回 `pan`。`DRAW_TOOLS` 为 `freehand / point / line / polygon`，量测与浏览不参与。
- **绘制图层命名与归属**：`layerStore.nextDrawLayerName()` 生成「绘制图层」「绘制图层 2 …」唯一名；`newDrawLayer()` = `addLayer({ collection: 空 FeatureCollection, kinds: [] })` 置顶 + 设为活动层 + `markDirty()`；`appendFeature()` 在无活动层或活动层是内置只读层时也用它建层。所有绘制仍只进当前活动图层，按主题分层由用户点顶部「＋ 新建图层」后切换活动层实现。
- **重命名**：`layerStore.rename(id, name)` 去空白、空名 / 同名不写、成功后 `markDirty()` 才会自动保存；`LayersPanel.vue` 用 `editingId / editName / editInputEl` 行内 `<input class="layer-name-input">`，双击名称或行内铅笔进入，Enter / 失焦提交、Esc 取消；参考叠加层不可改名。


### 样式控件公用组件（阶段 40）

- `src/components/style/` 下三个纯展示组件供 `StylePanel.vue` 复用，CSS 仍用全局 `.style-row / .style-opts / .style-opt(-active) / .style-icon-opt(-active) / .style-swatch(-active) / .style-value`，不要改 class 名：
  - `SegmentedRow.vue`：props `label / options: SegmentedOption[] / active: number / icon?: boolean`，emit `select(index)`；`icon` 时选项为线型小图标（根据 `dash` 画 `stroke-dasharray`）。选中按 `active` 下标匹配，调用方用 `presetIndex(...)` 或 `findIndex` 计算。
  - `SwatchPicker.vue`：props `label / modelValue / palette?`（默认 `COLOR_PALETTE`），emit `update:modelValue(color)`。
  - `SliderField.vue`：props `label / value / display / min / max / step`，emit `update:modelValue(number)`；`display` 由调用方格式化（`%` / `px`）。
- `StylePanel.vue` 的选项数组 `*_OPTS` 统一由 `presetOptions(presets, title)` 生成，点/线共用 `setColor / setWidthPreset / setOpacityPreset / setWidth / setOpacity`，面仍走 `areaBase(g)` 补全旧字段。
