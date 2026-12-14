//! 构建脚本：把 `src/static/app_icon.ico` 嵌入 Windows 可执行文件资源，
//! 这样资源管理器 / 任务栏 / 标题栏显示的才是自定义图标。
//!
//! 非 Windows 平台不需要（也不支持）这一步。

fn main() {
    println!("cargo:rerun-if-changed=src/static/app_icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("src/static/app_icon.ico");
        res.set("ProductName", "Hosts 管理器");
        res.set("FileDescription", "Hosts 管理器 - 多环境切换");
        if let Err(err) = res.compile() {
            // 没有 rc.exe（缺 Windows SDK）时不让构建失败，只是没有图标
            println!("cargo:warning=嵌入图标失败: {err}");
        }
    }
}