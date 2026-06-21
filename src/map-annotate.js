import * as logger from './logger.js';

// 标注模块

import { state } from './map.js';

// ============================================
// 自定义弹窗
// ============================================

/** 创建/复用弹窗 DOM，返回 { overlay, input, confirmBtn, cancelBtn } */
function getDialog() {
  var existing = document.getElementById('annotate-dialog-overlay');
  if (existing) existing.remove();

  var overlay = document.createElement('div');
  overlay.className = 'annotate-overlay';
  overlay.id = 'annotate-dialog-overlay';

  var dialog = document.createElement('div');
  dialog.className = 'annotate-dialog';

  var label = document.createElement('div');
  label.className = 'dialog-label';

  var input = document.createElement('input');
  input.type = 'text';
  input.id = 'annotate-dialog-input';

  var actions = document.createElement('div');
  actions.className = 'dialog-actions';

  var cancelBtn = document.createElement('button');
  cancelBtn.className = 'dialog-btn';
  cancelBtn.textContent = '取消';
  cancelBtn.type = 'button';

  var confirmBtn = document.createElement('button');
  confirmBtn.className = 'dialog-btn primary';
  confirmBtn.textContent = '确定';
  confirmBtn.type = 'button';

  actions.appendChild(cancelBtn);
  actions.appendChild(confirmBtn);
  dialog.appendChild(label);
  dialog.appendChild(input);
  dialog.appendChild(actions);
  overlay.appendChild(dialog);
  document.body.appendChild(overlay);

  return { overlay, dialog, label, input, confirmBtn, cancelBtn };
}

/** 弹出文本输入框，返回 Promise<string|null> */
function showTextDialog(message, defaultValue) {
  return new Promise(function(resolve) {
    var el = getDialog();
    el.label.textContent = message;
    el.input.placeholder = '输入标注内容';
    el.input.value = defaultValue || '';
    el.input.focus();
    el.input.select();

    function cleanup(result) {
      el.overlay.remove();
      resolve(result);
    }

    el.confirmBtn.addEventListener('click', function() {
      cleanup(el.input.value);
    });
    el.cancelBtn.addEventListener('click', function() {
      cleanup(null);
    });
    el.overlay.addEventListener('mousedown', function(e) {
      if (e.target === el.overlay) cleanup(null);
    });
    el.input.addEventListener('keydown', function(e) {
      if (e.key === 'Enter') cleanup(el.input.value);
      if (e.key === 'Escape') cleanup(null);
    });
  });
}

/** 弹出确认框，返回 Promise<boolean> */
function showConfirmDialog(message) {
  return new Promise(function(resolve) {
    var el = getDialog();
    el.input.style.display = 'none';
    el.label.textContent = message;

    function cleanup(result) {
      el.overlay.remove();
      resolve(result);
    }

    el.confirmBtn.addEventListener('click', function() {
      cleanup(true);
    });
    el.cancelBtn.addEventListener('click', function() {
      cleanup(false);
    });
    el.overlay.addEventListener('mousedown', function(e) {
      if (e.target === el.overlay) cleanup(false);
    });
    el.input.addEventListener('keydown', function(e) {
      if (e.key === 'Enter') cleanup(true);
      if (e.key === 'Escape') cleanup(false);
    });
  });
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
    showConfirmDialog('删除此标注？').then(function(ok) {
      if (ok) {
        marker.remove();
        var idx = state.annotations.indexOf(ann);
        if (idx !== -1) state.annotations.splice(idx, 1);
      } else {
        showTextDialog('编辑标注：', ann.text).then(function(newText) {
          if (newText !== null && newText.trim() !== '') {
            ann.text = newText.trim();
            el.querySelector('.annotation-label').textContent = ann.text;
          }
        });
      }
    });
  });

  state.annotations.push(ann);
}

/** 清空所有标注（仅内存） */
export function clearAllAnnotations() {
  state.annotations.forEach(function(ann) {
    ann.marker.remove();
  });
  state.annotations = [];
  logger.info('[map] 已清空所有标注');
}

// ============================================
// 标注交互
// ============================================

/** 处理标注单击：弹输入框，创建标注 */
function handleAnnotateClick(e) {
  if (!state.mapInstance) return;

  showTextDialog('输入标注文本：').then(function(text) {
    if (text === null || text.trim() === '') return;
    text = text.trim();

    var rect = document.getElementById('map').getBoundingClientRect();
    var point = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    var lngLat = state.mapInstance.unproject(point);

    createAnnotation(lngLat.lng, lngLat.lat, text);
  });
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
