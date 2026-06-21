import * as logger from './logger.js';

// 框选交互模块

import { state, BboxState, transition } from './map.js';
import { clearAllCheckedLayers, refreshVisibleCheckedLayers, applyBboxCheckboxState, onBboxSettled, onBboxCleared } from './map-layer-panel.js';
import { clearMeasureDist } from './map-measure-dist.js';
import { clearMeasureArea, clearMeasureCircle } from './map-measure-area.js';
import { updateBboxInfo } from './map-info.js';

/** 把任意经度归一化到 [-180, 180)，保留跨日界线语义 */
function normalizeLng(lng) {
  // ((lng + 180) mod 360 + 360) mod 360 - 180
  var n = ((lng + 180) % 360 + 360) % 360 - 180;
  // 处理刚好等于 180 的情况，归到 -180 保持区间半开
  if (n === 180) n = -180;
  return n;
}

// ============================================
// 框选交互（阶段6）
// ============================================

export function initBboxInteraction() {
  var mapContainer = document.getElementById('map');

  // 创建框选覆盖层 div
  state.bboxOverlay = document.createElement('div');
  state.bboxOverlay.id = 'bbox-selection';
  mapContainer.style.position = 'relative';
  mapContainer.appendChild(state.bboxOverlay);

  // 禁用右键菜单
  mapContainer.addEventListener('contextmenu', function(e) {
    e.preventDefault();
  });

  // 鼠标按下（capture phase，拦截 MapLibre）
  mapContainer.addEventListener('mousedown', function(e) {
    if (state.bboxState === BboxState.LOADING) return;

    if (e.button === 2) {
      // 右键：开始画框
      e.preventDefault();
      e.stopPropagation();
      if (!transition(BboxState.DRAWING, {onEnter: function(){ state.bboxDragging = true; clearAllCheckedLayers(); }})) return;
      var rect = mapContainer.getBoundingClientRect();
      state.bboxStartPx = { x: e.clientX - rect.left, y: e.clientY - rect.top };
      state.bboxOverlay.style.left = state.bboxStartPx.x + 'px';
      state.bboxOverlay.style.top = state.bboxStartPx.y + 'px';
      state.bboxOverlay.style.width = '0';
      state.bboxOverlay.style.height = '0';
      state.bboxOverlay.style.display = 'block';
    } else if (e.button === 0 && state.currentBbox && state.currentTool !== 'annotate') {
      // 左键：检查是否在框内（移动框）
      var rect = mapContainer.getBoundingClientRect();
      var px = e.clientX - rect.left;
      var py = e.clientY - rect.top;
      var boxLeft = parseFloat(state.bboxOverlay.style.left);
      var boxTop = parseFloat(state.bboxOverlay.style.top);
      var w = parseFloat(state.bboxOverlay.style.width);
      var h = parseFloat(state.bboxOverlay.style.height);

      if (w > 3 && h > 3 &&
          px >= boxLeft && px <= boxLeft + w &&
          py >= boxTop && py <= boxTop + h) {
        e.preventDefault();
        e.stopPropagation();
        if (!transition(BboxState.MOVING, {onEnter: function(){
          state.bboxMoving = true;
          state.bboxMoveStart = {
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
    // 自愈：拖动状态还在但对应按键已释放（mouseup 漏触发，如鼠标在窗口外释放）
    if (state.bboxDragging && (e.buttons & 2) === 0) {
      // 右键已释放，补触发框选结束
      state.bboxDragging = false;
      finalizeBbox(mapContainer);
      return;
    }
    if (state.bboxMoving && (e.buttons & 1) === 0) {
      // 左键已释放，补触发移动结束
      transition(BboxState.SETTLED, {onEnter: function(){
        state.bboxMoving = false;
        state.bboxMoveStart = null;
        finalizeBbox(mapContainer);
      }});
      return;
    }
    if (state.bboxDragging && state.bboxStartPx) {
      var rect = mapContainer.getBoundingClientRect();
      var curX = e.clientX - rect.left;
      var curY = e.clientY - rect.top;
      state.bboxOverlay.style.left = Math.min(state.bboxStartPx.x, curX) + 'px';
      state.bboxOverlay.style.top = Math.min(state.bboxStartPx.y, curY) + 'px';
      state.bboxOverlay.style.width = Math.abs(curX - state.bboxStartPx.x) + 'px';
      state.bboxOverlay.style.height = Math.abs(curY - state.bboxStartPx.y) + 'px';
    } else if (state.bboxMoving && state.bboxMoveStart) {
      var dx = e.clientX - state.bboxMoveStart.mouseX;
      var dy = e.clientY - state.bboxMoveStart.mouseY;
      state.bboxOverlay.style.left = (state.bboxMoveStart.boxLeft + dx) + 'px';
      state.bboxOverlay.style.top = (state.bboxMoveStart.boxTop + dy) + 'px';
    }
  });

  // 鼠标释放
  document.addEventListener('mouseup', function(e) {
    if (state.bboxDragging && e.button === 2) {
      state.bboxDragging = false;
      finalizeBbox(mapContainer);
    } else if (state.bboxMoving && e.button === 0) {
      transition(BboxState.SETTLED, {onEnter: function(){
        state.bboxMoving = false;
        state.bboxMoveStart = null;
        finalizeBbox(mapContainer);
      }});
    }
  });

  // ESC 清除框选 / 测距 / 测面积 / 测圆
  document.addEventListener('keydown', function(e) {
    if (state.bboxState === BboxState.LOADING) return;
    if (e.key === 'Escape') {
      if (state.currentTool === 'measure_dist') {
        clearMeasureDist();
      }
      if (state.currentTool === 'measure_area') {
        clearMeasureArea();
      }
      if (state.currentTool === 'circle') {
        clearMeasureCircle();
      }
      if (state.currentBbox !== null) {
        transition(BboxState.IDLE, {onEnter: clearBboxSelection});
      }
    }
  });

  logger.info('[map] 框选交互已初始化');
}

/** 根据框选区div当前像素位置，重新计算其覆盖的地理bbox */
export function recalcBboxFromOverlay() {
  if (!state.bboxOverlay || state.bboxOverlay.style.display === 'none') return;
  var left = parseFloat(state.bboxOverlay.style.left);
  var top = parseFloat(state.bboxOverlay.style.top);
  var width = parseFloat(state.bboxOverlay.style.width);
  var height = parseFloat(state.bboxOverlay.style.height);
  if (isNaN(left) || isNaN(top) || isNaN(width) || isNaN(height)) return;
  if (width < 3 || height < 3) return;

  var topLeft = state.mapInstance.unproject([left, top]);
  var bottomRight = state.mapInstance.unproject([left + width, top + height]);
  var tlLng = normalizeLng(topLeft.lng);
  var brLng = normalizeLng(bottomRight.lng);
  state.currentBbox = [
    Math.min(tlLng, brLng),
    Math.min(topLeft.lat, bottomRight.lat),
    Math.max(tlLng, brLng),
    Math.max(topLeft.lat, bottomRight.lat)
  ];
  logger.info('[map] 画布移动后重算bbox:', state.currentBbox);
}

function finalizeBbox(mapContainer) {
  var left = parseFloat(state.bboxOverlay.style.left);
  var top = parseFloat(state.bboxOverlay.style.top);
  var width = parseFloat(state.bboxOverlay.style.width);
  var height = parseFloat(state.bboxOverlay.style.height);

  if (width < 3 && height < 3) {
    transition(BboxState.IDLE, {onEnter: clearBboxSelection});
    return;
  }

  var topLeft = state.mapInstance.unproject([left, top]);
  var bottomRight = state.mapInstance.unproject([left + width, top + height]);

  var tlLng = normalizeLng(topLeft.lng);
  var brLng = normalizeLng(bottomRight.lng);
  state.currentBbox = [
    Math.min(tlLng, brLng),
    Math.min(topLeft.lat, bottomRight.lat),
    Math.max(tlLng, brLng),
    Math.max(topLeft.lat, bottomRight.lat)
  ];

  logger.info('[map] 框选确定 bbox:', state.currentBbox);
  transition(BboxState.SETTLED, {onEnter: function(){ applyBboxCheckboxState(); onBboxSettled(); }});
  refreshVisibleCheckedLayers();
}

/** ESC 清除框选 */
function clearBboxSelection() {
  if (state.bboxOverlay) {
    state.bboxOverlay.style.display = 'none';
  }
  state.currentBbox = null;
  state.loadingCount = 0;
  applyBboxCheckboxState();
  clearAllCheckedLayers();
  onBboxCleared();
  logger.info('[map] 框选已清除');
}
