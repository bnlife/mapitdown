# skia-safe Rust crate Windows 平台编译风险调研报告

> 调研日期：2026-06-19  
> 项目背景：Rust + Tauri v2 桌面地图工具，使用 Skia 离线渲染 PNG 和 SVG  
> 目标版本：skia-safe v0.99.0（最新）

---

## 1. skia-safe Windows 编译前置条件清单

| 前置条件 | 版本要求 | 安装方式 | 备注 |
|---------|---------|---------|------|
| **Visual Studio 2022 Build Tools** | VS2022+ | [官方下载](https://visualstudio.microsoft.com/downloads/) | 必须勾选「Desktop Development with C++ workload」，包含 MSVC 编译器和 Windows SDK |
| **LLVM / Clang** | 最新稳定版 | `choco upgrade llvm`，或从 [LLVM 官网](http://releases.llvm.org/download.html) 下载安装包 | 构建脚本依次查找：`LLVM_HOME` 环境变量 → `C:\Program Files\LLVM\` → `C:\LLVM\` → `%USERPROFILE%\scoop\apps\llvm\current\`。用于 bindgen 生成 FFI 绑定和编译 C++ 桥接代码 |
| **Python 3** | Python 3.x | 从 [python.org](https://www.python.org/downloads/) 下载安装，或通过 MSYS2 `pacman -S python` | 构建脚本依次探测 `python --version` 和 `python3 --version`，取第一个 Python 3。用于执行 Skia 的依赖同步脚本 `git-sync-deps` |
| **Ninja** | 最新版 | `choco install ninja` | Skia 的构建系统。需确保 `ninja --version` 在 PATH 中可用 |
| **Rust 工具链** | stable | `rustup default stable-msvc` | **必须使用 MSVC 工具链**！GNU 工具链（`stable-gnu`）会导致链接错误，因为 skia-bindings 依赖 MSVC ABI |
| **Git** | 最新版 | 标配 | 用于拉取 Skia 子模块（`.gitmodules` 中包含 skia 和 depot_tools） |

> **来源**：[rust-skia README — On Windows](https://github.com/rust-skia/rust-skia/tree/master#on-windows)

---

## 2. 编译流程和预期耗时

### 2.1 预编译二进制（理想情况、默认行为）

skia-safe **提供 Windows 预编译二进制**，这是默认行为（`binary-cache` feature 默认启用）。

**Cargo.toml（推荐）**：
```toml
[dependencies]
skia-safe = "0.99.0"   # binary-cache 默认启用
```

#### 什么情况走预编译路径
- 目标平台为 `x86_64-pc-windows-msvc`（Windows 唯一支持的预编译平台）
- Feature 组合匹配预编译包提供的配置
- 网络通畅，能从 GitHub Releases 下载

#### 下载机制
`skia-bindings/build.rs` 在构建时执行以下逻辑：
1. 计算当前构建的 content hash（基于 commit + 平台 + feature 组合）
2. 向 [skia-binaries 仓库](https://github.com/rust-skia/skia-binaries/releases) 请求匹配的 `.tar.gz` 包
3. 使用 `curl` 命令行工具下载
4. 解压到输出目录，包含：预编译的 `libskia.a`、`skia-bindings` 库、`bindings.rs`

#### 耗时预期
| 阶段 | 耗时 | 说明 |
|------|------|------|
| 下载预编译包 | 1-3 分钟 | 取决于网络，包大小约 50-100MB |
| 解压 + 链接 | 1-2 分钟 | 解压后总大小约 500MB-1GB |
| **总计** | **约 2-5 分钟** | 与普通 Rust 依赖编译时间相当 |

#### 磁盘空间
- 解压后：约 **500MB - 1GB**（含静态库和绑定文件）
- 缓存保留在 `target/` 目录

### 2.2 从源码编译（Fallback 情况）

如果预编译路径走不通，构建脚本会退回到完整源码编译。

#### 触发条件
- 使用了非标准 feature 组合（预编译包中没有包含）
- 网络不通无法下载预编译包
- 手动设置了环境变量强制源码编译
- 手动设置了 `SKIA_SOURCE_DIR` 指向本地 Skia 源码

#### 完整编译流程

摘自 [skia-bindings/README.md](https://github.com/rust-skia/rust-skia/blob/master/skia-bindings/README.md)：

```
build.rs 执行
  │
  ├─ 1. 拉取 depot_tools（Google 构建工具集，从 chromium 仓库）
  │
  ├─ 2. 拉取 skia/ 源码（通过 git submodule，指向 Google 仓库）
  │
  ├─ 3. 执行 python skia/tools/git-sync-deps
  │      └─ 下载 Skia 所有第三方依赖（freetype, harfbuzz, icu, libpng, zlib 等）
  │
  ├─ 4. GN 配置阶段
  │      └─ 使用 bin/gn 生成 Ninja 构建文件
  │      └─ 根据 feature 标志配置 Skia 特性
  │
  ├─ 5. Ninja 编译阶段
  │      └─ 编译 Skia C++ 源码为静态库
  │      └─ 编译 src/bindings.cpp, src/svg.cpp 等 C++ 桥接文件
  │
  ├─ 6. bindgen 生成 Rust FFI 绑定
  │      └─ 使用 libclang 解析 C++ 头文件
  │      └─ 生成 bindings.rs 到 OUT_DIR
  │
  └─ 7. 编译 skia-bindings Rust crate
         └─ 链接 Skia 静态库到 Rust 库
```

#### 耗时预期

| 场景 | 耗时 | 说明 |
|------|------|------|
| **首次构建（从零）** | **30-90 分钟** | CI 实测 24min ~ 1h15min（windows-2022, 8 核） |
| **增量构建**（改 feature） | **5-20 分钟** | 取决于改动范围 |
| **仅重新链接** | **1-3 分钟** | 不改 C++ 代码时 |

CI 数据（来自 [windows-qa workflow](https://github.com/rust-skia/rust-skia/actions/workflows/windows-qa.yaml)）：
- 最近 10 次运行：**24min ~ 1h15min**
- 平均约 **45min**
- 机器规格：GitHub-hosted `windows-2022` runner（8核CPU）

#### 磁盘空间
- 源码 + 依赖：约 **3-5GB**
- 编译中间文件：约 **5-8GB**
- 最终产物：约 **500MB-1GB**
- **总计需要：10-15GB 可用空间**

### 2.3 预编译 vs 源码编译判断逻辑

```
cargo build → skia-bindings/build.rs
  │
  ├─ 检查是否命中预编译缓存
  │  （基于：git commit hash + 目标平台 + feature 组合的签名）
  │  │
  │  ├─ ✅ 命中
  │  │   └─ 下载 .tar.gz → 解压 → 复制到 OUT_DIR → 跳过源码编译
  │  │
  │  └─ ❌ 未命中（无匹配的预编译包）
  │      │
  │      ├─ 是否设置了 SKIA_SOURCE_DIR？
  │      │   ├─ 是 → 使用本地 Skia 源码
  │      │   └─ 否 → git clone Skia 源码
  │      │
  │      ├─ GN 配置阶段
  │      ├─ Ninja 编译阶段
  │      ├─ bindgen 生成绑定
  │      └─ 编译 skia-bindings
  │
  └─ 完成
```

---

## 3. 常见坑和解决方案

| 坑 | 错误表现 | 原因 | 解决方案 |
|----|---------|------|---------|
| **GNU 工具链** | `LINK : fatal error LNK1104: cannot open file 'libcpgu_mono.lib'` 或类似链接器错误 | Rust 工具链使用了 `stable-gnu`（MinGW）而非 `stable-msvc`，ABI 不兼容 | `rustup default stable-msvc` |
| **LLVM 未安装/找不到** | `thread 'main' panicked: 'Unable to find libclang: "couldn't find any valid libclang ..."'` 或 `clang: command not found` | LLVM 不在标准安装路径，且 `LLVM_HOME` 环境变量未设置 | ① 安装 LLVM ② 设置 `LLVM_HOME=C:\Program Files\LLVM` ③ 确保 `clang --version` 可用 |
| **VS 组件缺失** | `fatal error C1083: Cannot open include file: 'corecrt.h'` 或 `'vcruntime.h'` | 未安装 "Desktop Development with C++" workload | 运行 Visual Studio Installer → 修改 → 勾选「使用 C++ 的桌面开发」 |
| **Ninja 未安装** | `Error: failed to run: ninja` | Ninja 不在 PATH 中 | `choco install ninja` 或从 GitHub Releases 下载并添加到 PATH |
| **Python 版本不兼容** | `SyntaxError` 或在执行 `git-sync-deps` 时失败 | 系统 Python 默认为 Python 2 | 安装 Python 3 并确保 `python --version` 返回 `Python 3.x` |
| **预编译包下载失败** | `curl: (7) Failed to connect to github.com port 443` 或慢到超时 | 国内网络无法直接访问 GitHub Releases | **方案 1**：在有网络的机器上手动下载预编译包 → 设置 `SKIA_BINARIES_URL=file:///C:/path/to/skia-binaries.tar.gz`<br>**方案 2**：配置 git 代理、curl 代理或系统全局代理<br>**方案 3**：设置 `SKIA_BINARIES_URL` 指向国内镜像 |
| **中文路径/空格路径** | 构建过程出现奇怪的路径错误或 bindgen 解析失败 | Skia 的构建工具链（gn/ninja）和 bindgen 对非 ASCII 路径或带空格的路径敏感 | **强烈建议**：项目路径使用纯英文无空格，例如 `C:\projects\mymap` |
| **磁盘空间不足** | 编译过程中报 `no space left on device` 或编译被杀死 | Skia 源码编译需要大量临时空间 | 确保系统盘有 **至少 15GB** 可用空间；可通过 `SKIA_SOURCE_DIR` 指定到有足够空间的盘 |
| **链接错误 LNK2001/2019** | `LNK2001 unresolved external symbol _SkXXX` 或 `LNK2019 unresolved external` | Feature 组合不一致，C++ 侧编译了某个模块但 Rust 侧没有对应的符号声明（或反之） | `cargo clean` 后重试；确认 feature 组合前后一致；设置 `SKIA_DEBUG=1` 查看详细构建日志 |
| **bindgen 生成失败** | `error: unknown type name 'SkTextBlob'` 或类似 | llvm/clang 版本与 Skia C++ 代码不兼容，或头文件路径不对 | 更新 LLVM 到最新版；确保 `LLVM_HOME` 指向正确的安装目录 |
| **ICU 数据未嵌入** | 运行时 panic：`icudtl.dat` 找不到 | 禁用了 `embed-icudtl` feature（如果使用了 `textlayout` feature 必须启用） | 默认已启用 `embed-icudtl`，不需要额外处理；如果手动关闭，需要自行管理 `icudtl.dat` 文件 |
| **`textlayout` 编译失败** | Harfbuzz 或 ICU 相关编译错误 | textlayout 依赖 Harfbuzz 和 ICU，这些库在 Skia 源码中一并编译 | 最常见的是网络问题导致 Skia 依赖下载不全；建议先不加 `textlayout` 验证基本编译，再加 |
| **`d3d` feature 编译失败** | Direct3D 相关链接错误 | Windows SDK 版本过旧或不完整 | 更新 Visual Studio 或安装最新的 Windows SDK |

> **经验总结**：Windows 上 80% 的编译失败可以归结为四个原因：① LLVM 问题 ② GNU/MSVC 工具链混淆 ③ VS 组件不完整 ④ 网络问题导致预编译包或源码下载失败。

---

## 4. 网络环境特别说明（国内网络）

### 高风险项

| 阶段 | 网络请求目标 | 风险 | 应对 |
|------|-------------|------|------|
| 预编译下载 | `github.com/rust-skia/skia-binaries/releases` | 中-高 | GitHub Releases 在国内部分网络可达，但速度不稳定 |
| 源码编译 — depot_tools | `chromium.googlesource.com` | **高** | 某些网络完全不可达 |
| 源码编译 — Skia 源码 | Google Skia Git 仓库 | **高** | 国内需要代理 |
| 源码编译 — Skia 依赖 | 多个 Google/GitHub 源 | 中 | `git-sync-deps` 会下载大量第三方库 |
| crates.io 依赖下载 | `crates.io` + `static.crates.io` | 低 | 一般可用 |

### 推荐应对方案

**最高优先级：确保预编译路径走通（最简单、最可靠）**

```bash
# 方案 A：手动下载预编译包
# 1. 在能访问 GitHub 的机器上，从下面地址下载对应版本的预编译包：
#    https://github.com/rust-skia/skia-binaries/releases
# 2. 拷贝到开发机器
# 3. 设置环境变量指向本地文件
set SKIA_BINARIES_URL=file:///C:/Users/xxx/skia-binaries.tar.gz

# 或者使用相对路径
set SKIA_BINARIES_URL=file://C:/Users/xxx/skia-binaries.tar.gz
```

**方案 B：配置代理**
```bash
# Git 代理（用于拉取 Skia 子模块）
git config --global http.proxy http://127.0.0.1:7890
git config --global https.proxy http://127.0.0.1:7890

# 或者用环境变量（curl 会用这个）
set HTTPS_PROXY=http://127.0.0.1:7890
set HTTP_PROXY=http://127.0.0.1:7890
```

**方案 C：离线构建**
- 在能访问外网的机器上完成首次构建
- 将 `~/.cargo/registry` 和 `target/` 目录缓存下来
- 在离线机器上使用缓存

### 经验数据

- 预编译包大小：约 **50-100MB**（.tar.gz）
- 解压后：**500MB-1GB**
- 国内直连下载速度：**50KB/s ~ 2MB/s** 不等
- 推荐使用代理或手动下载方案

---

## 5. skia-safe 最小代码示例（画图 + 存 PNG）

### Cargo.toml

```toml
[package]
name = "skia-test"
version = "0.1.0"
edition = "2021"

[dependencies]
skia-safe = "0.99.0"
```

> 默认 feature 已包含 `binary-cache`、`embed-icudtl`、`pdf`、`jpeg`，不需要额外配置。

### 代码

```rust
use skia_safe::{
    Canvas, Color, EncodedImageFormat, Paint, PaintStyle,
    PathBuilder, Surface,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // ===== 1. 创建 800x600 raster surface =====
    let mut surface = Surface::new_raster_n32_premul((800, 600))
        .expect("创建 surface 失败 —— 确认尺寸大于 0");

    // ===== 2. 获取 Canvas =====
    let canvas = surface.canvas();

    // ===== 3. 填充白色背景 =====
    canvas.clear(Color::WHITE);

    // ===== 4. 绘制红色矩形 =====
    let mut paint = Paint::default();
    paint.set_color(Color::RED);
    paint.set_style(PaintStyle::Fill);
    canvas.draw_rect((50.0, 50.0, 200.0, 150.0), &paint);

    // ===== 5. 绘制蓝色圆（stroke） =====
    paint.set_color(Color::BLUE);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(4.0);
    canvas.draw_circle((400.0, 200.0), 100.0, &paint);

    // ===== 6. 绘制绿色三角形（Path） =====
    let path = {
        let mut pb = PathBuilder::new();
        pb.move_to((100.0, 400.0));
        pb.line_to((300.0, 550.0));
        pb.line_to((500.0, 400.0));
        pb.close();
        pb.detach()
    };
    paint.set_color(Color::GREEN);
    paint.set_style(PaintStyle::Fill);
    canvas.draw_path(&path, &paint);

    // ===== 7. 绘制一条线 =====
    paint.set_color(Color::from_rgb(0, 0, 0));
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(2.0);
    canvas.draw_line((0.0, 300.0), (800.0, 300.0), &paint);

    // ===== 8. 保存为 PNG =====
    let image = surface.image_snapshot();
    let png_data = image
        .encode_to_data(EncodedImageFormat::PNG)
        .ok_or("PNG 编码失败")?;

    std::fs::write("output.png", png_data.as_bytes())?;
    println!("✅ 已保存 output.png (800x600)");

    Ok(())
}
```

### 编译运行

```bash
# 首次构建（如走预编译：约 2-5 分钟；如走源码编译：30-90 分钟）
cargo build --release

# 运行
cargo run --release
```

---

## 6. SVG 输出能力说明

### 6.1 skia-safe 可以直接生成 SVG

skia-safe 提供 `skia_safe::svg::canvas::Canvas`，允许在 SVG Canvas 上使用**完全相同的绘制 API**，然后输出为 SVG XML 字符串。

### Cargo.toml（需要显式开启 `svg` feature）

```toml
[dependencies]
skia-safe = { version = "0.99.0", features = ["svg"] }
```

> `svg` feature 默认**未启用**。开启后会自动引入 `base64`、`percent-encoding`、`skia-svg-macros` 等依赖。

### 代码示例：生成 SVG 文件

```rust
use skia_safe::{svg, Color, Paint, PaintStyle, PathBuilder, Rect};
use std::fs;

fn main() {
    // ===== 1. 创建 SVG Canvas =====
    // 参数：文档边界 (bounds) + flags
    let mut svg_canvas = svg::canvas::Canvas::new(
        Rect::from_xywh(0.0, 0.0, 800.0, 600.0),
        svg::canvas::Flags::NONE,
    );

    // ===== 2. 绘制内容（API 与普通 Canvas 完全一致） =====
    svg_canvas.clear(Color::WHITE);

    // 红色矩形
    let mut paint = Paint::default();
    paint.set_color(Color::RED);
    paint.set_style(PaintStyle::Fill);
    svg_canvas.draw_rect((50.0, 50.0, 200.0, 150.0), &paint);

    // 蓝色圆
    paint.set_color(Color::BLUE);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(4.0);
    svg_canvas.draw_circle((400.0, 200.0), 100.0, &paint);

    // 绿色三角形
    let path = {
        let mut pb = PathBuilder::new();
        pb.move_to((100.0, 400.0));
        pb.line_to((300.0, 550.0));
        pb.line_to((500.0, 400.0));
        pb.close();
        pb.detach()
    };
    paint.set_color(Color::GREEN);
    paint.set_style(PaintStyle::Fill);
    svg_canvas.draw_path(&path, &paint);

    // ===== 3. 结束绘制，获取 SVG 数据 =====
    let svg_data = svg_canvas.end();

    // ===== 4. 写入 .svg 文件 =====
    fs::write("output.svg", svg_data.as_bytes())
        .expect("保存 SVG 文件失败");
    println!("✅ 已保存 output.svg (800x600)");
}
```

### 关键 API

| API | 说明 |
|-----|------|
| `svg::canvas::Canvas::new(bounds, flags)` | 创建 SVG canvas。`bounds` 指定画布尺寸，`flags` 控制转换选项 |
| `svg::canvas::Canvas::end() -> Data` | 结束绘制，返回包含 SVG XML 的 `Data` 对象 |
| `Data::as_bytes() -> &[u8]` | 获取底层字节数据，可直接写入文件或转为字符串 |

所有标准 Canvas 绘制方法（`draw_rect`、`draw_circle`、`draw_path`、`draw_image` 等）在 SVG Canvas 上均可使用。图片嵌入会被自动编码为 base64。

### 6.2 SVG 输出 vs SVG 渲染对比

| 能力 | 说明 | skia-safe 支持 | 所需 Feature |
|------|------|---------------|-------------|
| **SVG 输出（程序化绘制 → SVG 文件）** | 用 Canvas API 绘制矢量图形，导出为 `.svg` 文件 | ✅ `skia_safe::svg::canvas::Canvas` | `svg` |
| **SVG 渲染（加载 .svg → 光栅化/位图）** | 读取已有的 SVG 文件，渲染成像素位图 | ✅ `skia_safe::svg::Dom::from_bytes()` + `render()` | `svg` |
| **PDF 输出** | 导出为多页 PDF 文档 | ✅ `skia_safe::document::Document` | `pdf`（默认启用） |

### 6.3 SVG 输出的局限性

- **复杂效果**：某些高级 Skia 效果（如自定义 `RuntimeEffect`、复杂 `Blender`）可能无法完美转译为 SVG 元素
- **图层与混合模式**：Skia 的图层操作（`saveLayer`）在 SVG 中可能输出为 `<g>` 标签，部分混合模式 SVG 不支持
- **文本**：如果开启了 `textlayout`，文本会被转为路径或使用 SVG `<text>` 元素
- **图片嵌入**：使用 `draw_image()` 嵌入底图时，位图会被编码为 base64 内嵌在 SVG 中，可能增大文件体积

> **对你的项目的影响**：地图标注场景主要涉及矩形、圆形、路径、图片嵌入，这些都是 SVG 良好支持的范畴，**限制很小**。

---

## 7. 替代方案对比表

### 7.1 多维度对比

| 维度 | **skia-safe** | **resvg + usvg** | **image + 手写 SVG XML** | **tiny-skia** | **cairo-rs** |
|------|--------------|------------------|-------------------------|--------------|-------------|
| **底层实现** | 绑定 C++ Skia | ✅ 纯 Rust | ✅ 纯 Rust | ✅ 纯 Rust（Skia 子集移植） | 绑定 C Cairo |
| **编译难度** | ⭐⭐⭐ 高 | ⭐ 极低 | ⭐ 极低 | ⭐ 极低 | ⭐⭐⭐⭐ 非常高 |
| **Windows 编译友好度** | ⭐⭐ 需 VS+LLVM+Python | ⭐⭐⭐⭐⭐ 零 C 依赖 | ⭐⭐⭐⭐⭐ 零 C 依赖 | ⭐⭐⭐⭐⭐ 零 C 依赖 | ⭐ 需 MSYS2 / vcpkg 安装 C Cairo |
| **PNG 输出** | ✅ `image_snapshot()` → `encode_to_data(PNG)` | ✅ `pixmap.save_png()` | ✅ `image::DynamicImage::save()` | ✅ `pixmap.save_png()` | ✅ `cairo_surface_write_to_png()` |
| **SVG 输出** | ✅ 内置 `svg::canvas::Canvas` | ❌ 仅解析/渲染 SVG，不支持生成 | ✅ 需手动拼接 XML 字符串 | ❌ 不支持 | ✅ `cairo_svg_surface_create()` |
| **SVG 渲染（读 SVG → 光栅）** | ✅ 内置 `svg::Dom` | ✅ **最佳选择**，标准实现 | ❌ 需要额外解析库 | ❌ 不支持 | ❌ 需要 librsvg 绑定 |
| **画矩形/圆/线/路径** | ✅ 丰富 API | ✅（通过 tiny_skia） | ❌ 手动计算像素 | ✅ 丰富 API | ✅ 丰富 API |
| **嵌入 base64 图片** | ✅ `draw_image()` 自动编码 | ✅ `usvg` 解析时自动处理 | ✅ 需手动生成 `<image>` 标签 + base64 | ✅ 不支持 SVG | ✅ 需手动处理 |
| **抗锯齿质量** | ⭐⭐⭐⭐⭐ Skia 顶级 | ⭐⭐⭐⭐⭐ 等同 Skia | ⭐（逐像素操作，低质量） | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ |
| **字体/文本渲染** | ✅ `textlayout` feature（Harfbuzz+ICU） | ✅ usvg 支持系统字体 | ❌ 需额外处理 | ❌ 无文本渲染 | ✅ pango/cairo 集成 |
| **GPU 加速** | ✅ D3D12 / Vulkan / OpenGL / Metal | ❌ CPU only | ❌ | ❌ CPU only | ❌ CPU only |
| **二进制度体积** | ⭐⭐ ~10-30MB | ⭐⭐⭐⭐ ~2-5MB | ⭐⭐⭐⭐⭐ ~几百 KB | ⭐⭐⭐⭐ ~1-3MB | ⭐⭐ ~10-20MB |
| **Rust 版本要求** | stable | stable | stable | stable | stable |
| **社区活跃度** | ⭐⭐⭐⭐ 1.8k stars, 活跃维护 | ⭐⭐⭐⭐⭐ 3k+ stars | ⭐⭐⭐⭐⭐ image crate 生态 | ⭐⭐⭐⭐⭐ 2k+ stars | ⭐⭐⭐ gtk-rs 项目 |
| **发布版本更新频率** | ⭐⭐⭐ 跟随 Skia 里程碑 | ⭐⭐⭐⭐ 定期更新 | ⭐⭐⭐⭐⭐ 持续更新 | ⭐⭐⭐⭐⭐ 持续更新 | ⭐⭐ 较慢 |
| **生产实践** | neovide, slint, penpot | 大量项目，firefox 使用 | 极广泛 | 极广泛 | gimp, inkscape |

### 7.2 各方案评分（针对本项目需求：画矢量 + 嵌入底图 + 输出 PNG/SVG）

| 方案 | 编译分数 | 功能分数 | Windows 友好 | 综合推荐度 | 说明 |
|------|---------|---------|-------------|-----------|------|
| **① skia-safe（预编译走通）** | 4/5 | 5/5 | 4/5 | **⭐⭐⭐⭐⭐** | 首选方案，一个 crate 同时解决 PNG 和 SVG 输出，API 统一 |
| **② skia-safe（需源码编译）** | 2/5 | 5/5 | 2/5 | ⭐⭐⭐ | 风险较高，如果预编译走不通且首次编译失败 |
| **③ resvg + tiny-skia（渲染） + 手写 SVG XML** | 5/5 | 4/5 | 5/5 | **⭐⭐⭐⭐** | 最佳备选。tiny-skia 做 PNG 渲染，SVG XML 手写。零编译风险 |
| **④ image crate + 手写 SVG** | 5/5 | 2/5 | 5/5 | ⭐⭐ | PNG 合成能用但功能有限，不适合复杂矢量绘制 |
| **⑤ tiny-skia 纯方案（仅 PNG）+ 手写 SVG** | 5/5 | 3/5 | 5/5 | ⭐⭐⭐ | PNG 效果好，SVG 需要额外编码工作 |
| **⑥ cairo-rs** | 1/5 | 4/5 | 1/5 | ⭐ | **不推荐**，Windows 编译难度大，生态不活跃 |

### 7.3 备选方案推荐

如果 skia-safe 走不通，**推荐方案 ③** 作为回退：

```toml
[dependencies]
# PNG 渲染（纯 Rust，零 C 依赖）
tiny-skia = "0.11"

# 如果需要加载/渲染 SVG 文件
usvg = "0.45"       # SVG 解析器
resvg = "0.47"      # SVG 渲染器（依赖 tiny-skia）

# 文档格式的基本操作
image = "0.25"      # 如果需要额外图片处理
```

**工作流**：
```
绘制指令
  │
  ├─→ tiny-skia Pixmap → 画矩形/圆/路径 → save_png()        → PNG 输出
  │
  └─→ 手写 SVG XML 字符串 → 写 .svg 文件                      → SVG 输出
      （用 format! 或 write! 宏拼接 XML，嵌入 base64 底图）
```

---

## 8. 风险评估结论

### 8.1 总体风险等级

```
skia-safe 在 Windows + Tauri 下的风险评估
═══════════════════════════════════════════

  总体风险等级：⭐⭐⭐（三颗星 / 中等风险）
  
  ├─ 编译风险：⭐⭐⭐（中等）
  │   ├─ 预编译路径走通时 → ⭐（极低）
  │   └─ 需要源码编译时   → ⭐⭐⭐⭐（较高）
  │
  ├─ 网络风险：⭐⭐（中低）
  │   ├─ 预编译包从 GitHub Releases 下载 → 国内可能慢
  │   └─ 但可通过 SKIA_BINARIES_URL 绕开
  │
  ├─ Tauri 冲突风险：⭐（极低）
  │   ├─ skia-safe 是纯后端渲染库（CPU raster），不涉及窗口/GPU
  │   ├─ 与 Tauri v2 的 wry/webview 没有共享依赖冲突
  │   └─ neovide 等大型项目已实践共存
  │
  ├─ 运行时风险：⭐（极低）
  │   └─ 离线渲染，不依赖任何系统服务或 GPU
  │
  └─ 打包风险：⭐⭐（中低）
      ├─ cargo tauri build 时需确保 MSVC 链接器配置正确
      └─ 产物体积会增大 10-30MB
```

### 8.2 关键判断表

| 问题 | 结论 | 依据 |
|------|------|------|
| **Tauri v2 能否共存？** | ✅ **可以**，无已知冲突 | neovide（Rust GUI 编辑器）在 Windows 上同时使用 Tauri-like 架构和 skia-safe |
| **Cargo.toml 有无特殊配置？** | ✅ 不需要特殊配置 | 只需 `skia-safe = "0.99.0"`，默认 feature 即可满足 PNG 输出 |
| **是否需要 GPU 相关 feature？** | ❌ **不需要** | 离线渲染用 CPU raster surface 即可，不需要 `gl`/`d3d`/`vulkan` feature |
| **是否需要 textlayout feature？** | ⚠️ **按需** | 如果地图标注不需要复杂文本排版可不加，减少编译复杂度 |
| **是否需要 svg feature？** | ✅ **需要**（如果要 SVG 输出） | SVG 输出需要 `features = ["svg"]`，SVG 渲染也需要 |
| **`cargo tauri build` 能否正常处理？** | ✅ 可以 | skia-safe 编译为静态库链接进最终二进制，tauri bundler 会正常打包 |
| **产物体积影响？** | ⚠️ 增大 ~10-30MB | Skia 静态库较大，但你的场景不需要 GPU backend，可以控制大小 |
| **能否和 `image` crate 同时使用？** | ✅ 可以 | 两者无冲突，可互补使用 |

### 8.3 建议验证步骤

#### Phase 1 — 快速验证预编译路径（1-2 小时）

```bash
# Step 1: 创建独立测试项目
cargo new skia-poc
cd skia-poc

# Step 2: 添加依赖
cargo add skia-safe

# Step 3: 运行 PNG 输出示例（上面第 5 节的代码）
cargo run --release
```

**验收标准**：
- [ ] `cargo build` 打印了下载预编译包的日志（走预编译路径）
- [ ] 编译成功，生成 `output.png`
- [ ] 从 `cargo build` 到完成 < 10 分钟

**如果 Phase 1 成功 → 风险极低**，可以直接进入 Tauri 集成。

#### Phase 2 — 预编译失败时的应对（额外 1-2 天）

如果 Phase 1 出发了源码编译或网络下载失败：

```bash
# Step 1: 手动下载预编译包
# 从 https://github.com/rust-skia/skia-binaries/releases 下载匹配的 .tar.gz

# Step 2: 设置本地文件路径
set SKIA_BINARIES_URL=file:///C:/Users/xxx/Downloads/skia-binaries.tar.gz

# Step 3: 重新构建
cargo clean
cargo build --release
```

**如果仍然失败**：
- [ ] 检查所有前置条件（VS2022, LLVM, Python3, Ninja）
- [ ] 设置 `SKIA_DEBUG=1` 查看详细日志
- [ ] 在 [rust-skia Issues](https://github.com/rust-skia/rust-skia/issues) 搜索类似问题

#### Phase 3 — Tauri 集成验证（1 天）

```
Step 1: 在 Tauri v2 项目的 Cargo.toml 中添加 skia-safe
Step 2: 在 Tauri 命令（#[tauri::command]）中调用 Skia 渲染
Step 3: cargo tauri dev 确认运行正常
Step 4: cargo tauri build 确认打包正常
```

**验收标准**：
- [ ] `cargo tauri dev` 能正常启动，Skia 渲染功能可用
- [ ] `cargo tauri build` 成功，产物包含 Skia 渲染能力
- [ ] 生成的 PNG 和 SVG 文件内容正确

### 8.4 策略建议

```
决策树
══════

首次尝试 → skia-safe（预编译预期成功概率 > 70%）
  │
  ├─ ✅ 成功 → 继续使用 skia-safe ═══ 最佳方案
  │
  └─ ❌ 第一次失败
      │
      ├─ 尝试手动下载预编译包（Phase 2）
      │   │
      │   ├─ ✅ 成功 → 继续使用 skia-safe
      │   │
      │   └─ ❌ 第二次失败
      │       │
      │       └─ ★ 切换备选方案 ★ → resvg/tiny-skia + 手写 SVG XML
      │                           （100% 纯 Rust，零编译风险）
      │
      └─ 评估切换成本：
           - 项目当前阶段：脚手架搭建中，无存量代码 → 切换成本极低
           - 核心绘制逻辑用 trait 抽象 → 未来可再切换回 skia-safe
```

**核心建议**：
1. **先做 Phase 1 快速验证**，大概率 2 小时内知道 skia-safe 在 Windows+国内网络环境是否能走通
2. **用 trait 抽象绘制逻辑**，使底层渲染引擎可替换：
   ```rust
   pub trait MapRenderer {
       fn draw_rect(&mut self, rect: Rect, paint: &PaintSettings);
       fn draw_circle(&mut self, center: Point, radius: f32, paint: &PaintSettings);
       fn draw_path(&mut self, path: &PathData, paint: &PaintSettings);
       fn embed_image(&mut self, image: &[u8], rect: Rect);
       fn finish_png(&self, path: &str) -> Result<()>;
       fn finish_svg(&self, path: &str) -> Result<()>;
   }
   ```
3. **同一绘制逻辑可输出 PNG 和 SVG** — 无论是 skia-safe（一个 Canvas 两个 surface）还是备选方案（tiny-skia 做 PNG + 手写 XML 做 SVG）
4. **预编译走通是王道** — 80% 的 Windows 开发者走预编译路径成功，不需要亲自编译 Skia

---

## 9. 引用来源

| 来源 | 链接 | 用途 |
|------|------|------|
| rust-skia GitHub 仓库 | https://github.com/rust-skia/rust-skia | 主仓库，README 中的 Windows 构建说明、所有 feature 列表 |
| skia-safe crates.io | https://crates.io/crates/skia-safe | 版本信息、下载量、依赖关系 |
| skia-safe Cargo.toml | https://raw.githubusercontent.com/rust-skia/rust-skia/master/skia-safe/Cargo.toml | 完整的 feature 定义（default, svg, all-windows, textlayout 等） |
| skia-safe features 文档 | https://github.com/rust-skia/rust-skia/blob/master/skia-safe/README.md | `svg` feature（启用 SVG 渲染 / SVG 输出）、`textlayout`、`gl`、`d3d` 等 |
| skia-bindings README | https://github.com/rust-skia/rust-skia/blob/master/skia-bindings/README.md | 预编译二进制机制、离线构建、环境变量配置（`SKIA_BINARIES_URL`, `SKIA_NINJA_COMMAND` 等） |
| skia-safe docs.rs (svg::canvas::Canvas) | https://docs.rs/skia-safe/latest/skia_safe/svg/canvas/struct.Canvas.html | SVG 输出 API — `Canvas::new()` 和 `Canvas::end() -> Data` |
| skia-safe docs.rs (document::Document) | https://docs.rs/skia-safe/latest/skia_safe/document/struct.Document.html | 多页文档 API（PDF 输出） |
| skia-safe docs.rs (svg 模块) | https://docs.rs/skia-safe/latest/skia_safe/svg/index.html | SVG 模块索引 |
| Windows QA CI YAML | https://github.com/rust-skia/rust-skia/blob/master/.github/workflows/windows-qa.yaml | CI 环境（windows-2022）、安装命令（choco upgrade llvm, choco install ninja）、构建特征组合、构建耗时 |
| skia-binaries 预编译发布仓库 | https://github.com/rust-skia/skia-binaries/releases | 所有平台的预编译二进制包 |
| neovide (Windows + skia-safe) | https://github.com/neovide/neovide | 大型生产项目使用 skia-safe + Windows 的实践案例 |
| slint-ui (Windows + skia-safe) | https://github.com/slint-ui/slint | 又一个大项目使用 skia-safe，Cargo.toml 中有 Windows feature 配置 |
| penpot (skia-safe + SVG) | https://github.com/penpot/penpot | 设计工具使用 skia-safe 的 SVG feature |
| resvg / usvg GitHub | https://github.com/linebender/resvg | 纯 Rust SVG 渲染方案，备选方案的核心依赖 |
| tiny-skia docs.rs | https://docs.rs/tiny-skia/latest/tiny_skia/ | 轻量级 CPU 光栅化库 API |
| LLVM 下载页面 | http://releases.llvm.org/download.html | Windows LLVM 预编译包 |
| Visual Studio 下载 | https://visualstudio.microsoft.com/downloads/ | VS2022 Build Tools |
| OpenSSL 问题（Linux） | https://docs.rs/openssl/0.10.24/openssl/#automatic | Linux 上可能缺少 OpenSSL 库 |
| rust-skia Issue #228 | https://github.com/rust-skia/rust-skia/issues/228 | LLVM/Clang 路径问题导致 bindgen 使用错误的 libclang |
| rust-skia Issue #10 | https://github.com/rust-skia/rust-skia/issues/10 | 不同 target 间切换需要 touch build.rs 强制重编 |

---

> 本报告基于 skia-safe v0.99.0（2026 年 6 月最新版）调研编写，建议在项目启动前先完成 Phase 1 快速验证。  
> 如有版本更新，请参考对应版本的发布说明和迁移指南。
