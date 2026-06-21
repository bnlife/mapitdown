import * as logger from './logger.js';

// 图层渲染核心模块

import { state } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 常量：图层类型映射 & 默认样式（阶段5全黑色，TD-5技术债）
// ============================================

// 几何类型映射：category → MapLibre layer type
export const LAYER_TYPE_MAP = {
  // 点 → circle
  counties: 'circle',
  capitals_all: 'circle',
  capitals_cnty: 'circle',
  rivers: 'circle',             // chgis 的河流是点
  populated_places: 'circle',
  ports: 'circle',
  // 线 → line
  roads: 'line',
  aqueducts: 'line',
  canals: 'line',
  walls: 'line',
  regional_names: 'line',
  coastline: 'line',
  rivers_lake_centerlines: 'line',
  // 面 → fill
  prefectures: 'fill',
  political_background: 'fill',
  provinces: 'fill',
  urban_areas: 'fill',          // awmc 和 ne 都是面
  lakes: 'fill',
  admin_0_countries: 'fill',
  admin_1_states_provinces: 'fill',
};

// 各类型的默认 paint（全黑色，fallback用）
export const PAINT_DEFAULTS = {
  circle: { 'circle-color': '#000', 'circle-radius': 4 },
  line:  { 'line-color': '#000', 'line-width': 1.5 },
  fill:  { 'fill-color': '#000', 'fill-opacity': 0, 'fill-outline-color': '#000' },
};

// MapLibre layer type → GeoJSON geometry type（供样式编辑器右键菜单识别）
export const GEOM_TYPE_REVERSE = {
  circle: 'Point',
  line: 'LineString',
  fill: 'Polygon',
};

// MapLibre layer type → Rust Geometry 变体名（传给后端 get_layer_style）
export const LAYER_GEOMETRY_MAP = {
  circle: 'Point',
  line: 'LineString',
  fill: 'Polygon',
};

// ============================================
// 样式缓存 & 后端样式获取
// ============================================

// 样式缓存：layerId → LayerStyle（从后端拿，避免重复请求）
const styleCache = new Map();

// 从后端拿图层样式（带缓存）
export async function fetchLayerStyle(source, layerName, geometryType) {
  const cacheKey = source + ':' + layerName;
  if (styleCache.has(cacheKey)) return styleCache.get(cacheKey);
  const style = await invoke('get_layer_style', { source, layerName, geometryType });
  styleCache.set(cacheKey, style);
  return style;
}

// LayerStyle → MapLibre paint 属性
export function styleToPaint(style, layerType) {
  if (layerType === 'circle' && style.point) {
    return {
      'circle-color': style.point.color,
      'circle-radius': style.point.radius,
    };
  }
  if (layerType === 'line' && style.line) {
    return {
      'line-color': style.line.color,
      'line-width': style.line.width,
    };
  }
  if (layerType === 'fill' && style.fill) {
    return {
      'fill-color': style.fill.fill_color,
      'fill-opacity': 0,  // 画布上不填充（TD-7），fill_color 存着给将来SVG导出
      'fill-outline-color': style.fill.outline_color,
    };
  }
  // fallback 到旧硬编码
  return PAINT_DEFAULTS[layerType];
}

// ============================================
// 文本标签字段映射
// ============================================

// 图层名 → 文本标签字段名（从 properties 取）
export const LABEL_FIELD_MAP = {
  // NE
  admin_0_countries: 'NAME',
  admin_1_states_provinces: 'name',
  populated_places: 'NAME',
  ports: 'name',
  lakes: 'name',
  rivers_lake_centerlines: 'name',
  // 地中海
  urban_areas: 'title',
  regional_names: 'TITLE',
  provinces: 'PROV_NAME',
  // CHGIS
  prefectures: 'NAME_CH',
  counties: 'NAME_CH',
  capitals_all: 'NAME_CH',
  capitals_cnty: 'NAME_CH',
  rivers: 'TOPONYM',
};
// 注意：coastline / walls / political_background / roads / aqueducts / canals 无 name 字段，不标注
// 用户图层的 name 字段：优先 'name'，其次 'NAME'，再次 'title'

// ============================================
// 图层状态
// ============================================

export const layerState = {
  categories: { ne: [], world: [], china: [], user: [] },
  checked: new Set(),      // Set of "source:category" 字符串
  chinaYear: 750,
  worldYear: 117,
  mapReady: false,
  userGeoJsonCache: new Map(),  // 缓存用户图层的GeoJSON数据
};

// ============================================
// 文本标签图层
// ============================================

/**
 * 叠加文本标签图层（symbol layer）
 * 在几何图层上方叠加，显示 name 字段文本
 * @param {string} layerId - 图层ID（如 "ne:admin_0_countries"）
 * @param {string} source - 数据源名（"ne"/"mediterranean"/"chgis"/"user"）
 * @param {string} category - 图层类别名（如 "admin_0_countries"）
 * @param {object} style - 后端返回的 LayerStyle
 */
export function addLabelLayer(layerId, source, category, style) {
  // 查找文本标签字段名
  const labelField = LABEL_FIELD_MAP[category] || (source === 'user' ? 'name' : null);
  if (!labelField || !style.text) return;
  
  state.mapInstance.addLayer({
    id: layerId + ':label',
    type: 'symbol',
    source: layerId,
    layout: {
      'text-field': ['get', labelField],
      'text-font': ['Noto Sans Regular'],
      'text-size': style.text.font_size,
      'text-anchor': 'center',
      'text-offset': [0, 0],
      'text-allow-overlap': false,
      'visibility': style.text.enabled ? 'visible' : 'none',  // 默认关
    },
    paint: {
      'text-color': style.text.color,
      'text-halo-color': '#ffffff',
      'text-halo-width': 1,
    },
    minzoom: 3,  // 缩放<3 不显示标签，省内存
  });
}

/**
 * 切换文本标签显示（样式编辑器调）
 * @param {string} layerId - 图层ID（如 "ne:admin_0_countries"）
 * @param {boolean} visible - 是否显示
 */
export function setLabelVisibility(layerId, visible) {
  const labelLayerId = layerId + ':label';
  if (!state.mapInstance.getLayer(labelLayerId)) return;
  state.mapInstance.setLayoutProperty(labelLayerId, 'visibility', visible ? 'visible' : 'none');
}

/**
 * 实时更新图层样式（样式编辑器调）
 * @param {string} source - 数据源名
 * @param {string} layerName - 图层类别名
 * @param {string} layerType - MapLibre 图层类型（"circle"/"line"/"fill"）
 * @param {object} style - LayerStyle 对象
 */
export function updateLayerStyle(source, layerName, layerType, style) {
  const layerId = source + ':' + layerName;
  const paint = styleToPaint(style, layerType);
  
  // 更新几何图层 paint
  if (state.mapInstance.getLayer(layerId)) {
    for (const [key, val] of Object.entries(paint)) {
      state.mapInstance.setPaintProperty(layerId, key, val);
    }
  }
  
  // 更新 outline line（fill 图层）
  if (layerType === 'fill' && style.fill) {
    const outlineId = layerId + ':outline';
    if (state.mapInstance.getLayer(outlineId)) {
      state.mapInstance.setPaintProperty(outlineId, 'line-color', style.fill.outline_color);
      state.mapInstance.setPaintProperty(outlineId, 'line-width', style.fill.outline_width);
    }
  }
  
  // 更新文本标签
  if (style.text) {
    const labelId = layerId + ':label';
    if (state.mapInstance.getLayer(labelId)) {
      state.mapInstance.setLayoutProperty(labelId, 'text-size', style.text.font_size);
      state.mapInstance.setPaintProperty(labelId, 'text-color', style.text.color);
      state.mapInstance.setLayoutProperty(labelId, 'visibility', style.text.enabled ? 'visible' : 'none');
    }
  }
  
  // 更新缓存
  styleCache.set(source + ':' + layerName, style);
}
