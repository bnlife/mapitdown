// 全局类型定义：与 Rust 侧 serde 结构一一对应。

export type SourceKind = 'basemap' | 'overlay'

/** 图源目录里的一项：底图（不透明、互斥）或叠加层（透明、可多个）。 */
export interface TileSource {
  id: string
  name: string
  /** 顶栏快捷开关用的短名；自定义源可能为空 */
  short_name?: string
  template: string
  attribution: string
  tile_size: number
  min_zoom: number
  max_zoom: number
  kind: SourceKind
  category: string
  opacity: number
  /** 动态图层缓存有效期（秒）；0 / 缺省 = 永久缓存（静态图源） */
  builtin: boolean
}

export interface CacheSourceStats {
  id: string
  bytes: number
  files: number
}

export interface CacheStats {
  bytes: number
  files: number
  sources?: CacheSourceStats[]
}

export interface Viewport {
  center: [number, number]
  zoom: number
  bearing?: number
  pitch?: number
}

export interface ImportResult {
  path: string
  name: string
  ok: boolean
  error?: string
  collection?: FeatureCollection
  geometry_kinds?: string[]
  feature_count?: number
  bbox?: [number, number, number, number]
}

export interface FeatureCollection {
  type: 'FeatureCollection'
  features: GeoFeature[]
}

export interface GeoFeature {
  type: 'Feature'
  id?: string | number
  geometry: { type: string; coordinates: unknown }
  properties: Record<string, unknown>
}

export type GeometryKind = 'Point' | 'LineString' | 'Polygon' | 'MultiPoint' | 'MultiLineString' | 'MultiPolygon'

/** 线型：实线 / 虚线 / 点线 */
export type DashStyle = 'solid' | 'dashed' | 'dotted'

/**
 * 图层样式，按几何类型分别存一份。
 * color / opacity / width 是点、线的主样式，也是旧工程与面的兜底字段；
 * 面的填充与边线用 fill* / stroke* 单独覆盖（缺省时回退到 color / opacity / width）。
 */
export interface LayerStyle {
  color: string
  opacity: number
  width: number
  showLabels: boolean
  /** 线型（线、面边线） */
  dash?: DashStyle
  /** 外描边：在线下面垫一条更宽的纯色线，压住卫星图/旧地图底图 */
  casing?: boolean
  /** 外描边颜色（白 / 深），缺省白 */
  casingColor?: string
  /** 面：填充色与不透明度 */
  fillColor?: string
  fillOpacity?: number
  /** 面：边线颜色、不透明度、线宽、线型、外描边 */
  strokeColor?: string
  strokeOpacity?: number
  strokeWidth?: number
  strokeDash?: DashStyle
  strokeCasing?: boolean
}

export interface MapLayer {
  id: string
  name: string
  visible: boolean
  collection: FeatureCollection
  kinds: GeometryKind[]
  bbox?: [number, number, number, number]
  styles: Record<string, LayerStyle>
  sourcePath?: string
  /** 内置专题数据集 id；存在时要素数据由应用内数据回填，任务文件只存引用与样式。 */
  builtinId?: string
  /** 数据署名（如内置专题层、OSM ODbL）。 */
  attribution?: string
}

/** 已添加到当前地图的一层透明瓦片叠加层（同一目录项可叠加多次）。 */
export interface OverlayLayer {
  id: string
  source_id: string
  name: string
  visible: boolean
  opacity: number
}

/**
 * 统一图层栈的键：`r:<overlayId>` = 瓦片叠加层，`v:<layerId>` = GeoJSON 图层。
 * 数组头部位于渲染最上方。
 */
export type StackKey = string

export interface MapProject {
  schema: string
  name: string
  viewport: Viewport
  basemap_id: string
  overlays: OverlayLayer[]
  stack: StackKey[]
  layers: MapLayer[]
  /** v1 工程遗留字段，读取时兼容 */
  source_id?: string
}

/** 左侧任务列表的一项（由 Rust 根据任务文件与索引生成）。 */
export interface TaskMeta {
  id: string
  name: string
  created_at: number
  updated_at: number
  basemap_id?: string
  layer_count?: number
  feature_count?: number
}

export interface TaskList {
  schema: string
  last_task_id: string
  tasks: TaskMeta[]
}

export type ToolMode = 'pan' | 'freehand' | 'erase' | 'point' | 'line' | 'polygon' | 'measure-line' | 'measure-polygon'

export const DEFAULT_STYLE: LayerStyle = {
  color: '#2563eb',
  opacity: 0.55,
  width: 2,
  showLabels: false,
}

export const COLOR_PALETTE = [
  '#2563eb', '#dc2626', '#16a34a', '#ea580c', '#7c3aed',
  '#0891b2', '#db2777', '#ca8a04', '#475569', '#0f766e',
]
