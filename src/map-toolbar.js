import * as logger from './logger.js';

// 工具栏 + 标注 + 测距 + 测面积模块

import { state, formatArea, formatDistance } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 测量标签 DOM 元素（模块级引用）
// ============================================

var _distLabelEl = null;
var _distMoveHandler = null;
var _areaLabelEl = null;
var _areaMoveHandler = null;
var _circleLabelEl = null;
var _circleMoveHandler = null;

/** 创建测量标签 DOM 元素，挂到 #map 下 */
function createMeasureLabel() {
  var mapContainer = document.getElementById('map');
  var el = document.createElement('div');
  el.className = 'measure-label';
  mapContainer.appendChild(el);
  return el;
}

// ============================================
// 右侧工具栏
// ============================================

export function setTool(tool) {
  // 切换工具时清除测距临时显示
  if (state.currentTool === 'measure_dist' && tool !== 'measure_dist') {
    clearMeasureDist();
  }
  // 切换工具时清除测面积临时显示
  if (state.currentTool === 'measure_area' && tool !== 'measure_area') {
    clearMeasureArea();
  }
  // 切换工具时清除测圆临时显示
  if (state.currentTool === 'circle' && tool !== 'circle') {
    clearMeasureCircle();
  }
  state.currentTool = tool;
  document.querySelectorAll('.tool-btn').forEach(function(btn) {
    btn.classList.toggle('active', btn.getAttribute('data-tool') === tool);
  });
  // 标注模式下显示清空按钮
  var clearBtn = document.getElementById('btn-clear-annotations');
  if (clearBtn) clearBtn.style.display = (tool === 'annotate') ? '' : 'none';
}

export function initToolbar() {
  document.querySelectorAll('.tool-btn').forEach(function(btn) {
    btn.addEventListener('click', function() {
      setTool(this.getAttribute('data-tool'));
    });
  });
  // 清空标注按钮
  var clearBtn = document.getElementById('btn-clear-annotations');
  if (clearBtn) {
    clearBtn.addEventListener('click', function() {
      if (state.annotations.length === 0) return;
      if (confirm('确定清空所有标注？')) {
        clearAllAnnotations();
      }
    });
  }
}

// ============================================
// 文本标注工具
// ============================================

/** 创建标注 DOM 元素：白底黑字圆角标签 + 下方小三角箭头 */
function createAnnotationEl(text) {
  var wrapper = document.createElement('div');
  wrapper.style.cssText = 'display:inline-flex;flex-direction:column;align-items:center;filter:drop-shadow(0 1px 3px rgba(0,0,0,0.2));cursor:pointer;';

  var label = document.createElement('div');
  label.className = 'annotation-label';
  label.style.cssText = 'background:#fff;color:#222;padding:3px 8px;border-radius:4px;font-size:12px;line-height:1.4;white-space:nowrap;font-family:system-ui,-apple-system,sans-serif;';
  label.textContent = text;

  var arrow = document.createElement('div');
  arrow.style.cssText = 'width:0;height:0;border-left:5px solid transparent;border-right:5px solid transparent;border-top:5px solid #fff;';

  wrapper.appendChild(label);
  wrapper.appendChild(arrow);
  return wrapper;
}

/** 在指定经纬度创建标注并加入数组 */
function createAnnotation(lng, lat, text) {
  var el = createAnnotationEl(text);

  var marker = new maplibregl.Marker({ element: el, anchor: 'bottom' })
    .setLngLat([lng, lat])
    .addTo(state.mapInstance);

  var ann = { lng: lng, lat: lat, text: text, marker: marker };

  // 右键菜单：编辑或删除
  el.addEventListener('contextmenu', function(e) {
    e.preventDefault();
    e.stopPropagation();
    var edit = confirm('编辑还是删除？\n\n确定 = 编辑\n取消 = 删除');
    if (edit) {
      var newText = prompt('输入新文本：', ann.text);
      if (newText !== null && newText.trim() !== '') {
        ann.text = newText.trim();
        el.querySelector('.annotation-label').textContent = ann.text;
        saveAnnotations();
      }
    } else {
      marker.remove();
      var idx = state.annotations.indexOf(ann);
      if (idx !== -1) state.annotations.splice(idx, 1);
      saveAnnotations();
    }
  });

  state.annotations.push(ann);
}

/** 将标注数组持久化为 GeoJSON 并调用后端保存 */
function saveAnnotations() {
  var features = state.annotations.map(function(ann) {
    return {
      type: 'Feature',
      geometry: {
        type: 'Point',
        coordinates: [ann.lng, ann.lat]
      },
      properties: {
        text: ann.text
      }
    };
  });

  var geojson = {
    type: 'FeatureCollection',
    features: features
  };

  invoke('save_annotations', { content: JSON.stringify(geojson) })
    .catch(function(e) {
      logger.error('[map] 保存标注失败:', e);
    });
}

/** 清空所有标注并持久化 */
function clearAllAnnotations() {
  state.annotations.forEach(function(ann) {
    ann.marker.remove();
  });
  state.annotations = [];
  saveAnnotations();
  logger.info('[map] 已清空所有标注');
}

/** 启动时从后端加载已有标注 */
export async function loadAnnotationsOnStart() {
  try {
    var geojsonStr = await invoke('load_annotations');
    if (!geojsonStr) return;

    var geojson = JSON.parse(geojsonStr);
    if (!geojson.features || !geojson.features.length) return;

    geojson.features.forEach(function(feature) {
      if (feature.geometry && feature.geometry.type === 'Point' &&
          feature.properties && feature.properties.text) {
        var coords = feature.geometry.coordinates;
        createAnnotation(coords[0], coords[1], feature.properties.text);
      }
    });

    logger.info('[map] 已加载 ' + state.annotations.length + ' 个标注');
  } catch (e) {
    logger.error('[map] 加载标注失败:', e);
  }
}

/** 初始化标注工具的交互：单击判定（mousedown/mouseup < 5px 视为单击） */
export function initAnnotateInteraction() {
  var mapContainer = document.getElementById('map');

  // mousedown：记录起点（仅标注模式 + 左键）
  mapContainer.addEventListener('mousedown', function(e) {
    if (state.currentTool !== 'annotate' || e.button !== 0) return;
    state.annotateMouseDownPos = { x: e.clientX, y: e.clientY };
  }, true);

  // mouseup：移动 < 5 像素视为单击，触发标注
  document.addEventListener('mouseup', function(e) {
    if (state.currentTool !== 'annotate' || e.button !== 0) return;
    if (!state.annotateMouseDownPos) return;

    var dx = e.clientX - state.annotateMouseDownPos.x;
    var dy = e.clientY - state.annotateMouseDownPos.y;
    var dist = Math.sqrt(dx * dx + dy * dy);
    state.annotateMouseDownPos = null;

    if (dist < 5) {
      handleAnnotateClick(e);
    }
  });
}

/** 处理标注单击：弹输入框，创建标注 */
function handleAnnotateClick(e) {
  if (!state.mapInstance) return;

  var text = prompt('输入标注文本：');
  if (text === null || text.trim() === '') return;
  text = text.trim();

  var rect = document.getElementById('map').getBoundingClientRect();
  var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
  var lngLat = state.mapInstance.unproject(point);

  createAnnotation(lngLat.lng, lngLat.lat, text);
  saveAnnotations();
}

// ============================================
// 两点测距工具
// ============================================

/** 清除测距临时图层、DOM标签和状态 */
export function clearMeasureDist() {
  if (!state.mapInstance) return;
  state.measureDistPoints = [];

  ['measure_dist-line', 'measure_dist-points'].forEach(function(id) {
    if (state.mapInstance.getLayer(id)) {
      state.mapInstance.removeLayer(id);
    }
  });
  if (state.mapInstance.getSource('measure_dist-source')) {
    state.mapInstance.removeSource('measure_dist-source');
  }

  // 移除 DOM 标签
  if (_distLabelEl) {
    _distLabelEl.remove();
    _distLabelEl = null;
  }
  if (_distMoveHandler) {
    state.mapInstance.off('move', _distMoveHandler);
    _distMoveHandler = null;
  }

  logger.info('[map] 测距已清除');
}

/** 构建测距 GeoJSON FeatureCollection（仅 points + line，不含 label） */
function buildMeasureDistGeoJSON() {
  var features = [];

  state.measureDistPoints.forEach(function(p) {
    features.push({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [p.lng, p.lat] },
      properties: { role: 'point' }
    });
  });

  if (state.measureDistPoints.length === 2) {
    features.push({
      type: 'Feature',
      geometry: {
        type: 'LineString',
        coordinates: state.measureDistPoints.map(function(p) { return [p.lng, p.lat]; })
      },
      properties: { role: 'line' }
    });
  }

  return { type: 'FeatureCollection', features: features };
}

/** 创建/更新测距 DOM 标签的位置和文字 */
function updateDistLabel(text) {
  if (!state.mapInstance || state.measureDistPoints.length < 2) return;

  // 创建标签 DOM（仅首次）
  if (!_distLabelEl) {
    _distLabelEl = createMeasureLabel();
    _distMoveHandler = function() { updateDistLabelPosition(); };
    state.mapInstance.on('move', _distMoveHandler);
  }

  _distLabelEl.textContent = text || '';
  _distLabelEl.style.display = text ? '' : 'none';
  updateDistLabelPosition();
}

/** 用 project() 将中点经纬度转屏幕坐标，更新 DOM 位置 */
function updateDistLabelPosition() {
  if (!_distLabelEl || state.measureDistPoints.length < 2) return;
  var p0 = state.mapInstance.project(state.measureDistPoints[0]);
  var p1 = state.mapInstance.project(state.measureDistPoints[1]);
  _distLabelEl.style.left = ((p0.x + p1.x) / 2) + 'px';
  _distLabelEl.style.top = ((p0.y + p1.y) / 2) + 'px';
}

/** 更新或创建测距图层（仅 points + line） */
function updateMeasureDistSource() {
  if (!state.mapInstance) return;

  var geojson = buildMeasureDistGeoJSON();

  if (state.mapInstance.getSource('measure_dist-source')) {
    state.mapInstance.getSource('measure_dist-source').setData(geojson);
  } else {
    state.mapInstance.addSource('measure_dist-source', { type: 'geojson', data: geojson });

    state.mapInstance.addLayer({
      id: 'measure_dist-points',
      type: 'circle',
      source: 'measure_dist-source',
      filter: ['==', ['get', 'role'], 'point'],
      paint: {
        'circle-color': '#e63946',
        'circle-radius': 6,
        'circle-stroke-color': '#fff',
        'circle-stroke-width': 2
      }
    });

    state.mapInstance.addLayer({
      id: 'measure_dist-line',
      type: 'line',
      source: 'measure_dist-source',
      filter: ['==', ['get', 'role'], 'line'],
      paint: {
        'line-color': '#e63946',
        'line-width': 2.5,
        'line-dasharray': [3, 2]
      }
    });
  }
}

/** 处理测距单击 */
async function handleMeasureDistClick(e) {
  if (!state.mapInstance) return;

  var rect = document.getElementById('map').getBoundingClientRect();
  var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
  var lngLat = state.mapInstance.unproject(point);

  if (state.measureDistPoints.length === 0) {
    // 第1次点击：存起点，画圆点
    state.measureDistPoints.push({ lng: lngLat.lng, lat: lngLat.lat });
    updateMeasureDistSource();
    logger.info('[map] 测距起点:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
  } else if (state.measureDistPoints.length === 1) {
    // 第2次点击：存终点，画连线，调后端算距离
    state.measureDistPoints.push({ lng: lngLat.lng, lat: lngLat.lat });
    updateMeasureDistSource();

    try {
      var a = state.measureDistPoints[0];
      var b = state.measureDistPoints[1];
      var meters = await invoke('haversine_distance', { a: [a.lng, a.lat], b: [b.lng, b.lat] });
      updateDistLabel(formatDistance(meters));
      logger.info('[map] 测距结果:', formatDistance(meters));
    } catch (err) {
      logger.error('[map] 测距计算失败:', err);
    }
  } else {
    // 第3次点击：清除上次结果，重新开始
    clearMeasureDist();
    state.measureDistPoints.push({ lng: lngLat.lng, lat: lngLat.lat });
    updateMeasureDistSource();
    logger.info('[map] 测距重新开始，起点:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
  }
}

/** 初始化测距工具的交互：单击判定（mousedown/mouseup < 5px 视为单击） */
export function initMeasureDistInteraction() {
  var mapContainer = document.getElementById('map');

  mapContainer.addEventListener('mousedown', function(e) {
    if (state.currentTool !== 'measure_dist' || e.button !== 0) return;
    state.measureDistMouseDownPos = { x: e.clientX, y: e.clientY };
  }, true);

  document.addEventListener('mouseup', function(e) {
    if (state.currentTool !== 'measure_dist' || e.button !== 0) return;
    if (!state.measureDistMouseDownPos) return;

    var dx = e.clientX - state.measureDistMouseDownPos.x;
    var dy = e.clientY - state.measureDistMouseDownPos.y;
    var dist = Math.sqrt(dx * dx + dy * dy);
    state.measureDistMouseDownPos = null;

    if (dist < 5) {
      handleMeasureDistClick(e);
    }
  });

  logger.info('[map] 测距交互已初始化');
}

// ============================================
// 多边形测面积工具
// ============================================

/** 清除测面积临时图层、DOM标签和状态 */
export function clearMeasureArea() {
  if (!state.mapInstance) return;
  state.measureAreaPoints = [];
  state.measureAreaMouseDownPos = null;

  ['measure_area-fill', 'measure_area-line', 'measure_area-points'].forEach(function(id) {
    if (state.mapInstance.getLayer(id)) {
      state.mapInstance.removeLayer(id);
    }
  });
  if (state.mapInstance.getSource('measure_area-source')) {
    state.mapInstance.removeSource('measure_area-source');
  }

  // 移除 DOM 标签
  if (_areaLabelEl) {
    _areaLabelEl.remove();
    _areaLabelEl = null;
  }
  if (_areaMoveHandler) {
    state.mapInstance.off('move', _areaMoveHandler);
    _areaMoveHandler = null;
  }

  logger.info('[map] 测面积已清除');
}

/** 计算多边形重心（用于放置面积标签） */
function calcPolygonCentroid(points) {
  var lngSum = 0, latSum = 0;
  points.forEach(function(p) {
    lngSum += p.lng;
    latSum += p.lat;
  });
  return { lng: lngSum / points.length, lat: latSum / points.length };
}

/** 构建测面积 GeoJSON FeatureCollection（开放折线，含起点高亮） */
function buildMeasureAreaGeoJSON() {
  var features = [];

  state.measureAreaPoints.forEach(function(p, i) {
    features.push({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [p.lng, p.lat] },
      properties: { role: i === 0 ? 'start-point' : 'point' }
    });
  });

  // 折线（≥2个点时画线段连接所有点，未闭合）
  if (state.measureAreaPoints.length >= 2) {
    features.push({
      type: 'Feature',
      geometry: {
        type: 'LineString',
        coordinates: state.measureAreaPoints.map(function(p) { return [p.lng, p.lat]; })
      },
      properties: { role: 'line' }
    });
  }

  return { type: 'FeatureCollection', features: features };
}

/** 构建闭合后的 GeoJSON（含填充，含起点高亮） */
function buildMeasureAreaClosedGeoJSON() {
  var features = [];

  // 顶点圆点（第一个点用 start-point 角色）
  state.measureAreaPoints.forEach(function(p, i) {
    features.push({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [p.lng, p.lat] },
      properties: { role: i === 0 ? 'start-point' : 'point' }
    });
  });

  // 闭合折线：首尾相连
  var coords = state.measureAreaPoints.map(function(p) { return [p.lng, p.lat]; });
  coords.push(coords[0]); // 闭合
  features.push({
    type: 'Feature',
    geometry: { type: 'LineString', coordinates: coords },
    properties: { role: 'line' }
  });

  // 填充多边形
  features.push({
    type: 'Feature',
    geometry: {
      type: 'Polygon',
      coordinates: [coords]
    },
    properties: { role: 'fill' }
  });

  return { type: 'FeatureCollection', features: features };
}

/** 创建/更新测面积 DOM 标签的位置和文字 */
function updateAreaLabel(text) {
  if (!state.mapInstance || state.measureAreaPoints.length < 3) return;

  // 创建标签 DOM（仅首次）
  if (!_areaLabelEl) {
    _areaLabelEl = createMeasureLabel();
    _areaMoveHandler = function() { updateAreaLabelPosition(); };
    state.mapInstance.on('move', _areaMoveHandler);
  }

  _areaLabelEl.textContent = text || '';
  _areaLabelEl.style.display = text ? '' : 'none';
  updateAreaLabelPosition();
}

/** 用 project() 将重心经纬度转屏幕坐标，更新 DOM 位置 */
function updateAreaLabelPosition() {
  if (!_areaLabelEl || state.measureAreaPoints.length < 3) return;
  var centroid = calcPolygonCentroid(state.measureAreaPoints);
  var p = state.mapInstance.project(centroid);
  _areaLabelEl.style.left = p.x + 'px';
  _areaLabelEl.style.top = p.y + 'px';
}

/** 更新或创建测面积图层（仅 points + line + fill，不含 label） */
function updateMeasureAreaSource(isClosed) {
  if (!state.mapInstance) return;

  var geojson = isClosed ? buildMeasureAreaClosedGeoJSON() : buildMeasureAreaGeoJSON();

  if (state.mapInstance.getSource('measure_area-source')) {
    state.mapInstance.getSource('measure_area-source').setData(geojson);
  } else {
    state.mapInstance.addSource('measure_area-source', { type: 'geojson', data: geojson });

    // 顶点圆点（起点绿色大圆，其余红色小圆）
    state.mapInstance.addLayer({
      id: 'measure_area-points',
      type: 'circle',
      source: 'measure_area-source',
      filter: ['any', ['==', ['get', 'role'], 'point'], ['==', ['get', 'role'], 'start-point']],
      paint: {
        'circle-color': ['match', ['get', 'role'], 'start-point', '#22c55e', '#e63946'],
        'circle-radius': ['match', ['get', 'role'], 'start-point', 8, 4],
        'circle-stroke-color': '#fff',
        'circle-stroke-width': 2
      }
    });

    // 连线
    state.mapInstance.addLayer({
      id: 'measure_area-line',
      type: 'line',
      source: 'measure_area-source',
      filter: ['==', ['get', 'role'], 'line'],
      paint: {
        'line-color': '#e63946',
        'line-width': 2.5,
        'line-dasharray': [3, 2]
      }
    });

    // 填充（仅闭合后可见）
    state.mapInstance.addLayer({
      id: 'measure_area-fill',
      type: 'fill',
      source: 'measure_area-source',
      filter: ['==', ['get', 'role'], 'fill'],
      paint: {
        'fill-color': '#e63946',
        'fill-opacity': 0.15
      }
    });
  }
}

/** 闭合多边形并计算面积（核心逻辑） */
async function closeMeasureArea() {
  if (!state.mapInstance) return;
  if (state.measureAreaPoints.length < 3) {
    logger.info('[map] 测面积：至少需要3个顶点');
    return;
  }

  try {
    var coords = state.measureAreaPoints.map(function(p) { return [p.lng, p.lat]; });
    var sqm = await invoke('polygon_area', { coords: coords });
    var areaText = formatArea(sqm);
    updateMeasureAreaSource(true);
    updateAreaLabel(areaText);
    logger.info('[map] 测面积结果:', areaText);
  } catch (err) {
    logger.error('[map] 测面积计算失败:', err);
  }
}

/** 处理测面积单击：添加顶点，或点到起点时闭合 */
async function handleMeasureAreaClick(e) {
  if (!state.mapInstance) return;

  var rect = document.getElementById('map').getBoundingClientRect();

  // ≥3 个顶点时，检测点击是否靠近起点
  if (state.measureAreaPoints.length >= 3) {
    var startScreenPt = state.mapInstance.project(state.measureAreaPoints[0]);
    var dx = e.clientX - rect.left - startScreenPt.x;
    var dy = e.clientY - rect.top - startScreenPt.y;
    var pixelDist = Math.sqrt(dx * dx + dy * dy);
    if (pixelDist < 15) {
      closeMeasureArea();
      return;
    }
  }

  var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
  var lngLat = state.mapInstance.unproject(point);

  // 添加顶点
  state.measureAreaPoints.push({ lng: lngLat.lng, lat: lngLat.lat });
  updateMeasureAreaSource(false);
  logger.info('[map] 测面积顶点 #' + state.measureAreaPoints.length + ':', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
}

/** 处理双击闭合多边形（备选方式） */
async function handleMeasureAreaDblClick(e) {
  if (!state.mapInstance) return;

  // 双击会先触发两次 mouseup，各自加了一个重复顶点，移除它们
  if (state.measureAreaPoints.length >= 2) {
    state.measureAreaPoints.splice(-2, 2);
    updateMeasureAreaSource(false);
  }

  // 阻止 dblclick 触发两次 mouseup/click
  e.preventDefault();
  e.stopPropagation();

  closeMeasureArea();
}

/** 初始化测面积工具的交互 */
export function initMeasureAreaInteraction() {
  var mapContainer = document.getElementById('map');

  // mousedown：记录起点（仅测面积模式 + 左键）
  mapContainer.addEventListener('mousedown', function(e) {
    if (state.currentTool !== 'measure_area' || e.button !== 0) return;
    state.measureAreaMouseDownPos = { x: e.clientX, y: e.clientY };
  }, true);

  // mouseup：移动 < 5 像素视为单击，触发添加顶点
  document.addEventListener('mouseup', function(e) {
    if (state.currentTool !== 'measure_area' || e.button !== 0) return;
    if (!state.measureAreaMouseDownPos) return;

    var dx = e.clientX - state.measureAreaMouseDownPos.x;
    var dy = e.clientY - state.measureAreaMouseDownPos.y;
    var dist = Math.sqrt(dx * dx + dy * dy);
    state.measureAreaMouseDownPos = null;

    if (dist < 5) {
      handleMeasureAreaClick(e);
    }
  });

  // 双击：闭合多边形（备选闭合方式）
  mapContainer.addEventListener('dblclick', function(e) {
    if (state.currentTool !== 'measure_area' || e.button !== 0) return;
    handleMeasureAreaDblClick(e);
  }, true);

  logger.info('[map] 测面积交互已初始化');
}

// ============================================
// 圆形测量工具
// ============================================

/** 清除测圆临时图层、DOM标签和状态 */
export function clearMeasureCircle() {
  if (!state.mapInstance) return;
  state.circleCenter = null;
  state.circleEdgePoint = null;
  state.circleMouseDownPos = null;

  ['measure_circle-fill', 'measure_circle-outline', 'measure_circle-radius-line', 'measure_circle-points'].forEach(function(id) {
    if (state.mapInstance.getLayer(id)) {
      state.mapInstance.removeLayer(id);
    }
  });
  if (state.mapInstance.getSource('measure_circle-source')) {
    state.mapInstance.removeSource('measure_circle-source');
  }

  // 移除 DOM 标签
  if (_circleLabelEl) {
    _circleLabelEl.remove();
    _circleLabelEl = null;
  }
  if (_circleMoveHandler) {
    state.mapInstance.off('move', _circleMoveHandler);
    _circleMoveHandler = null;
  }

  logger.info('[map] 测圆已清除');
}

/**
 * 用 haversine 公式计算从圆心出发、给定距离和方位角的点坐标
 * @param {number} lngDeg - 圆心经度（度）
 * @param {number} latDeg - 圆心纬度（度）
 * @param {number} d - 距离（米）
 * @param {number} brgDeg - 方位角（度，正北顺时针）
 * @returns {{lng: number, lat: number}}
 */
function destPoint(lngDeg, latDeg, d, brgDeg) {
  var R = 6371000;
  var lat1 = latDeg * Math.PI / 180;
  var lng1 = lngDeg * Math.PI / 180;
  var brg = brgDeg * Math.PI / 180;
  var sinLat1 = Math.sin(lat1);
  var cosLat1 = Math.cos(lat1);
  var sinD = Math.sin(d / R);
  var cosD = Math.cos(d / R);

  var lat2 = Math.asin(sinLat1 * cosD + cosLat1 * sinD * Math.cos(brg));
  var lng2 = lng1 + Math.atan2(Math.sin(brg) * sinD * cosLat1, cosD - sinLat1 * Math.sin(lat2));

  return { lng: lng2 * 180 / Math.PI, lat: lat2 * 180 / Math.PI };
}

/** 创建/更新测圆 DOM 标签的位置和文字 */
function updateCircleLabel(text) {
  if (!state.mapInstance || !state.circleCenter) return;

  // 创建标签 DOM（仅首次）
  if (!_circleLabelEl) {
    _circleLabelEl = createMeasureLabel();
    _circleMoveHandler = function() { updateCircleLabelPosition(); };
    state.mapInstance.on('move', _circleMoveHandler);
  }

  _circleLabelEl.textContent = text || '';
  _circleLabelEl.style.display = text ? '' : 'none';
  updateCircleLabelPosition();
}

/** 用 project() 将圆心经纬度转屏幕坐标，更新 DOM 位置 */
function updateCircleLabelPosition() {
  if (!_circleLabelEl || !state.circleCenter) return;
  var p = state.mapInstance.project(state.circleCenter);
  _circleLabelEl.style.left = p.x + 'px';
  _circleLabelEl.style.top = p.y + 'px';
}

/** 更新或创建测圆图层 */
async function updateCircleSource() {
  if (!state.mapInstance || !state.circleCenter || !state.circleEdgePoint) return;

  var c = state.circleCenter;
  var e = state.circleEdgePoint;

  // 用后端精确算半径（米）
  var radiusMeters = await invoke('haversine_distance', { a: [c.lng, c.lat], b: [e.lng, e.lat] });

  // 生成 64 边形顶点
  var NUM_SIDES = 64;
  var circleCoords = [];
  for (var i = 0; i <= NUM_SIDES; i++) {
    var brgDeg = (i % NUM_SIDES) * (360 / NUM_SIDES);
    var pt = destPoint(c.lng, c.lat, radiusMeters, brgDeg);
    circleCoords.push([pt.lng, pt.lat]);
  }

  var features = [];

  // 圆心点
  features.push({
    type: 'Feature',
    geometry: { type: 'Point', coordinates: [c.lng, c.lat] },
    properties: { role: 'center' }
  });

  // 边缘点
  features.push({
    type: 'Feature',
    geometry: { type: 'Point', coordinates: [e.lng, e.lat] },
    properties: { role: 'edge' }
  });

  // 半径线（圆心 → 边缘）
  features.push({
    type: 'Feature',
    geometry: {
      type: 'LineString',
      coordinates: [[c.lng, c.lat], [e.lng, e.lat]]
    },
    properties: { role: 'radius-line' }
  });

  // 圆周线（64 边形首尾相连）
  features.push({
    type: 'Feature',
    geometry: {
      type: 'LineString',
      coordinates: circleCoords
    },
    properties: { role: 'outline' }
  });

  // 填充多边形
  features.push({
    type: 'Feature',
    geometry: {
      type: 'Polygon',
      coordinates: [circleCoords]
    },
    properties: { role: 'fill' }
  });

  var geojson = { type: 'FeatureCollection', features: features };

  if (state.mapInstance.getSource('measure_circle-source')) {
    state.mapInstance.getSource('measure_circle-source').setData(geojson);
  } else {
    state.mapInstance.addSource('measure_circle-source', { type: 'geojson', data: geojson });

    // 圆心和边缘点
    state.mapInstance.addLayer({
      id: 'measure_circle-points',
      type: 'circle',
      source: 'measure_circle-source',
      filter: ['any', ['==', ['get', 'role'], 'center'], ['==', ['get', 'role'], 'edge']],
      paint: {
        'circle-color': '#e63946',
        'circle-radius': 5,
        'circle-stroke-color': '#fff',
        'circle-stroke-width': 2
      }
    });

    // 半径线
    state.mapInstance.addLayer({
      id: 'measure_circle-radius-line',
      type: 'line',
      source: 'measure_circle-source',
      filter: ['==', ['get', 'role'], 'radius-line'],
      paint: {
        'line-color': '#e63946',
        'line-width': 2,
        'line-dasharray': [4, 2]
      }
    });

    // 圆周线
    state.mapInstance.addLayer({
      id: 'measure_circle-outline',
      type: 'line',
      source: 'measure_circle-source',
      filter: ['==', ['get', 'role'], 'outline'],
      paint: {
        'line-color': '#e63946',
        'line-width': 2.5,
        'line-dasharray': [6, 3]
      }
    });

    // 填充
    state.mapInstance.addLayer({
      id: 'measure_circle-fill',
      type: 'fill',
      source: 'measure_circle-source',
      filter: ['==', ['get', 'role'], 'fill'],
      paint: {
        'fill-color': '#e63946',
        'fill-opacity': 0.12
      }
    });
  }
}

/** 完成圆形测量：计算面积并显示标签 */
async function closeMeasureCircle() {
  if (!state.mapInstance || !state.circleCenter || !state.circleEdgePoint) return;

  var c = state.circleCenter;
  var e = state.circleEdgePoint;

  try {
    // 算半径
    var radiusMeters = await invoke('haversine_distance', { a: [c.lng, c.lat], b: [e.lng, e.lat] });

    // 生成 64 边形顶点用于面积计算
    var NUM_SIDES = 64;
    var polygonCoords = [];
    for (var i = 0; i < NUM_SIDES; i++) {
      var brgDeg = i * (360 / NUM_SIDES);
      var pt = destPoint(c.lng, c.lat, radiusMeters, brgDeg);
      polygonCoords.push([pt.lng, pt.lat]);
    }

    // 调后端算面积
    var sqm = await invoke('polygon_area', { coords: polygonCoords });
    var areaText = formatArea(sqm);

    // 更新图层
    await updateCircleSource();
    updateCircleLabel(areaText);
    logger.info('[map] 测圆结果: 半径', formatDistance(radiusMeters), '面积', areaText);
  } catch (err) {
    logger.error('[map] 测圆计算失败:', err);
  }
}

/** 处理测团单击 */
async function handleMeasureCircleClick(e) {
  if (!state.mapInstance) return;

  var rect = document.getElementById('map').getBoundingClientRect();
  var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
  var lngLat = state.mapInstance.unproject(point);

  if (!state.circleCenter) {
    // 第1次点击：设圆心
    state.circleCenter = { lng: lngLat.lng, lat: lngLat.lat };
    logger.info('[map] 测圆圆心:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
  } else if (!state.circleEdgePoint) {
    // 第2次点击：设边缘点，完成测量
    state.circleEdgePoint = { lng: lngLat.lng, lat: lngLat.lat };
    logger.info('[map] 测圆边缘点:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
    await closeMeasureCircle();
  } else {
    // 第3次点击：清除重新开始
    clearMeasureCircle();
    state.circleCenter = { lng: lngLat.lng, lat: lngLat.lat };
    logger.info('[map] 测圆重新开始，圆心:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
  }
}

/** 初始化测圆工具的交互 */
export function initMeasureCircleInteraction() {
  var mapContainer = document.getElementById('map');

  mapContainer.addEventListener('mousedown', function(e) {
    if (state.currentTool !== 'circle' || e.button !== 0) return;
    state.circleMouseDownPos = { x: e.clientX, y: e.clientY };
  }, true);

  document.addEventListener('mouseup', function(e) {
    if (state.currentTool !== 'circle' || e.button !== 0) return;
    if (!state.circleMouseDownPos) return;

    var dx = e.clientX - state.circleMouseDownPos.x;
    var dy = e.clientY - state.circleMouseDownPos.y;
    var dist = Math.sqrt(dx * dx + dy * dy);
    state.circleMouseDownPos = null;

    if (dist < 5) {
      handleMeasureCircleClick(e);
    }
  });

  logger.info('[map] 测圆交互已初始化');
}
