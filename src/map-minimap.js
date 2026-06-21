import * as logger from './logger.js';

// 画中画小地图模块（右下角）
// 静态全球海岸线 SVG 底图（真实地理数据，永不改变不缩放）
// + DOM 蓝色选框（跟随主画布视口，按比例缩放）

import { state } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 坐标映射（等距矩形投影）
// 经纬度 → SVG viewBox 坐标（0~360, 0~180）
// ============================================

function lngToX(lng) { return lng + 180; }
function latToY(lat) { return 90 - lat; }

// ============================================
// 从后端加载全球海岸线 GeoJSON，转成 SVG <path d="..."> 字符串
// ============================================

/**
 * 把 GeoJSON 的坐标数组转成 SVG path 的点串。
 * LineString: M x,y L x,y L ...
 * Polygon: 外环同 LineString（闭合 Z）
 */
function coordsToSvgPoints(coords, isPolygon) {
  // coords 可能是 [[lng,lat],...] 或三维（Polygon 的环）
  var points = coords.map(function(c) {
    return lngToX(c[0]).toFixed(1) + ',' + latToY(c[1]).toFixed(1);
  });
  var d = 'M' + points.join('L');
  if (isPolygon) d += 'Z';
  return d;
}

/** 遍历 FeatureCollection，生成所有 path 的 d 字符串数组 */
function geojsonToSvgPaths(fc) {
  var paths = [];
  if (!fc || !fc.features) return paths;

  fc.features.forEach(function(f) {
    if (!f.geometry) return;
    var g = f.geometry;

    if (g.type === 'LineString') {
      paths.push({ d: coordsToSvgPoints(g.coordinates, false), fill: false });
    } else if (g.type === 'MultiLineString') {
      g.coordinates.forEach(function(line) {
        paths.push({ d: coordsToSvgPoints(line, false), fill: false });
    });
    } else if (g.type === 'Polygon') {
      g.coordinates.forEach(function(ring) {
        paths.push({ d: coordsToSvgPoints(ring, true), fill: true });
      });
    } else if (g.type === 'MultiPolygon') {
      g.coordinates.forEach(function(poly) {
        poly.forEach(function(ring) {
          paths.push({ d: coordsToSvgPoints(ring, true), fill: true });
        });
      });
    }
  });
  return paths;
}

/** 构建 SVG 字符串 */
function buildSvg(paths) {
  var svg = '<svg viewBox="0 0 360 180" preserveAspectRatio="none" xmlns="http://www.w3.org/2000/svg">';
  // 海洋背景
  svg += '<rect width="360" height="180" fill="#1a2332"/>';

  // 经纬网（每 30°）
  svg += '<g stroke="rgba(255,255,255,0.06)" stroke-width="0.3" fill="none">';
  for (var lat = 0; lat <= 180; lat += 30) {
    svg += '<line x1="0" y1="' + lat + '" x2="360" y2="' + lat + '"/>';
  }
  for (var lng = 0; lng <= 360; lng += 30) {
    svg += '<line x1="' + lng + '" y1="0" x2="' + lng + '" y2="180"/>';
  }
  svg += '</g>';

  // 赤道 + 本初子午线（稍亮）
  svg += '<g stroke="rgba(255,255,255,0.12)" stroke-width="0.4" fill="none">';
  svg += '<line x1="0" y1="90" x2="360" y2="90"/>';
  svg += '<line x1="180" y1="0" x2="180" y2="180"/>';
  svg += '</g>';

  // 海岸线 / 陆地
  svg += '<g fill="#3a4a5c" stroke="#6a8aaa" stroke-width="0.4" stroke-linejoin="round" stroke-linecap="round">';
  paths.forEach(function(p) {
    if (p.fill) {
      svg += '<path d="' + p.d + '" fill="#3a4a5c" stroke="#6a8aaa" stroke-width="0.4"/>';
    } else {
      // 纯线要素（如 coastline），用线条勾勒轮廓，陆地填充留空
      svg += '<path d="' + p.d + '" fill="none" stroke="#6a8aaa" stroke-width="0.5"/>';
    }
  });
  svg += '</g>';

  svg += '</svg>';
  return svg;
}

// ============================================
// 选框更新：按比例计算选框在画中画里的位置和大小
// ============================================

function updateViewportRect() {
  var map = state.mapInstance;
  var box = document.getElementById('minimap-box');
  if (!map || !box) return;

  var bounds = map.getBounds();
  var sw = bounds.getSouthWest();
  var ne = bounds.getNorthEast();

  var viewLngSpan = Math.min(ne.lng - sw.lng, 360);
  var viewLatSpan = Math.min(ne.lat - sw.lat, 180);
  var centerLng = (sw.lng + ne.lng) / 2;
  var centerLat = (sw.lat + ne.lat) / 2;

  var container = document.getElementById('minimap-container');
  var cw = container.clientWidth;
  var ch = container.clientHeight;

  var boxW = Math.max(cw * (viewLngSpan / 360), 4);
  var boxH = Math.max(ch * (viewLatSpan / 180), 4);

  var centerX = cw * (lngToX(centerLng) / 360);
  var centerY = ch * (latToY(centerLat) / 180);

  box.style.width = boxW + 'px';
  box.style.height = boxH + 'px';
  box.style.left = (centerX - boxW / 2) + 'px';
  box.style.top = (centerY - boxH / 2) + 'px';
}

// ============================================
// 小地图初始化
// ============================================

export async function initMinimap() {
  if (!state.mapInstance) return;

  var minimapEl = document.getElementById('minimap');
  var container = document.getElementById('minimap-container');
  if (!minimapEl || !container) return;

  // 加载全球海岸线 GeoJSON（source=ne, category=coastline, 全球 bbox）
  try {
    var geojsonStr = await invoke('get_layer_features', {
      source: 'ne',
      category: 'coastline',
      period: null,
      bbox: [-180, -90, 180, 90]
    });
    var fc = JSON.parse(geojsonStr);
    var paths = geojsonToSvgPaths(fc);
    minimapEl.innerHTML = buildSvg(paths);
    logger.info('[map] 小地图海岸线加载完成: ' + paths.length + ' 条路径');
  } catch (e) {
    logger.error('[map] 小地图海岸线加载失败:', e);
    // 回退：空底图（只有海洋和经纬网）
    minimapEl.innerHTML = buildSvg([]);
  }

  // 创建蓝色选框
  var box = document.createElement('div');
  box.id = 'minimap-box';
  container.appendChild(box);

  // 监听主地图 moveend：选框更新（零抖动）
  state.mapInstance.on('moveend', updateViewportRect);

  // 拖动选框 / 点击跳转
  var _dragState = null; // { startX, startY, startCenterLng, startCenterLat, moved }
  var _pendingFrame = null; // rAF 节流句柄

  container.style.cursor = 'grab';

  // mousedown：记录起点 + 当前主地图中心
  container.addEventListener('mousedown', function(e) {
    if (e.button !== 0) return;
    var center = state.mapInstance.getCenter();
    _dragState = {
      startX: e.clientX,
      startY: e.clientY,
      startCenterLng: center.lng,
      startCenterLat: center.lat,
      moved: false
    };
    container.style.cursor = 'grabbing';
    e.preventDefault();
  });

  // mousemove：像素偏移 → 经纬度偏移 → 主地图 jumpTo 实时跟
  document.addEventListener('mousemove', function(e) {
    if (!_dragState) return;
    // 自愈：如果左键已释放（e.buttons === 0），说明 mouseup 漏触发（如鼠标在窗口外释放），自动清理
    if (e.buttons === 0) {
      _dragState = null;
      container.style.cursor = 'grab';
      return;
    }
    var rect = container.getBoundingClientRect();
    var dx = e.clientX - _dragState.startX;
    var dy = e.clientY - _dragState.startY;

    // 移动超过 3px 才算拖动（否则视为点击）
    if (Math.abs(dx) > 3 || Math.abs(dy) > 3) _dragState.moved = true;

    if (_dragState.moved) {
      // 像素偏移 → 经纬度偏移（反向：往右拖 = 地图往右移 = 中心经度减小）
      var lngOffset = -(dx / rect.width) * 360;
      var latOffset = (dy / rect.height) * 180; // y 轴向下 = 纬度减小
      var targetCenter = [
        _dragState.startCenterLng + lngOffset,
        _dragState.startCenterLat + latOffset
      ];
      // rAF 节流：一帧内多次 mousemove 只执行一次 jumpTo
      if (_pendingFrame) cancelAnimationFrame(_pendingFrame);
      _pendingFrame = requestAnimationFrame(function() {
        _pendingFrame = null;
        state.mapInstance.jumpTo({ center: targetCenter });
      });
    }
  });

  // mouseup：松开时如果没拖动（视为点击）→ flyTo 跳转
  document.addEventListener('mouseup', function(e) {
    if (!_dragState) return;
    container.style.cursor = 'grab';

    if (!_dragState.moved && e.button === 0) {
      // 没拖动 = 点击 → 跳转到点击位置
      var rect = container.getBoundingClientRect();
      var px = e.clientX - rect.left;
      var py = e.clientY - rect.top;
      var lng = (px / rect.width) * 360 - 180;
      var lat = 90 - (py / rect.height) * 180;
      state.mapInstance.flyTo({ center: [lng, lat] });
    }

    if (_pendingFrame) { cancelAnimationFrame(_pendingFrame); _pendingFrame = null; }
    _dragState = null;
  });

  updateViewportRect();
  logger.info('[map] 小地图已初始化（真实海岸线 SVG + DOM 选框）');
}
