//! 界面渲染（对应原 Tkinter 版的整体布局）

pub(crate) mod theme;
mod dialogs;
mod panels;
pub(crate) mod tables;

use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::component::Sizable;
use gpui_kit::*;

use crate::app::{HostsApp, StatusKind, SyncState};

/// 整体页面：标题栏 → 工具栏 → 左右分栏 → （可选）模态对话框
pub(crate) fn render(app: &mut HostsApp, cx: &mut Context<HostsApp>) -> Div {
    let (sync_text, sync_color) = match app.sync {
        SyncState::Synced => ("🟢 已同步", theme::GREEN),
        SyncState::Dirty => ("🟡 有未应用的更改", theme::AMBER),
        SyncState::Unknown => ("⚠️ 状态检测失败", theme::RED),
    };
    let status_color = match app.status.kind {
        StatusKind::Info => theme::TEXT_MUTED,
        StatusKind::Success => theme::GREEN,
        StatusKind::Error => theme::RED,
    };

    let title_bar = h_flex()
        .w_full()
        .px_3()
        .pt_2()
        .pb_1()
        .items_end()
        .gap_2()
        .child(
            div()
                .text_xl()
                .font_bold()
                .text_color(rgb(theme::TEXT))
                .child("Hosts 管理器"),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .pb(px(2.))
                .child("v0.1"),
        );

    let toolbar = h_flex()
        .w_full()
        .px_3()
        .py(px(4.))
        .gap_1()
        .items_center()
        .child(
            Button::new("preview")
                .small()
                .label("👁 预览变更")
                .on_click(cx.listener(|this, _, _, cx| this.open_preview(cx))),
        )
        .child(
            Button::new("apply")
                .small()
                .primary()
                .label("✅ 应用到系统")
                .on_click(cx.listener(|this, _, _, cx| this.ask_apply(cx))),
        )
        .child(
            Button::new("clear")
                .small()
                .label("🧹 清除系统托管配置")
                .on_click(cx.listener(|this, _, _, cx| this.ask_clear(cx))),
        )
        .child(div().w(px(15.)))
        .child(
            div()
                .text_sm()
                .font_bold()
                .text_color(rgb(sync_color))
                .child(sync_text),
        )
        .child(div().flex_grow(1.0))
        .child(
            div()
                .text_xs()
                .text_color(rgb(status_color))
                .child(app.status.text.clone()),
        );

    let split = h_flex()
        .w_full()
        .flex_1()
        .min_h_0()
        .gap_1()
        .p_2()
        .child(app.render_domain_panel(cx))
        .child(app.render_ip_panel(cx));

    v_flex()
        .size_full()
        .relative()
        .font_family("Microsoft YaHei")
        .bg(rgb(theme::APP_BG))
        .child(title_bar)
        .child(toolbar)
        .child(split)
        .children(app.render_dialog(cx))
}