import * as logger from './logger.js';

// 信息层模块（鼠标坐标、选区信息、比例尺）

import { state, formatArea } from './map.js';

const { invoke } = window.__TAURI__.core;

// ============================================
// 经典测绘比例尺控件（├──────┤ bar scale）
// ============================================

// bar 固定像素宽度（粗暴稳定方案）：bar 物理宽度恒定，只让文字随缩放变。
// 彻底杜绝缩放时 bar 抖动。代价：bar 长度与标注数值非精确对应，目测够用。
var FIXED_BAR_PX = 70;

function formatScaleDistance(meters) {
  // 按量级取整，保证数字位数稳定、不出现一长串小数
  if (meters >= 10000) {
    return Math.round(meters / 1000) + ' km';      // ≥10km：取整（"43 km"、"5000 km"）
  }
  if (meters >= 1000) {
    return (meters / 1000).toFixed(1) + ' km';     // 1–10km：一位小数（"4.3 km"）
  }
  return Math.round(meters) + ' m';                // <1km：取整米（"423 m"）
}

/**
 * 经典 bar scale 控件：├──────┤，文本在上。
 * 监听 moveend：缩放/平移动画结束后才更新一次，避免缩放过程中宽度乱跳。
 * 挂到 #scale-host（左下角 info-stack 内，坐标条下方独立一块）。
 */
function createScaleBarControl() {
  return {
    _container: null,
    _labelEl: null,
    _barWidthEl: null,

    onAdd: function(map) {
      this._container = document.createElement('div');
      this._container.className = 'scale-bar-control';

      var label = document.createElement('div');
      label.className = 'scale-label';
      label.textContent = '—';

      var barWrap = document.createElement('div');
      barWrap.className = 'scale-bar';
      var line = document.createElement('span'); // 中间横线，宽度由 JS 设定
      barWrap.appendChild(line);

      this._container.appendChild(label);
      this._container.appendChild(barWrap);
      this._labelEl = label;
      this._barWidthEl = line;

      // 用 moveend：缩放/平移结束后才重算，过程中不抖
      this._onMoveEnd = this._update.bind(this, map);
      map.on('moveend', this._onMoveEnd);
      this._update(map);
      return this._container;
    },

    onRemove: function(map) {
      if (this._onMoveEnd) {
        map.off('moveend', this._onMoveEnd);
        this._onMoveEnd = null;
      }
      if (this._container && this._container.parentNode) {
        this._container.parentNode.removeChild(this._container);
      }
    },

    _update: function(map) {
      // 中心点纬度处的每像素米数
      var centerLngLat = map.getCenter();
      var y = map.project(centerLngLat).y;
      var leftLngLat = map.unproject({ x: 0, y: y });
      var rightLngLat = map.unproject({ x: 100, y: y });
      var metersPerPixel = (function(a, b) {
        // haversine
        var R = 6371000;
        var dLat = (b.lat - a.lat) * Math.PI / 180;
        var dLng = (b.lng - a.lng) * Math.PI / 180;
        var sinDLat = Math.sin(dLat / 2);
        var sinDLng = Math.sin(dLng / 2);
        var h = sinDLat * sinDLat + Math.cos(a.lat * Math.PI / 180) * Math.cos(b.lat * Math.PI / 180) * sinDLng * sinDLng;
        return 2 * R * Math.asin(Math.sqrt(h)) / 100;
      })(leftLngLat, rightLngLat);

      // bar 宽度固定，只更新它实际代表的距离文字
      var meters = metersPerPixel * FIXED_BAR_PX;
      this._barWidthEl.style.width = FIXED_BAR_PX + 'px';
      this._labelEl.textContent = formatScaleDistance(meters);
    }
  };
}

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

  // 比例尺：经典 bar scale，挂到左下角 info-stack 内的 #scale-host（坐标条下方，独立一块）
  var scaleHost = document.getElementById('scale-host');
  if (scaleHost) {
    var ctrl = createScaleBarControl();
    var scaleEl = ctrl.onAdd(state.mapInstance);
    scaleHost.appendChild(scaleEl);
    // 记录以便必要时清理（当前页面级单例，省略 onRemove）
    state._scaleCtrl = ctrl;
  }

  logger.info('[map] 画布信息层已初始化');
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
      logger.error('[map] 获取面积失败:', e);
      if (state.infoAreaEl) {
        state.infoAreaEl.textContent = '面积: 计算失败';
        state.infoAreaEl.style.display = '';
      }
    });
}
