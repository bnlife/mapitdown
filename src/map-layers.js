import * as logger from './logger.js';

// 图层渲染模块

import { state, BboxState, transition, showError, showStatus } from './map.js';
import { updateBboxInfo } from './map-info.js';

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
const GEOM_TYPE_REVERSE = {
  circle: 'Point',
  line: 'LineString',
  fill: 'Polygon',
};

// MapLibre layer type → Rust Geometry 变体名（传给后端 get_layer_style）
const LAYER_GEOMETRY_MAP = {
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
async function fetchLayerStyle(source, layerName, geometryType) {
  const cacheKey = source + ':' + layerName;
  if (styleCache.has(cacheKey)) return styleCache.get(cacheKey);
  const style = await invoke('get_layer_style', { source, layerName, geometryType });
  styleCache.set(cacheKey, style);
  return style;
}

// LayerStyle → MapLibre paint 属性
function styleToPaint(style, layerType) {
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
const LABEL_FIELD_MAP = {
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
// 阶段5：图层管理
// ============================================

/**
 * 加载图层分类清单
 * invoke('get_layer_categories') → { china: [...], world: [...], user: [] }
 */
export async function loadLayerCategories() {
  try {
    logger.info('[map] 正在加载图层分类...');
    const result = await invoke('get_layer_categories');
    layerState.categories = result;
    logger.info('[map] 图层分类加载完成:', result);
    renderLayerPanel();
  } catch (e) {
    logger.error('[map] 加载图层分类失败:', e);
    showError('加载图层列表失败: ' + (e.message || e));
  }
}

/** 渲染板块的图层复选框 */
function renderLayerPanel() {
  renderLayers('ne-layers', layerState.categories.ne);
  renderLayers('world-layers', layerState.categories.world);
  renderLayers('china-layers', layerState.categories.china);
  applyBboxCheckboxState();
}

/** 渲染单个板块的图层列表 */
function renderLayers(containerId, layers) {
  const container = document.getElementById(containerId);
  if (!container) return;
  container.innerHTML = '';

  if (!layers || layers.length === 0) return;

  layers.forEach(function(layer) {
    const layerId = layer.source + ':' + layer.id;
    const div = document.createElement('div');
    div.className = 'layer-item';
    div.dataset.source = layer.source;
    div.dataset.layer = layer.id;
    // 从 LAYER_TYPE_MAP 推导几何类型
    const geomType = GEOM_TYPE_REVERSE[LAYER_TYPE_MAP[layer.id]] || 'Point';
    div.dataset.geometry = geomType;

    const checkbox = document.createElement('input');
    checkbox.type = 'checkbox';
    checkbox.id = 'chk-' + layerId;
    checkbox.checked = layerState.checked.has(layerId);
    checkbox.addEventListener('change', function() {
      toggleLayer(layer, checkbox.checked);
    });

    const label = document.createElement('label');
    label.htmlFor = 'chk-' + layerId;
    label.textContent = layer.label;
    label.title = layer.label;

    div.appendChild(checkbox);
    div.appendChild(label);

    // 齿轮图标按钮（hover 时显示，点击进样式编辑器）
    const gearBtn = document.createElement('button');
    gearBtn.className = 'layer-gear-btn';
    gearBtn.type = 'button';
    gearBtn.title = '编辑样式';
    gearBtn.dataset.source = layer.source;
    gearBtn.dataset.layer = layer.id;
    gearBtn.dataset.geometry = geomType;
    gearBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"></circle><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>';
    gearBtn.addEventListener('click', function(e) {
      e.preventDefault();
      e.stopPropagation();
      const event = new CustomEvent('layer-gear-click', {
        bubbles: true,
        detail: { source: layer.source, layerName: layer.id, geometryType: geomType }
      });
      div.dispatchEvent(event);
    });
    div.appendChild(gearBtn);

    container.appendChild(div);
  });
}

/**
 * 查找图层归属的板块
 * @returns {{ info: object, board: string } | null}
 */
function findLayerInfo(source, category) {
  for (const board of ['ne', 'world', 'china', 'user']) {
    const layers = layerState.categories[board];
    const found = layers.find(function(l) {
      return l.source === source && l.id === category;
    });
    if (found) return { info: found, board: board };
  }
  return null;
}

/** 获取板块对应的年份 */
function getPeriod(board) {
  if (board === 'china') return layerState.chinaYear;
  if (board === 'world') return layerState.worldYear;
  return null;
}

/**
 * 勾选/取消勾选图层
 * 勾选 → invoke('get_layer_features') → map.addSource + addLayer
 * 取消 → map.removeLayer + removeSource
 */
async function toggleLayer(layer, isChecked) {
  const layerId = layer.source + ':' + layer.id;

  if (isChecked) {
    // 勾选：加载并叠加到地图
    if (!layerState.mapReady) {
      showError('地图尚未加载完成，请稍后再试');
      syncCheckboxUI(layerId, false);
      return;
    }
    if (state.bboxState === BboxState.LOADING) {
      logger.warn('[state] LOADING中，拒绝勾选:', layerId);
      syncCheckboxUI(layerId, false);
      return;
    }

    // 用户图层使用缓存数据
    if (layer.source === 'user') {
      const cachedGeoJson = layerState.userGeoJsonCache.get(layerId);
      if (!cachedGeoJson) {
        logger.error('[map] 用户图层缓存不存在:', layerId);
        syncCheckboxUI(layerId, false);
        return;
      }
      try {
        await addUserMapLayer(layerId, cachedGeoJson);
        layerState.checked.add(layerId);
        logger.info('[map] 用户图层已添加:', layerId);
      } catch (e) {
        logger.error('[map] 添加用户图层失败:', layerId, e);
        syncCheckboxUI(layerId, false);
      }
      return;
    }

    const lookup = findLayerInfo(layer.source, layer.id);
    const period = (lookup && layer.filtered) ? getPeriod(lookup.board) : null;
    const effectiveBbox = state.currentBbox || [-180, -90, 180, 90];

    try {
      await addMapLayer(layerId, layer.source, layer.id, period, effectiveBbox);
      layerState.checked.add(layerId);
      logger.info('[map] 图层已添加:', layerId, 'period:', period);
    } catch (e) {
      logger.error('[map] 添加图层失败:', layerId, e);
      syncCheckboxUI(layerId, false);
    }
  } else {
    // 取消勾选：从地图移除
    removeMapLayer(layerId);
    layerState.checked.delete(layerId);
    logger.info('[map] 图层已移除:', layerId);
  }
}

/** 同步复选框 UI（失败时回退状态） */
function syncCheckboxUI(layerId, checked) {
  const cb = document.getElementById('chk-' + layerId);
  if (cb) cb.checked = checked;
}

/** 显示框选区加载提示 */
export function showBboxLoading() {
  state.loadingCount++;
  if (state.loadingCount === 1) {
    transition(BboxState.LOADING);
    if (state.bboxOverlay && state.bboxOverlay.style.display !== 'none') {
      var hint = document.getElementById('bbox-loading-hint');
      if (!hint) {
        hint = document.createElement('div');
        hint.id = 'bbox-loading-hint';
        state.bboxOverlay.appendChild(hint);
      }
      hint.textContent = '加载中...';
      hint.style.display = 'block';
    }
  }
}

/** 隐藏框选区加载提示 */
export function hideBboxLoading() {
  if (state.loadingCount > 0) state.loadingCount--;
  if (state.loadingCount === 0) {
    var hint = document.getElementById('bbox-loading-hint');
    if (hint) hint.style.display = 'none';
    transition(BboxState.SETTLED);
  }
}

/**
 * 向地图添加图层
 * 1. invoke get_layer_features → GeoJSON 字符串
 * 2. JSON.parse → FeatureCollection
 * 3. map.addSource + addLayer
 */
async function addMapLayer(layerId, source, category, period, bbox) {
  logger.info('[map] 正在加载图层数据:', layerId, 'period:', period, 'bbox:', bbox);
  showBboxLoading();
  try {
    const geojsonStr = await invoke('get_layer_features', {
      source: source,
      category: category,
      period: period,
      bbox: bbox,
    });

    let geojson;
    try {
      geojson = JSON.parse(geojsonStr);
    } catch (e) {
      throw new Error('GeoJSON 解析失败: ' + (e.message || e));
    }

    const layerType = LAYER_TYPE_MAP[category];
    if (!layerType) {
      throw new Error('未知的图层类型: ' + category);
    }

    // 从后端获取图层样式（带缓存，fallback 到 PAINT_DEFAULTS）
    let style;
    try {
      const geometryType = LAYER_GEOMETRY_MAP[layerType];
      style = await fetchLayerStyle(source, category, geometryType);
    } catch (e) {
      logger.warn('[map] 获取图层样式失败，使用默认样式:', layerId, e);
      style = null;
    }

    const paint = style ? styleToPaint(style, layerType) : PAINT_DEFAULTS[layerType];

    state.mapInstance.addSource(layerId, { type: 'geojson', data: geojson });
    state.mapInstance.addLayer({
      id: layerId,
      type: layerType,
      source: layerId,
      paint: paint,
    });
    // fill-opacity=0 时整个 fill 图层不渲染，额外加 line 图层描边以显示多边形边界
    if (layerType === 'fill') {
      const outlinePaint = (style && style.fill)
        ? {
            'line-color': style.fill.outline_color,
            'line-width': style.fill.outline_width,
          }
        : PAINT_DEFAULTS.line;
      state.mapInstance.addLayer({
        id: layerId + ':outline',
        type: 'line',
        source: layerId,
        paint: outlinePaint,
      });
    }

    // 叠加文本标签图层（有 name 字段且 style.text 存在时）
    if (style) {
      addLabelLayer(layerId, source, category, style);
    }
  } catch (e) {
    throw e;
  } finally {
    hideBboxLoading();
  }
}

/** 从地图移除图层（安全操作，不存在则跳过） */
function removeMapLayer(layerId) {
  try {
    if (state.mapInstance.getLayer(layerId + ':outline')) {
      state.mapInstance.removeLayer(layerId + ':outline');
    }
    if (state.mapInstance.getLayer(layerId + ':label')) {
      state.mapInstance.removeLayer(layerId + ':label');
    }
    if (state.mapInstance.getLayer(layerId)) {
      state.mapInstance.removeLayer(layerId);
    }
    if (state.mapInstance.getSource(layerId)) {
      state.mapInstance.removeSource(layerId);
    }
  } catch (e) {
    logger.error('[map] 移除图层异常:', layerId, e);
  }
}

/**
 * 刷新某板块所有已勾选的 filtered 图层
 * 用户改年份时触发：先 remove 再 add（新 period）
 */
async function refreshFilteredLayers(board) {
  const year = getPeriod(board);
  const effectiveBbox = state.currentBbox || [-180, -90, 180, 90];
  logger.info('[map] 刷新板块', board, '年份:', year, 'bbox:', effectiveBbox);

  // 收集需要刷新的图层（不能边迭代边修改 Set）
  const toRefresh = [];
  for (const layerId of layerState.checked) {
    const parts = layerId.split(':');
    const source = parts[0];
    const category = parts[1];
    const lookup = findLayerInfo(source, category);
    if (lookup && lookup.board === board && lookup.info.filtered) {
      toRefresh.push(layerId);
    }
  }

  for (const layerId of toRefresh) {
    const parts = layerId.split(':');
    const source = parts[0];
    const category = parts[1];
    removeMapLayer(layerId);
    try {
      await addMapLayer(layerId, source, category, year, effectiveBbox);
      logger.info('[map] 图层已刷新:', layerId);
    } catch (e) {
      logger.error('[map] 刷新图层失败:', layerId, e);
    }
  }
}

// ============================================
// 时期选择器交互
// ============================================

export function bindPeriodSelectors() {
  const chinaYearInput = document.getElementById('china-year');
  const chinaDynastySelect = document.getElementById('china-dynasty');
  const worldYearInput = document.getElementById('world-year');
  const worldEraSelect = document.getElementById('world-era');

  // 中国：选朝代 → 自动填代表年份
  chinaDynastySelect.addEventListener('change', function() {
    const val = this.value;
    if (val !== '') {
      chinaYearInput.value = val;
      layerState.chinaYear = parseInt(val, 10);
      logger.info('[map] 中国朝代切换:', this.options[this.selectedIndex].text, '年份:', layerState.chinaYear);
      refreshFilteredLayers('china');
    }
  });

  // 中国：手动改年份 → 清空朝代下拉（回到占位项）
  chinaYearInput.addEventListener('input', function() {
    layerState.chinaYear = parseInt(this.value, 10) || 0;
    chinaDynastySelect.value = '';
    logger.info('[map] 中国年份手动修改:', layerState.chinaYear);
    refreshFilteredLayers('china');
  });

  // 世界：选时期 → 自动填代表年份
  worldEraSelect.addEventListener('change', function() {
    const val = this.value;
    if (val !== '') {
      worldYearInput.value = val;
      layerState.worldYear = parseInt(val, 10);
      logger.info('[map] 世界时期切换:', this.options[this.selectedIndex].text, '年份:', layerState.worldYear);
      refreshFilteredLayers('world');
    }
  });

  // 世界：手动改年份 → 清空时期下拉（回到占位项）
  worldYearInput.addEventListener('input', function() {
    layerState.worldYear = parseInt(this.value, 10) || 0;
    worldEraSelect.value = '';
    logger.info('[map] 世界年份手动修改:', layerState.worldYear);
    refreshFilteredLayers('world');
  });
}

// ============================================
// 折叠面板交互
// ============================================

export function bindSectionToggles() {
  const headers = document.querySelectorAll('.section-header');
  headers.forEach(function(header) {
    header.addEventListener('click', function() {
      const section = this.closest('.panel-section');
      const body = section.querySelector('.section-body');
      const icon = this.querySelector('.section-icon');
      const isExpanded = body.style.display !== 'none';

      if (isExpanded) {
        body.style.display = 'none';
        icon.textContent = '▶';
      } else {
        body.style.display = '';
        icon.textContent = '▼';
      }
    });
  });
}

// ============================================
// 框选相关辅助函数
// ============================================

/** 框选变化后刷新所有已勾选的图层（NE/世界/中国，不论 filtered） */
export function refreshVisibleCheckedLayers() {
  var toRefresh = [];
  for (var layerId of layerState.checked) {
    var parts = layerId.split(':');
    var source = parts[0];
    var category = parts[1];
    var lookup = findLayerInfo(source, category);
    if (lookup) {
      toRefresh.push({ layerId: layerId, source: source, category: category, board: lookup.board });
    }
  }

  var effectiveBbox = state.currentBbox || [-180, -90, 180, 90];

  for (var i = 0; i < toRefresh.length; i++) {
    var item = toRefresh[i];
    var year = getPeriod(item.board);
    removeMapLayer(item.layerId);
    addMapLayer(item.layerId, item.source, item.category, year, effectiveBbox)
      .catch(function(e) {
        logger.error('[map] 框选后刷新图层失败:', e);
      });
  }
}

/** 清空所有已勾选图层：卸载地图图层 + 清空checked集合 + 取消复选框UI */
export function clearAllCheckedLayers() {
  for (var layerId of layerState.checked) {
    removeMapLayer(layerId);
    syncCheckboxUI(layerId, false);
    logger.info('[map] 已清空勾选图层:', layerId);
  }
  layerState.checked.clear();
}

/** 控制 NE/世界/中国板块复选框的 disabled 状态 */
export function applyBboxCheckboxState() {
  var disabled = state.currentBbox === null;
  var title = disabled ? '请先框选' : '';
  ['ne-layers', 'world-layers', 'china-layers'].forEach(function(containerId) {
    var container = document.getElementById(containerId);
    if (!container) return;
    var checkboxes = container.querySelectorAll('input[type="checkbox"]');
    for (var i = 0; i < checkboxes.length; i++) {
      checkboxes[i].disabled = disabled;
      if (title) {
        checkboxes[i].title = title;
      } else {
        checkboxes[i].removeAttribute('title');
      }
    }
  });
}

/** 框选确定时更新信息层 */
export function onBboxSettled() {
  updateBboxInfo();
}

/** 框选清除时隐藏选区信息 */
export function onBboxCleared() {
  if (state.infoBboxEl) state.infoBboxEl.style.display = 'none';
  if (state.infoAreaEl) state.infoAreaEl.style.display = 'none';
}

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
function addLabelLayer(layerId, source, category, style) {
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

// ============================================
// 用户图层管理
// ============================================

/**
 * 向地图添加用户图层（使用缓存的GeoJSON数据）
 * @param {string} layerId - 图层ID（如 "user:0 爱琴海沿岸城邦"）
 * @param {object} geojson - FeatureCollection对象
 */
async function addUserMapLayer(layerId, geojson) {
  // 检测几何类型
  const layerType = detectGeoJsonType(geojson);
  
  // 从后端获取用户图层样式（带缓存，fallback 到 PAINT_DEFAULTS）
  let style;
  try {
    const geometryType = LAYER_GEOMETRY_MAP[layerType];
    // 用户图层的 category 是 layerId 中冒号后的部分
    const category = layerId.split(':').slice(1).join(':');
    style = await fetchLayerStyle('user', category, geometryType);
  } catch (e) {
    logger.warn('[map] 获取用户图层样式失败，使用默认样式:', layerId, e);
    style = null;
  }

  const paint = style ? styleToPaint(style, layerType) : PAINT_DEFAULTS[layerType];

  state.mapInstance.addSource(layerId, { type: 'geojson', data: geojson });
  state.mapInstance.addLayer({
    id: layerId,
    type: layerType,
    source: layerId,
    paint: paint,
  });
  
  // fill-opacity=0 时整个 fill 图层不渲染，额外加 line 图层描边以显示多边形边界
  if (layerType === 'fill') {
    const outlinePaint = (style && style.fill)
      ? {
          'line-color': style.fill.outline_color,
          'line-width': style.fill.outline_width,
        }
      : PAINT_DEFAULTS.line;
    state.mapInstance.addLayer({
      id: layerId + ':outline',
      type: 'line',
      source: layerId,
      paint: outlinePaint,
    });
  }

  // 叠加文本标签图层（用户图层优先 name 字段）
  if (style) {
    addLabelLayer(layerId, 'user', layerId.split(':').slice(1).join(':'), style);
  }
}

/**
 * 检测GeoJSON数据的主要几何类型
 * @param {object} geojson - FeatureCollection对象
 * @returns {string} 'circle' | 'line' | 'fill'
 */
function detectGeoJsonType(geojson) {
  if (!geojson || !geojson.features || geojson.features.length === 0) {
    return 'fill';  // 默认返回fill
  }
  
  const typeCount = { point: 0, line: 0, polygon: 0 };
  
  for (const feature of geojson.features) {
    if (!feature.geometry) continue;
    const geomType = feature.geometry.type;
    if (geomType === 'Point' || geomType === 'MultiPoint') {
      typeCount.point++;
    } else if (geomType === 'LineString' || geomType === 'MultiLineString') {
      typeCount.line++;
    } else if (geomType === 'Polygon' || geomType === 'MultiPolygon') {
      typeCount.polygon++;
    }
  }
  
  // 返回数量最多的类型
  if (typeCount.point >= typeCount.line && typeCount.point >= typeCount.polygon) {
    return 'circle';
  } else if (typeCount.line >= typeCount.polygon) {
    return 'line';
  }
  return 'fill';
}

/**
 * 渲染用户图层列表
 */
function renderUserLayers() {
  const container = document.getElementById('user-layers');
  if (!container) return;
  container.innerHTML = '';

  const layers = layerState.categories.user;
  if (!layers || layers.length === 0) return;

  layers.forEach(function(layer) {
    const layerId = layer.source + ':' + layer.id;
    const div = document.createElement('div');
    div.className = 'layer-item';
    div.dataset.source = layer.source;
    div.dataset.layer = layer.id;
    div.dataset.geometry = layer.geometryType || 'Point';

    const checkbox = document.createElement('input');
    checkbox.type = 'checkbox';
    checkbox.id = 'chk-' + layerId;
    checkbox.checked = layerState.checked.has(layerId);
    checkbox.addEventListener('change', function() {
      toggleLayer(layer, checkbox.checked);
    });

    const label = document.createElement('label');
    label.htmlFor = 'chk-' + layerId;
    label.textContent = layer.label;
    label.title = layer.label;

    div.appendChild(checkbox);
    div.appendChild(label);

    // 齿轮图标按钮（hover 时显示，点击进样式编辑器）
    const gearBtn = document.createElement('button');
    gearBtn.className = 'layer-gear-btn';
    gearBtn.type = 'button';
    gearBtn.title = '编辑样式';
    gearBtn.dataset.source = layer.source;
    gearBtn.dataset.layer = layer.id;
    gearBtn.dataset.geometry = layer.geometryType || 'Point';
    gearBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"></circle><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>';
    gearBtn.addEventListener('click', function(e) {
      e.preventDefault();
      e.stopPropagation();
      const event = new CustomEvent('layer-gear-click', {
        bubbles: true,
        detail: { source: layer.source, layerName: layer.id, geometryType: layer.geometryType || 'Point' }
      });
      div.dispatchEvent(event);
    });
    div.appendChild(gearBtn);

    container.appendChild(div);
  });
}

/**
 * 处理用户选择的文件
 * @param {FileList} files - 用户选择的文件列表
 */
async function handleUserLayerFileLoad(files) {
  if (!files || files.length === 0) return;
  
  // 按文件名排序
  const fileArray = Array.from(files).sort((a, b) => a.name.localeCompare(b.name));
  
  let successCount = 0;
  let failCount = 0;
  const failedFiles = [];
  
  for (const file of fileArray) {
    // 生成图层ID（文件名去扩展名）
    const layerName = file.name.replace(/\.(json|geo\.json)$/i, '');
    const layerId = 'user:' + layerName;
    
    // 检查是否已加载（按文件名判重）
    if (layerState.categories.user.some(l => l.id === layerName)) {
      logger.info('[map] 用户图层已存在，跳过:', layerName);
      continue;
    }
    
    try {
      // 读取文件内容
      const content = await readFileAsText(file);
      const geojson = JSON.parse(content);
      
      // 验证GeoJSON格式
      if (!geojson.type || geojson.type !== 'FeatureCollection') {
        throw new Error('不是有效的FeatureCollection');
      }
      
      // 缓存GeoJSON数据
      layerState.userGeoJsonCache.set(layerId, geojson);
      
      // 检测几何类型并存储
      const detectedType = detectGeoJsonType(geojson);
      
      // 添加到图层列表
      layerState.categories.user.push({
        source: 'user',
        id: layerName,
        label: layerName,
        filtered: false,
        geometryType: GEOM_TYPE_REVERSE[detectedType] || 'Point',
      });
      
      successCount++;
      logger.info('[map] 用户图层加载成功:', layerName);
    } catch (e) {
      failCount++;
      failedFiles.push(file.name);
      logger.error('[map] 用户图层加载失败:', file.name, e);
    }
  }
  
  // 刷新用户图层列表
  renderUserLayers();
  
  // 显示结果提示
  if (failCount > 0) {
    const msg = successCount > 0 
      ? `${successCount}个加载成功，${failCount}个失败：${failedFiles.join(', ')}`
      : `${failCount}个加载失败：${failedFiles.join(', ')}`;
    alert(msg);
  } else if (successCount > 0) {
    logger.info(`[map] 成功加载${successCount}个用户图层`);
  }
}

/**
 * 读取文件内容为文本
 * @param {File} file - 文件对象
 * @returns {Promise<string>}
 */
function readFileAsText(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(new Error('文件读取失败'));
    reader.readAsText(file);
  });
}

/**
 * 绑定用户图层控制按钮事件
 */
export function bindUserLayerControls() {
  const btn = document.getElementById('btn-load-user-layer');
  const fileInput = document.getElementById('user-layer-file-input');
  
  if (btn && fileInput) {
    btn.addEventListener('click', () => {
      fileInput.click();
    });
    
    fileInput.addEventListener('change', (e) => {
      handleUserLayerFileLoad(e.target.files);
      // 清空input以便再次选择相同文件
      fileInput.value = '';
    });
  }
}

// ============================================
// 导出：供样式编辑器等模块调用
// ============================================

export { fetchLayerStyle, LAYER_GEOMETRY_MAP };
