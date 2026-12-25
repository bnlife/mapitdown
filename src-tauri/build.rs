fn main() {
    // tauri-build 只监听 tauri.conf.json / capabilities，不监听图标文件；
    // 手动声明后，替换 icons/ 下的图标才会触发 build.rs 重跑并重编 exe 图标资源。
    for f in [
        "icons/icon.ico",
        "icons/icon.icns",
        "icons/icon.png",
        "icons/32x32.png",
        "icons/128x128.png",
        "icons/128x128@2x.png",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
    tauri_build::build()
}
