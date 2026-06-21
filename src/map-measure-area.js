import * as logger from './logger.js';

// 测面积 + 测圆模块

import { state, formatArea, formatDistance } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 测量标签 DOM 元素（模块级引用）
// ============================================

var _areaLabelEl = null;
var _areaMoveHandler = null;
var _areaPreviewMoveHandler = null;
var _circleLabelEl = null;
var _circleMoveHandler = null;
var _circlePreviewMoveHandler = null;

/** 创建测量标签 DOM 元素，挂到 #map 下 */
function createMeasureLabel() {
  var mapContainer = document.getElementById('map');
  var el = document.createElement('div');
  el.className = 'measure-label';
  mapContainer.appendChild(el);
  return el;
}

// ============================================
// 多边形测面积工具
// ============================================

/** 清除测面积临时图层、DOM标签和状态 */
export function clearMeasureArea() {
  if (!state.mapInstance) return;
  state.measureAreaPoints = [];
  state.measureAreaMouseDownPos = null;
  state.measureAreaMousePos = null;
  state.measureAreaActive = true;

  ['measure_area-fill', 'measure_area-line', 'measure_area-points', 'measure_area-preview'].forEach(function(id) {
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
  if (_areaPreviewMoveHandler) {
    state.mapInstance.off('move', _areaPreviewMoveHandler);
    _areaPreviewMoveHandler = null;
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

/** 构建测面积 GeoJSON FeatureCollection（含预览线） */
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

  // 预览线（≥1个点 + 鼠标移动中）
  if (state.measureAreaPoints.length >= 1 && state.measureAreaMousePos) {
    var lastPoint = state.measureAreaPoints[state.measureAreaPoints.length - 1];
    features.push({
      type: 'Feature',
      geometry: {
        type: 'LineString',
        coordinates: [
          [lastPoint.lng, lastPoint.lat],
          [state.measureAreaMousePos.lng, state.measureAreaMousePos.lat]
        ]
      },
      properties: { role: 'preview-line' }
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
    geometry: {
      type: 'LineString',
      coordinates: coords
    },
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

/** 用 project() 将重心经纬度转屏幕坐标，更新 DOM 位置 */
function updateAreaLabelPosition() {
  if (!_areaLabelEl || state.measureAreaPoints.length < 3) return;
  var centroid = calcPolygonCentroid(state.measureAreaPoints);
  var p = state.mapInstance.project(centroid);
  _areaLabelEl.style.left = p.x + 'px';
  _areaLabelEl.style.top = p.y + 'px';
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

/** 更新或创建测面积图层 */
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

    // 预览线（半透明，跟随鼠标）
    state.mapInstance.addLayer({
      id: 'measure_area-preview',
      type: 'line',
      source: 'measure_area-source',
      filter: ['==', ['get', 'role'], 'preview-line'],
      paint: {
        'line-color': '#e63946',
        'line-width': 1.5,
        'line-opacity': 0.5,
        'line-dasharray': [3, 2]
      }
    });

    // 正式连线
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
    state.measureAreaActive = false;
    logger.info('[map] 测面积结果:', areaText);
  } catch (err) {
    logger.error('[map] 测面积计算失败:', err);
  }
}

/** 处理测面积单击：添加顶点，或点到起点时闭合 */
async function handleMeasureAreaClick(e) {
  if (!state.mapInstance) return;

  if (!state.measureAreaActive) {
    clearMeasureArea();
  }

  var rect = document.getElementById('map').getBoundingClientRect();
  var px = e.clientX - rect.left;
  var py = e.clientY - rect.top;

  // ≥3 个顶点时，检测点击是否靠近起点
  if (state.measureAreaPoints.length >= 3) {
    var startPt = state.mapInstance.project(state.measureAreaPoints[0]);
    var dx = px - startPt.x;
    var dy = py - startPt.y;
    var pixelDist = Math.sqrt(dx * dx + dy * dy);
    if (pixelDist < 15) {
      closeMeasureArea();
      return;
    }
  }

  var lngLat = state.mapInstance.unproject({ x: px, y: py });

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

  // 鼠标移动更新预览线
  mapContainer.addEventListener('mousemove', function(e) {
    if (state.currentTool !== 'measure_area') return;
    if (state.measureAreaPoints.length < 1) return;
    if (!state.measureAreaActive) return;

    var rect = mapContainer.getBoundingClientRect();
    var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    var lngLat = state.mapInstance.unproject(point);
    state.measureAreaMousePos = { lng: lngLat.lng, lat: lngLat.lat };
    updateMeasureAreaSource(false);
  });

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
  state.circleMousePos = null;

  ['measure_circle-fill', 'measure_circle-outline', 'measure_circle-radius-line', 'measure_circle-points', 'measure_circle-preview'].forEach(function(id) {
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
  if (_circlePreviewMoveHandler) {
    state.mapInstance.off('move', _circlePreviewMoveHandler);
    _circlePreviewMoveHandler = null;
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

/** 用 project() 将圆心经纬度转屏幕坐标，更新 DOM 位置 */
function updateCircleLabelPosition() {
  if (!_circleLabelEl || !state.circleCenter) return;
  var p = state.mapInstance.project(state.circleCenter);
  _circleLabelEl.style.left = p.x + 'px';
  _circleLabelEl.style.top = p.y + 'px';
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

/** 更新或创建测圆图层 */
async function updateCircleSource() {
  if (!state.mapInstance || !state.circleCenter) return;

  var c = state.circleCenter;

  var features = [];

  // 圆心点（绿色，与测面积起点一致）
  features.push({
    type: 'Feature',
    geometry: { type: 'Point', coordinates: [c.lng, c.lat] },
    properties: { role: 'start-point' }
  });

  // 预览线（圆心 → 鼠标，尚未确定边缘点）
  if (!state.circleEdgePoint && state.circleMousePos) {
    features.push({
      type: 'Feature',
      geometry: {
        type: 'LineString',
        coordinates: [[c.lng, c.lat], [state.circleMousePos.lng, state.circleMousePos.lat]]
      },
      properties: { role: 'preview-line' }
    });
  }

  // 边缘点 + 正式圆
  if (state.circleEdgePoint) {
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

    // 边缘点
    features.push({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [e.lng, e.lat] },
      properties: { role: 'point' }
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
  }

  var geojson = { type: 'FeatureCollection', features: features };

  if (state.mapInstance.getSource('measure_circle-source')) {
    state.mapInstance.getSource('measure_circle-source').setData(geojson);
  } else {
    state.mapInstance.addSource('measure_circle-source', { type: 'geojson', data: geojson });

    // 圆心点
    state.mapInstance.addLayer({
      id: 'measure_circle-points',
      type: 'circle',
      source: 'measure_circle-source',
      filter: ['any', ['==', ['get', 'role'], 'start-point'], ['==', ['get', 'role'], 'point']],
      paint: {
        'circle-color': ['match', ['get', 'role'], 'start-point', '#22c55e', '#e63946'],
        'circle-radius': ['match', ['get', 'role'], 'start-point', 8, 4],
        'circle-stroke-color': '#fff',
        'circle-stroke-width': 2
      }
    });

    // 预览线（半透明，跟随鼠标）
    state.mapInstance.addLayer({
      id: 'measure_circle-preview',
      type: 'line',
      source: 'measure_circle-source',
      filter: ['==', ['get', 'role'], 'preview-line'],
      paint: {
        'line-color': '#e63946',
        'line-width': 1.5,
        'line-opacity': 0.5,
        'line-dasharray': [3, 2]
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
        'line-dasharray': [3, 2]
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
        'line-dasharray': [3, 2]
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
    state.circleMousePos = null;
    logger.info('[map] 测圆圆心:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
  } else if (!state.circleEdgePoint) {
    // 第2次点击：设边缘点，完成测量
    state.circleEdgePoint = { lng: lngLat.lng, lat: lngLat.lat };
    state.circleMousePos = null;
    logger.info('[map] 测圆边缘点:', lngLat.lng.toFixed(4), lngLat.lat.toFixed(4));
    await closeMeasureCircle();
  } else {
    // 第3次点击：清除重新开始
    clearMeasureCircle();
    state.circleCenter = { lng: lngLat.lng, lat: lngLat.lat };
    state.circleMousePos = null;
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

  // 鼠标移动更新预览线
  mapContainer.addEventListener('mousemove', function(e) {
    if (state.currentTool !== 'circle') return;
    if (!state.circleCenter || state.circleEdgePoint) return;

    var rect = mapContainer.getBoundingClientRect();
    var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    var lngLat = state.mapInstance.unproject(point);
    state.circleMousePos = { lng: lngLat.lng, lat: lngLat.lat };
    updateCircleSource();
  });

  logger.info('[map] 测圆交互已初始化');
}
