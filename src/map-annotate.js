import * as logger from './logger.js';

// 标注模块

import { state } from './map.js';

const { invoke } = window.__TAURI__.core;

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
export function clearAllAnnotations() {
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

// ============================================
// 标注交互
// ============================================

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
