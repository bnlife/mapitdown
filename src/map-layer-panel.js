import * as logger from './logger.js';

// 图层面板UI + 时期控制

import { state, BboxState, transition, showError } from './map.js';
import { updateBboxInfo } from './map-info.js';
import { LAYER_TYPE_MAP, PAINT_DEFAULTS, LAYER_GEOMETRY_MAP, GEOM_TYPE_REVERSE, LABEL_FIELD_MAP, layerState, fetchLayerStyle, styleToPaint, addLabelLayer } from './map-layers.js';
import { addUserMapLayer } from './map-user-layers.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 框选加载提示
// ============================================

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

// ============================================
// 图层添加/移除
// ============================================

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

// ============================================
// 图层查找辅助
// ============================================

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

/** 同步复选框 UI（失败时回退状态） */
function syncCheckboxUI(layerId, checked) {
  const cb = document.getElementById('chk-' + layerId);
  if (cb) cb.checked = checked;
}

// ============================================
// 勾选/取消勾选图层
// ============================================

/**
 * 勾选/取消勾选图层
 * 勾选 → invoke('get_layer_features') → map.addSource + addLayer
 * 取消 → map.removeLayer + removeSource
 */
export async function toggleLayer(layer, isChecked) {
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

// ============================================
// 图层面板渲染
// ============================================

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

// ============================================
// 刷新 / 清空 / 框选辅助
// ============================================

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
