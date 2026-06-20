// 地图工作台前端逻辑
// 阶段2：瓦片走 tile:// 协议 → invoke Rust → M1 缓存
// 阶段5：左侧面板图层管理 → 时期选择 → MapLibre 叠加
//
// 链路：MapLibre 发起瓦片请求 → addProtocol('tile', ...) 拦截 →
//       invoke('get_tile', {z,x,y}) → Rust 查缓存/拉源站 → 返回 ArrayBuffer 给 MapLibre
//
// 调试：所有日志带 [map] 前缀，devtools console 可见。

const { invoke } = window.__TAURI__.core;

// ============================================
// 常量：图层类型映射 & 默认样式（阶段5全黑色，TD-5技术债）
// ============================================

// 几何类型映射：category → MapLibre layer type
const LAYER_TYPE_MAP = {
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

// 各类型的默认 paint（全黑色）
const PAINT_DEFAULTS = {
  circle: { 'circle-color': '#000', 'circle-radius': 4 },
  line:  { 'line-color': '#000', 'line-width': 1.5 },
  fill:  { 'fill-color': '#000', 'fill-opacity': 0, 'fill-outline-color': '#000' },
};

// ============================================
// 状态
// ============================================

const layerState = {
  categories: { ne: [], world: [], china: [], user: [] },
  checked: new Set(),      // Set of "source:category" 字符串
  chinaYear: 750,
  worldYear: 117,
  mapReady: false,
};

let mapInstance = null;

// 框选状态（阶段6）
let currentBbox = null;   // null 或 [min_lng, min_lat, max_lng, max_lat]
let bboxOverlay = null;   // 框选覆盖层 div
let bboxDragging = false; // 正在右键画框
let bboxMoving = false;   // 正在左键移动框
let bboxStartPx = null;   // 画框起点（像素坐标，相对 map 容器）
let bboxMoveStart = null; // 移动起点快照
var loadingCount = 0;      // 当前正在加载的图层数

// ===== 状态机 =====
const BboxState = {
  IDLE: 'IDLE',
  DRAWING: 'DRAWING',
  SETTLED: 'SETTLED',
  MOVING: 'MOVING',
  LOADING: 'LOADING',
};
let bboxState = BboxState.IDLE;

/** 合法性校验：当前状态能否转移到目标状态 */
function isTransitionAllowed(cur, next) {
  var rules = {
    'IDLE->DRAWING': true,
    'DRAWING->SETTLED': true,
    'DRAWING->IDLE': true,
    'SETTLED->MOVING': true,
    'SETTLED->DRAWING': true,
    'SETTLED->IDLE': true,
    'SETTLED->LOADING': true,
    'SETTLED->SETTLED': true,
    'MOVING->SETTLED': true,
    'MOVING->IDLE': true,
    'LOADING->SETTLED': true,
  };
  return !!rules[cur + '->' + next];
}

/**
 * 状态机转移函数。校验合法性，合法则转移并执行副作用。
 * @param {string} newState - 目标状态
 * @param {object} ctx - 上下文，包含 onEnter 回调
 * @returns {boolean} 是否转移成功
 */
function transition(newState, ctx) {
  var cur = bboxState;
  if (!isTransitionAllowed(cur, newState)) {
    console.warn('[state] 非法转移:', cur, '->', newState, '（拒绝）');
    return false;
  }
  console.log('[state] 转移:', cur, '->', newState);
  bboxState = newState;
  if (ctx && ctx.onEnter) ctx.onEnter();
  return true;
}

// ============================================
// tile:// 协议拦截（阶段2，不变）
// ============================================

maplibregl.addProtocol('tile', async (params, abortController) => {
  const clean = params.url.replace('tile://', '').replace(/\.jpg$|.png$/, '');
  const parts = clean.split('/');
  if (parts.length < 3) {
    console.error('[map] tile URL 解析失败:', params.url);
    throw new Error('bad tile url: ' + params.url);
  }
  const z = parseInt(parts[0], 10);
  const x = parseInt(parts[1], 10);
  const y = parseInt(parts[2], 10);
  console.log('[map] 拦截瓦片请求 z=' + z + ' x=' + x + ' y=' + y);

  let bytes;
  try {
    const arr = await invoke('get_tile', { z, x, y });
    if (!arr || arr.length === 0) {
      console.warn('[map] Rust 返回空瓦片 z=' + z + ' x=' + x + ' y=' + y);
      throw new Error('empty tile');
    }
    bytes = new Uint8Array(arr);
  } catch (e) {
    console.error('[map] get_tile 调用失败 z=' + z + ' x=' + x + ' y=' + y + ':', e);
    throw e;
  }
  console.log('[map] 瓦片返回 ' + bytes.length + ' 字节 z=' + z + ' x=' + x + ' y=' + y);
  return { data: bytes.buffer };
});

// ============================================
// 状态/错误提示
// ============================================

function showStatus(msg) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-info';
    box.textContent = msg;
  }
  console.log('[map]', msg);
}

function showError(err) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-error';
    box.textContent = '错误: ' + err;
  }
  console.error('[map]', err);
}

function hideOverlay() {
  var overlay = document.getElementById('status-overlay');
  if (overlay) {
    overlay.style.display = 'none';
  }
}

// ============================================
// 地图初始化
// ============================================

function buildMapStyle() {
  return {
    version: 8,
    sources: {
      'tiles': {
        type: 'raster',
        tiles: ['tile://{z}/{x}/{y}'],
        tileSize: 256,
        attribution: 'ArcGIS World Shaded Relief'
      }
    },
    layers: [{
      id: 'tiles-layer',
      type: 'raster',
      source: 'tiles',
      minzoom: 0,
      maxzoom: 16
    }]
  };
}

function initMap() {
  showStatus('正在初始化地图...');
  try {
    mapInstance = new maplibregl.Map({
      container: 'map',
      style: buildMapStyle(),
      center: [0, 20],
      zoom: 2
    });

    mapInstance.on('load', function() {
      layerState.mapReady = true;
      showStatus('地图加载完成');
      setTimeout(hideOverlay, 1000);
      initBboxInteraction();

      mapInstance.on('moveend', function() {
        if (currentBbox !== null) {
          recalcBboxFromOverlay();
        }
      });
    });

    mapInstance.on('error', function(e) {
      var msg = e.error ? e.error.message : JSON.stringify(e);
      showError('地图错误: ' + msg);
    });
  } catch (e) {
    showError('地图初始化失败: ' + (e.message || e));
  }
}

// ============================================
// 图源切换（阶段2，不变）
// ============================================

async function switchSource() {
  let current = '';
  try {
    current = await invoke('get_tile_source');
  } catch (e) {
    console.error('[map] 读取当前图源失败:', e);
  }
  const input = window.prompt(
    '输入新图源 URL 模板（支持 {z}/{x}/{y} 或 {z}/{y}/{x} 占位符）',
    current
  );
  if (input === null) return;
  if (input.trim() === '') {
    showError('图源 URL 不能为空');
    return;
  }
  try {
    await invoke('set_tile_source', { url: input.trim() });
    showStatus('图源已切换，重载地图...');
    if (mapInstance) {
      mapInstance.remove();
    }
    initMap();
  } catch (e) {
    showError('切换图源失败: ' + e);
  }
}

// ============================================
// 阶段5：图层管理
// ============================================

/**
 * 加载图层分类清单
 * invoke('get_layer_categories') → { china: [...], world: [...], user: [] }
 */
async function loadLayerCategories() {
  try {
    console.log('[map] 正在加载图层分类...');
    const result = await invoke('get_layer_categories');
    layerState.categories = result;
    console.log('[map] 图层分类加载完成:', result);
    renderLayerPanel();
  } catch (e) {
    console.error('[map] 加载图层分类失败:', e);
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

/** 渲染单个板块的图层列表（两列复选框） */
function renderLayers(containerId, layers) {
  const container = document.getElementById(containerId);
  if (!container) return;
  container.innerHTML = '';

  if (!layers || layers.length === 0) return;

  layers.forEach(function(layer) {
    const layerId = layer.source + ':' + layer.id;
    const div = document.createElement('div');
    div.className = 'layer-item';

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
    if (bboxState === BboxState.LOADING) {
      console.warn('[state] LOADING中，拒绝勾选:', layerId);
      syncCheckboxUI(layerId, false);
      return;
    }

    const lookup = findLayerInfo(layer.source, layer.id);
    const period = (lookup && layer.filtered) ? getPeriod(lookup.board) : null;
    const effectiveBbox = currentBbox || [-180, -90, 180, 90];

    try {
      await addMapLayer(layerId, layer.source, layer.id, period, effectiveBbox);
      layerState.checked.add(layerId);
      console.log('[map] 图层已添加:', layerId, 'period:', period);
    } catch (e) {
      console.error('[map] 添加图层失败:', layerId, e);
      syncCheckboxUI(layerId, false);
    }
  } else {
    // 取消勾选：从地图移除
    removeMapLayer(layerId);
    layerState.checked.delete(layerId);
    console.log('[map] 图层已移除:', layerId);
  }
}

/** 同步复选框 UI（失败时回退状态） */
function syncCheckboxUI(layerId, checked) {
  const cb = document.getElementById('chk-' + layerId);
  if (cb) cb.checked = checked;
}

/** 显示框选区加载提示 */
function showBboxLoading() {
  loadingCount++;
  if (loadingCount === 1) {
    transition(BboxState.LOADING);
    if (bboxOverlay && bboxOverlay.style.display !== 'none') {
      var hint = document.getElementById('bbox-loading-hint');
      if (!hint) {
        hint = document.createElement('div');
        hint.id = 'bbox-loading-hint';
        bboxOverlay.appendChild(hint);
      }
      hint.textContent = '加载中...';
      hint.style.display = 'block';
    }
  }
}

/** 隐藏框选区加载提示 */
function hideBboxLoading() {
  if (loadingCount > 0) loadingCount--;
  if (loadingCount === 0) {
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
  console.log('[map] 正在加载图层数据:', layerId, 'period:', period, 'bbox:', bbox);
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

    mapInstance.addSource(layerId, { type: 'geojson', data: geojson });
    mapInstance.addLayer({
      id: layerId,
      type: layerType,
      source: layerId,
      paint: PAINT_DEFAULTS[layerType],
    });
    // fill-opacity=0 时整个 fill 图层不渲染，额外加 line 图层描边以显示多边形边界
    if (layerType === 'fill') {
      mapInstance.addLayer({
        id: layerId + ':outline',
        type: 'line',
        source: layerId,
        paint: PAINT_DEFAULTS.line,
      });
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
    if (mapInstance.getLayer(layerId + ':outline')) {
      mapInstance.removeLayer(layerId + ':outline');
    }
    if (mapInstance.getLayer(layerId)) {
      mapInstance.removeLayer(layerId);
    }
    if (mapInstance.getSource(layerId)) {
      mapInstance.removeSource(layerId);
    }
  } catch (e) {
    console.error('[map] 移除图层异常:', layerId, e);
  }
}

/**
 * 刷新某板块所有已勾选的 filtered 图层
 * 用户改年份时触发：先 remove 再 add（新 period）
 */
async function refreshFilteredLayers(board) {
  const year = getPeriod(board);
  const effectiveBbox = currentBbox || [-180, -90, 180, 90];
  console.log('[map] 刷新板块', board, '年份:', year, 'bbox:', effectiveBbox);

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
      console.log('[map] 图层已刷新:', layerId);
    } catch (e) {
      console.error('[map] 刷新图层失败:', layerId, e);
    }
  }
}

// ============================================
// 时期选择器交互
// ============================================

function bindPeriodSelectors() {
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
      console.log('[map] 中国朝代切换:', this.options[this.selectedIndex].text, '年份:', layerState.chinaYear);
      refreshFilteredLayers('china');
    }
  });

  // 中国：手动改年份 → 清空朝代下拉（回到占位项）
  chinaYearInput.addEventListener('input', function() {
    layerState.chinaYear = parseInt(this.value, 10) || 0;
    chinaDynastySelect.value = '';
    console.log('[map] 中国年份手动修改:', layerState.chinaYear);
    refreshFilteredLayers('china');
  });

  // 世界：选时期 → 自动填代表年份
  worldEraSelect.addEventListener('change', function() {
    const val = this.value;
    if (val !== '') {
      worldYearInput.value = val;
      layerState.worldYear = parseInt(val, 10);
      console.log('[map] 世界时期切换:', this.options[this.selectedIndex].text, '年份:', layerState.worldYear);
      refreshFilteredLayers('world');
    }
  });

  // 世界：手动改年份 → 清空时期下拉（回到占位项）
  worldYearInput.addEventListener('input', function() {
    layerState.worldYear = parseInt(this.value, 10) || 0;
    worldEraSelect.value = '';
    console.log('[map] 世界年份手动修改:', layerState.worldYear);
    refreshFilteredLayers('world');
  });
}

// ============================================
// 折叠面板交互
// ============================================

function bindSectionToggles() {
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
// 框选交互（阶段6）
// ============================================

function initBboxInteraction() {
  var mapContainer = document.getElementById('map');

  // 创建框选覆盖层 div
  bboxOverlay = document.createElement('div');
  bboxOverlay.id = 'bbox-selection';
  mapContainer.style.position = 'relative';
  mapContainer.appendChild(bboxOverlay);

  // 禁用右键菜单
  mapContainer.addEventListener('contextmenu', function(e) {
    e.preventDefault();
  });

  // 鼠标按下（capture phase，拦截 MapLibre）
  mapContainer.addEventListener('mousedown', function(e) {
    if (bboxState === BboxState.LOADING) return;

    if (e.button === 2) {
      // 右键：开始画框
      e.preventDefault();
      e.stopPropagation();
      if (!transition(BboxState.DRAWING, {onEnter: function(){ bboxDragging = true; clearAllCheckedLayers(); }})) return;
      var rect = mapContainer.getBoundingClientRect();
      bboxStartPx = { x: e.clientX - rect.left, y: e.clientY - rect.top };
      bboxOverlay.style.left = bboxStartPx.x + 'px';
      bboxOverlay.style.top = bboxStartPx.y + 'px';
      bboxOverlay.style.width = '0';
      bboxOverlay.style.height = '0';
      bboxOverlay.style.display = 'block';
    } else if (e.button === 0 && currentBbox) {
      // 左键：检查是否在框内（移动框）
      var rect = mapContainer.getBoundingClientRect();
      var px = e.clientX - rect.left;
      var py = e.clientY - rect.top;
      var boxLeft = parseFloat(bboxOverlay.style.left);
      var boxTop = parseFloat(bboxOverlay.style.top);
      var w = parseFloat(bboxOverlay.style.width);
      var h = parseFloat(bboxOverlay.style.height);

      if (w > 3 && h > 3 &&
          px >= boxLeft && px <= boxLeft + w &&
          py >= boxTop && py <= boxTop + h) {
        e.preventDefault();
        e.stopPropagation();
        if (!transition(BboxState.MOVING, {onEnter: function(){
          bboxMoving = true;
          bboxMoveStart = {
            mouseX: e.clientX,
            mouseY: e.clientY,
            boxLeft: boxLeft,
            boxTop: boxTop
          };
        }})) return;
      }
    }
  }, true);

  // 鼠标移动
  document.addEventListener('mousemove', function(e) {
    if (bboxDragging && bboxStartPx) {
      var rect = mapContainer.getBoundingClientRect();
      var curX = e.clientX - rect.left;
      var curY = e.clientY - rect.top;
      bboxOverlay.style.left = Math.min(bboxStartPx.x, curX) + 'px';
      bboxOverlay.style.top = Math.min(bboxStartPx.y, curY) + 'px';
      bboxOverlay.style.width = Math.abs(curX - bboxStartPx.x) + 'px';
      bboxOverlay.style.height = Math.abs(curY - bboxStartPx.y) + 'px';
    } else if (bboxMoving && bboxMoveStart) {
      var dx = e.clientX - bboxMoveStart.mouseX;
      var dy = e.clientY - bboxMoveStart.mouseY;
      bboxOverlay.style.left = (bboxMoveStart.boxLeft + dx) + 'px';
      bboxOverlay.style.top = (bboxMoveStart.boxTop + dy) + 'px';
    }
  });

  // 鼠标释放
  document.addEventListener('mouseup', function(e) {
    if (bboxDragging && e.button === 2) {
      bboxDragging = false;
      finalizeBbox(mapContainer);
    } else if (bboxMoving && e.button === 0) {
      transition(BboxState.SETTLED, {onEnter: function(){
        bboxMoving = false;
        bboxMoveStart = null;
        finalizeBbox(mapContainer);
      }});
    }
  });

  // ESC 清除框选
  document.addEventListener('keydown', function(e) {
    if (bboxState === BboxState.LOADING) return;
    if (e.key === 'Escape' && currentBbox !== null) {
      transition(BboxState.IDLE, {onEnter: clearBboxSelection});
    }
  });

  console.log('[map] 框选交互已初始化');
}

/** 根据框选区div当前像素位置，重新计算其覆盖的地理bbox */
function recalcBboxFromOverlay() {
  if (!bboxOverlay || bboxOverlay.style.display === 'none') return;
  var left = parseFloat(bboxOverlay.style.left);
  var top = parseFloat(bboxOverlay.style.top);
  var width = parseFloat(bboxOverlay.style.width);
  var height = parseFloat(bboxOverlay.style.height);
  if (isNaN(left) || isNaN(top) || isNaN(width) || isNaN(height)) return;
  if (width < 3 || height < 3) return;

  var topLeft = mapInstance.unproject([left, top]);
  var bottomRight = mapInstance.unproject([left + width, top + height]);
  currentBbox = [
    Math.min(topLeft.lng, bottomRight.lng),
    Math.min(topLeft.lat, bottomRight.lat),
    Math.max(topLeft.lng, bottomRight.lng),
    Math.max(topLeft.lat, bottomRight.lat)
  ];
  console.log('[map] 画布移动后重算bbox:', currentBbox);
}

function finalizeBbox(mapContainer) {
  var left = parseFloat(bboxOverlay.style.left);
  var top = parseFloat(bboxOverlay.style.top);
  var width = parseFloat(bboxOverlay.style.width);
  var height = parseFloat(bboxOverlay.style.height);

  if (width < 3 && height < 3) {
    transition(BboxState.IDLE, {onEnter: clearBboxSelection});
    return;
  }

  var topLeft = mapInstance.unproject([left, top]);
  var bottomRight = mapInstance.unproject([left + width, top + height]);

  currentBbox = [
    Math.min(topLeft.lng, bottomRight.lng),
    Math.min(topLeft.lat, bottomRight.lat),
    Math.max(topLeft.lng, bottomRight.lng),
    Math.max(topLeft.lat, bottomRight.lat)
  ];

  console.log('[map] 框选确定 bbox:', currentBbox);
  transition(BboxState.SETTLED, {onEnter: function(){ applyBboxCheckboxState(); }});
  refreshVisibleCheckedLayers();
}

/** 框选变化后刷新所有已勾选的图层（NE/世界/中国，不论 filtered） */
function refreshVisibleCheckedLayers() {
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

  var effectiveBbox = currentBbox || [-180, -90, 180, 90];

  for (var i = 0; i < toRefresh.length; i++) {
    var item = toRefresh[i];
    var year = getPeriod(item.board);
    removeMapLayer(item.layerId);
    addMapLayer(item.layerId, item.source, item.category, year, effectiveBbox)
      .catch(function(e) {
        console.error('[map] 框选后刷新图层失败:', e);
      });
  }
}

/** ESC 清除框选 */
function clearBboxSelection() {
  if (bboxOverlay) {
    bboxOverlay.style.display = 'none';
  }
  currentBbox = null;
  loadingCount = 0;
  applyBboxCheckboxState();
  clearAllCheckedLayers();
  console.log('[map] 框选已清除');
}

/** 清空所有已勾选图层：卸载地图图层 + 清空checked集合 + 取消复选框UI */
function clearAllCheckedLayers() {
  for (var layerId of layerState.checked) {
    removeMapLayer(layerId);
    syncCheckboxUI(layerId, false);
    console.log('[map] 已清空勾选图层:', layerId);
  }
  layerState.checked.clear();
}

/** 控制 NE/世界/中国板块复选框的 disabled 状态 */
function applyBboxCheckboxState() {
  var disabled = currentBbox === null;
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

// ============================================
// 菜单绑定
// ============================================

function bindMenu() {
  const btn = document.getElementById('btn-switch-source');
  if (btn) {
    btn.addEventListener('click', switchSource);
  } else {
    console.error('[map] 未找到 #btn-switch-source 按钮');
  }
}

// ============================================
// 主入口
// ============================================

(function main() {
  showStatus('正在初始化...');

  if (typeof maplibregl === 'undefined') {
    showError('MapLibre GL 库未加载，请检查 maplibre-gl.js 是否存在');
    return;
  }
  if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
    showError('Tauri invoke 不可用，检查 tauri.conf.json withGlobalTauri');
    return;
  }

  showStatus('MapLibre + Tauri 就绪，正在加载地图...');
  bindMenu();
  bindPeriodSelectors();
  bindSectionToggles();
  initMap();
  loadLayerCategories();
})();
