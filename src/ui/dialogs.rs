//! 模态对话框（新增/修改域名、IP，确认框与预览框）

use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::Sizable;
use gpui_kit::*;

use crate::app::{ConfirmAction, Dialog, HostsApp};

use super::theme;

impl HostsApp {
    /// 渲染当前对话框；没有对话框时返回 None
    pub(crate) fn render_dialog(&self, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.dialog.as_ref()?;

        let body: Div = match dialog {
            Dialog::AddDomain {
                domain,
                remark,
                ip,
                error,
            } => v_flex()
                .w_full()
                .gap_2()
                .child(Self::form_field("新域名:", domain))
                .child(Self::form_field("域名备注 (可选，仅供程序查看):", remark))
                .child(Self::form_field("初始 IP 地址 (必填):", ip))
                .children(error_line(error)),
            Dialog::EditDomain {
                domain,
                remark,
                error,
                ..
            } => v_flex()
                .w_full()
                .gap_2()
                .child(Self::form_field("域名:", domain))
                .child(Self::form_field("域名备注:", remark))
                .children(error_line(error)),
            Dialog::AddIp { ip, alias, error } => v_flex()
                .w_full()
                .gap_2()
                .child(Self::form_field("IP 地址:", ip))
                .child(Self::form_field("环境别名 (可选，会同步到 Hosts):", alias))
                .children(error_line(error)),
            Dialog::EditIp {
                ip, alias, error, ..
            } => v_flex()
                .w_full()
                .gap_2()
                .child(Self::form_field("IP 地址:", ip))
                .child(Self::form_field("环境别名:", alias))
                .children(error_line(error)),
            Dialog::Confirm { message, .. } => {
                v_flex().w_full().gap(px(2.)).children(
                    message
                        .lines()
                        .map(|line| div().text_sm().text_color(rgb(theme::TEXT)).child(line.to_string())),
                )
            }
            Dialog::Preview { content } => v_flex()
                .w_full()
                .child(
                    v_flex()
                        .w_full()
                        .h(px(420.))
                        .overflow_y_scrollbar()
                        .border_1()
                        .border_color(rgb(theme::BORDER_SOFT))
                        .bg(rgb(0xfafafa))
                        .p_2()
                        .gap(px(1.))
                        .children(content.lines().map(|line| {
                            div()
                                .text_xs()
                                .font_family("Consolas")
                                .text_color(rgb(theme::TEXT))
                                .child(line.replace('\t', "    "))
                        })),
                ),
        };

        let title: String = match dialog {
            Dialog::AddDomain { .. } => "新增域名".to_string(),
            Dialog::EditDomain { .. } => "修改域名".to_string(),
            Dialog::AddIp { .. } => "添加 IP".to_string(),
            Dialog::EditIp { .. } => "修改 IP 信息".to_string(),
            Dialog::Confirm { title, .. } => title.clone(),
            Dialog::Preview { .. } => "预览变更 (仅展示本工具生成的区块)".to_string(),
        };

        let width = if matches!(dialog, Dialog::Preview { .. }) {
            px(640.)
        } else {
            px(420.)
        };

        let footer: Div = match dialog {
            Dialog::Preview { .. } => h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("dlg-copy")
                        .label("📋 复制")
                        .on_click(cx.listener(|this, _, _, cx| this.copy_preview(cx))),
                )
                .child(
                    Button::new("dlg-close")
                        .label("关闭")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                ),
            Dialog::Confirm { action: None, .. } => h_flex()
                .w_full()
                .justify_end()
                .child(
                    Button::new("dlg-ok")
                        .label("确定")
                        .primary()
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                ),
            Dialog::Confirm {
                action: Some(ConfirmAction::Exit),
                ..
            } => h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("dlg-cancel")
                        .label("取消")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                )
                .child(
                    Button::new("dlg-exit")
                        .label("退出")
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| this.confirm_exit(window, cx))),
                ),
            _ => h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("dlg-cancel")
                        .label("取消")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                )
                .child(
                    Button::new("dlg-ok")
                        .label("确定")
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| this.confirm_dialog(window, cx))),
                ),
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .tab_index(100)
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x000000).opacity(0.35))
                .child(
                    v_flex()
                        .w(width)
                        .max_h(px(620.))
                        .gap_3()
                        .p_4()
                        .bg(rgb(0xffffff))
                        .border_1()
                        .border_color(rgb(theme::BORDER))
                        .rounded_md()
                        .shadow_xl()
                        .child(
                            div()
                                .text_base()
                                .font_bold()
                                .text_color(rgb(theme::TEXT))
                                .child(title),
                        )
                        .child(theme::h_line())
                        .child(body)
                        .child(theme::h_line())
                        .child(footer),
                ),
        )
    }

    fn form_field(label: &str, input: &Entity<InputState>) -> Div {
        v_flex()
            .w_full()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(label.to_string()),
            )
            .child(Input::new(input).w_full().small())
    }
}

fn error_line(error: &Option<String>) -> Option<Div> {
    error.as_ref().map(|message| {
        div()
            .w_full()
            .text_xs()
            .text_color(rgb(theme::RED))
            .child(message.clone())
    })
}