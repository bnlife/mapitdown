// 信息层模块（鼠标坐标、选区信息、比例尺）

import { state, formatArea } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 画布信息层（鼠标坐标、选区信息、比例尺）
// ============================================

/** 初始化画布信息层 */
export function initInfoOverlay() {
  state.infoCoordsEl = document.getElementById('info-coords');
  state.infoBboxEl = document.getElementById('info-bbox');
  state.infoAreaEl = document.getElementById('info-area');

  if (!state.mapInstance) return;

  // 鼠标坐标实时跟踪
  state.mapInstance.on('mousemove', function(e) {
    var lng = e.lngLat.lng;
    var lat = e.lngLat.lat;
    if (state.infoCoordsEl) {
      state.infoCoordsEl.textContent = '经度 ' + lng.toFixed(2) + '°  纬度 ' + lat.toFixed(2) + '°';
    }
  });

  // 添加比例尺控件（右下角）
  state.mapInstance.addControl(
    new maplibregl.ScaleControl({ position: 'bottom-right' }),
    'bottom-right'
  );

  console.log('[map] 画布信息层已初始化');
}

/** 更新选区坐标和面积信息 */
export function updateBboxInfo() {
  if (!state.infoBboxEl || !state.infoAreaEl) return;

  if (state.currentBbox === null) {
    state.infoBboxEl.style.display = 'none';
    state.infoAreaEl.style.display = 'none';
    return;
  }

  var minLng = state.currentBbox[0];
  var minLat = state.currentBbox[1];
  var maxLng = state.currentBbox[2];
  var maxLat = state.currentBbox[3];

  state.infoBboxEl.textContent = '选区: ' + minLng.toFixed(2) + '°~' + maxLng.toFixed(2) + '°, ' + minLat.toFixed(2) + '°~' + maxLat.toFixed(2) + '°';
  state.infoBboxEl.style.display = '';

  // 异步获取面积
  invoke('bbox_area', { bbox: [minLng, minLat, maxLng, maxLat] })
    .then(function(area) {
      if (state.infoAreaEl) {
        state.infoAreaEl.textContent = '面积: ' + formatArea(area);
        state.infoAreaEl.style.display = '';
      }
    })
    .catch(function(e) {
      console.error('[map] 获取面积失败:', e);
      if (state.infoAreaEl) {
        state.infoAreaEl.textContent = '面积: 计算失败';
        state.infoAreaEl.style.display = '';
      }
    });
}
