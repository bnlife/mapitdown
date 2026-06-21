import * as logger from './logger.js';
logger.initLogger();

// 地图工作台前端逻辑 — 核心 + 共享状态
// 阶段2：瓦片走 tile:// 协议 → invoke Rust → M1 缓存
// 阶段5：左侧面板图层管理 → 时期选择 → MapLibre 叠加
//
// 链路：MapLibre 发起瓦片请求 → addProtocol('tile', ...) 拦截 →
//       invoke('get_tile', {z,x,y}) → Rust 查缓存/拉源站 → 返回 ArrayBuffer 给 MapLibre
//
// 调试：所有日志带 [map] 前缀，devtools console 可见。

import { initBboxInteraction, recalcBboxFromOverlay } from './map-bbox.js';
import { initInfoOverlay, updateBboxInfo } from './map-info.js';
import { initToolbar } from './map-toolbar.js';
import { initAnnotateInteraction } from './map-annotate.js';
import { initMeasureDistInteraction } from './map-measure-dist.js';
import { initMeasureAreaInteraction, initMeasureCircleInteraction } from './map-measure-area.js';
import { layerState } from './map-layers.js';
import { loadLayerCategories, bindPeriodSelectors, bindSectionToggles } from './map-layer-panel.js';
import { bindUserLayerControls } from './map-user-layers.js';
import { initMinimap } from './map-minimap.js';
import styleEditor from './map-style-editor.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 共享状态
// ============================================

export const state = {
  mapInstance: null,
  currentBbox: null,
  bboxOverlay: null,
  bboxDragging: false,
  bboxMoving: false,
  bboxStartPx: null,
  bboxMoveStart: null,
  loadingCount: 0,
  currentTool: 'browse',
  bboxState: 'IDLE',
  annotations: [],
  annotateMouseDownPos: null,
  measureDistPoints: [],
  measureDistMouseDownPos: null,
  measureDistMousePos: null,
  measureAreaPoints: [],
  measureAreaMouseDownPos: null,
  measureAreaMousePos: null,
  measureAreaActive: true,
  circleCenter: null,
  circleEdgePoint: null,
  circleMouseDownPos: null,
  circleMousePos: null,
  infoCoordsEl: null,
  infoBboxEl: null,
  infoAreaEl: null,
};

// ===== 状态机枚举 =====
export const BboxState = {
  IDLE: 'IDLE',
  DRAWING: 'DRAWING',
  SETTLED: 'SETTLED',
  MOVING: 'MOVING',
  LOADING: 'LOADING',
};

// ============================================
// 工具函数（共用，避免循环依赖）
// ============================================

/** 格式化面积：<1km² → "xxx m²"，≥1km² → "x.xx km²" */
export function formatArea(sqm) {
  if (sqm < 1000000) {
    return sqm.toFixed(1) + ' m²';
  } else {
    return (sqm / 1000000).toFixed(2) + ' km²';
  }
}

/** 格式化距离：<1000m → "xxx m"，≥1000m → "x.xx km" */
export function formatDistance(meters) {
  if (meters < 1000) {
    return meters.toFixed(0) + ' m';
  } else {
    return (meters / 1000).toFixed(2) + ' km';
  }
}

// ============================================
// 状态机转移
// ============================================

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
export function transition(newState, ctx) {
  var cur = state.bboxState;
  if (!isTransitionAllowed(cur, newState)) {
    logger.warn('[state] 非法转移:', cur, '->', newState, '（拒绝）');
    return false;
  }
  logger.info('[state] 转移:', cur, '->', newState);
  state.bboxState = newState;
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
    logger.error('[map] tile URL 解析失败:', params.url);
    throw new Error('bad tile url: ' + params.url);
  }
  const z = parseInt(parts[0], 10);
  const x = parseInt(parts[1], 10);
  const y = parseInt(parts[2], 10);
  logger.info('[map] 拦截瓦片请求 z=' + z + ' x=' + x + ' y=' + y);

  let bytes;
  try {
    const arr = await invoke('get_tile', { z, x, y });
    if (!arr || arr.length === 0) {
      logger.warn('[map] Rust 返回空瓦片 z=' + z + ' x=' + x + ' y=' + y);
      throw new Error('empty tile');
    }
    bytes = new Uint8Array(arr);
  } catch (e) {
    logger.error('[map] get_tile 调用失败 z=' + z + ' x=' + x + ' y=' + y + ':', e);
    throw e;
  }
  logger.info('[map] 瓦片返回 ' + bytes.length + ' 字节 z=' + z + ' x=' + x + ' y=' + y);
  return { data: bytes.buffer };
});

// ============================================
// 状态/错误提示
// ============================================

export function showStatus(msg) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-info';
    box.textContent = msg;
  }
  logger.info('[map]', msg);
}

export function showError(err) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-error';
    box.textContent = '错误: ' + err;
  }
  logger.error('[map]', err);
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
    glyphs: "https://demotiles.maplibre.org/font/{fontstack}/{range}.pbf",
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
    state.mapInstance = new maplibregl.Map({
      container: 'map',
      style: buildMapStyle(),
      center: [0, 20],
      zoom: 2,
      attributionControl: false,
      localIdeographFontFamily: '"Microsoft YaHei", "PingFang SC", sans-serif'
    });

    state.mapInstance.on('load', function() {
      layerState.mapReady = true;
      showStatus('地图加载完成');
      setTimeout(hideOverlay, 1000);
      initBboxInteraction();
      initInfoOverlay();
      initToolbar();
      initAnnotateInteraction();
      initMeasureDistInteraction();
      initMeasureAreaInteraction();
      initMeasureCircleInteraction();
      initMinimap();
      styleEditor.init();
      state.mapInstance.addControl(new maplibregl.AttributionControl({ compact: true }), 'top-right');

      state.mapInstance.on('moveend', function() {
        if (state.currentBbox !== null) {
          recalcBboxFromOverlay();
          updateBboxInfo();
        }
      });
    });

    state.mapInstance.on('error', function(e) {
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
    logger.error('[map] 读取当前图源失败:', e);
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
    if (state.mapInstance) {
      state.mapInstance.remove();
    }
    initMap();
  } catch (e) {
    showError('切换图源失败: ' + e);
  }
}

// ============================================
// 菜单绑定
// ============================================

function bindMenu() {
  const btn = document.getElementById('btn-switch-source');
  if (btn) {
    btn.addEventListener('click', switchSource);
  } else {
    logger.error('[map] 未找到 #btn-switch-source 按钮');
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
  bindUserLayerControls();
  initMap();
  loadLayerCategories();
})();
