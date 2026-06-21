// 日志双写封装：console 立即输出 + Tauri plugin-log 写日志文件
// 不 import npm 包（项目无构建工具，bare import 浏览器无法解析）
// 用 window.__TAURI__ 全局对象（withGlobalTauri: true）

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// plugin-log 的日志级别常量（来自 plugin-log 源码）
const LEVEL_TRACE = 1;
const LEVEL_DEBUG = 2;
const LEVEL_INFO = 3;
const LEVEL_WARN = 4;
const LEVEL_ERROR = 5;

let attached = false;

// 启动时调一次，让 Rust 侧日志也转发到浏览器 console
export async function initLogger() {
  if (!attached) {
    try {
      await listen('log://log', (event) => {
        const { level, message } = event.payload;
        // 去掉 ANSI 转义码
        const clean = message.replace(
          /[\u001b\u009b][[()#;?]*(?:[0-9]{1,4}(?:;[0-9]{0,4})*)?[0-9A-ORZcf-nqry=><]/g,
          ''
        );
        switch (level) {
          case LEVEL_TRACE: console.log(clean); break;
          case LEVEL_DEBUG: console.debug(clean); break;
          case LEVEL_INFO: console.info(clean); break;
          case LEVEL_WARN: console.warn(clean); break;
          case LEVEL_ERROR: console.error(clean); break;
        }
      });
      attached = true;
    } catch (e) {
      // attachConsole 失败不阻塞启动
      console.warn('[logger] attachConsole 失败，仅用 console:', e);
    }
  }
}

// 双写：console 立即输出 + tauri log 写文件
// tauri log 失败不阻塞（可能非 Tauri 环境）
function wrapConsole(consoleFn, level) {
  return (...args) => {
    consoleFn(...args);
    // tauri log 只接受字符串，把多参数拼成一条
    const msg = args.map(a => typeof a === 'string' ? a : JSON.stringify(a)).join(' ');
    invoke('plugin:log|log', { level, message: msg }).catch(() => {});
  };
}

export const debug = wrapConsole(console.log, LEVEL_DEBUG);
export const info = wrapConsole(console.log, LEVEL_INFO);
export const warn = wrapConsole(console.warn, LEVEL_WARN);
export const error = wrapConsole(console.error, LEVEL_ERROR);
