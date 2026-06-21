import * as logger from './logger.js';

// 测距模块

import { state, formatDistance } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 测量标签 DOM 元素（模块级引用）
// ============================================

var _distLabelEl = null;
var _distMoveHandler = null;

/** 创建测量标签 DOM 元素，挂到 #map 下 */
function createMeasureLabel() {
  var mapContainer = document.getElementById('map');
  var el = document.createElement('div');
  el.className = 'measure-label';
  mapContainer.appendChild(el);
  return el;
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

/** 用 project() 将中点经纬度转屏幕坐标，更新 DOM 位置 */
function updateDistLabelPosition() {
  if (!_distLabelEl || state.measureDistPoints.length < 2) return;
  var p0 = state.mapInstance.project(state.measureDistPoints[0]);
  var p1 = state.mapInstance.project(state.measureDistPoints[1]);
  _distLabelEl.style.left = ((p0.x + p1.x) / 2) + 'px';
  _distLabelEl.style.top = ((p0.y + p1.y) / 2) + 'px';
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
