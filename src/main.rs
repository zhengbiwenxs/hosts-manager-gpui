//! Hosts 管理器 - 多环境切换（GPUI 版，界面还原原 Python/Tkinter 版）

// release 构建使用 Windows GUI 子系统，启动时不再弹出黑色控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod manager;
mod ui;

use gpui_kit::{
    assets::Assets,
    component::theme::{Theme, ThemeMode},
    *,
};

use app::HostsApp;

/// 子进程不创建控制台窗口（CREATE_NO_WINDOW）
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Windows：非管理员运行时自动以管理员身份重启自身
#[cfg(windows)]
fn ensure_admin() {
    use std::os::windows::process::CommandExt;

    if std::env::args().any(|arg| arg == "--no-admin") {
        return;
    }
    let check = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let is_admin = matches!(&check, Ok(out) if String::from_utf8_lossy(&out.stdout).trim() == "True");
    if is_admin {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        // 注意：不能加 -WindowStyle Hidden，那会把新进程的主窗口也隐藏掉，表现为“启动没有界面”
        let launched = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("Start-Process -Verb RunAs -FilePath \"{}\"", exe.display()),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if launched {
            std::process::exit(0);
        }
    }
    // 提权失败（例如用户取消了 UAC 授权）：继续以当前权限启动界面，
    // 写入系统 hosts 时再提示需要管理员权限，避免“什么都没出现”
}

fn main() {
    #[cfg(windows)]
    ensure_admin();

    application().with_assets(Assets).run(|cx| {
        init(cx);
        // 强制浅色主题，与原 Tkinter 版观感一致
        Theme::change(ThemeMode::Light, None, cx);
        // 表格配色覆盖：选中行蓝底白字、表头浅灰（贴近原版 Treeview）
        ui::theme::apply_table_theme(cx);

        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("Hosts 管理器 - 多环境切换".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::centered(None, size(px(1050.), px(700.)), cx)),
            window_min_size: Some(size(px(950.), px(600.))),
            ..Default::default()
        };

        open_window(options, cx, |window, cx| cx.new(|cx| HostsApp::new(window, cx)))
            .detach_and_log_err(cx);
    });
}