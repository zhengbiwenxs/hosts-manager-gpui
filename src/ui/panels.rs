//! 左侧域名列表与右侧 IP 环境配置面板
//!
//! 列表使用 gpui-component 的 `DataTable`：表头可拖拽调整列宽、双击自适应、
//! 列宽不足时显示省略号并支持横向滚动；整体采用紧凑尺寸（`xsmall`）。

use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::table::DataTable;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::component::Sizable;
use gpui_kit::*;

use crate::app::HostsApp;

use super::theme;

impl HostsApp {
    /// 左侧：域名列表面板
    pub(crate) fn render_domain_panel(&self, cx: &mut Context<Self>) -> Div {
        theme::panel_frame("域名列表")
            .w(px(theme::LEFT_W))
            .child(
                h_flex()
                    .w_full()
                    .px_2()
                    .py(px(3.))
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT))
                            .child("搜索:"),
                    )
                    .child(Input::new(&self.search).flex_1().small())
                    .child(
                        Button::new("search-btn")
                            .small()
                            .label("🔍 搜索")
                            .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                    ),
            )
            .child(theme::h_line())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(DataTable::new(&self.domain_table).xsmall()),
            )
            .child(theme::h_line())
            .child(
                h_flex()
                    .w_full()
                    .px_2()
                    .py(px(3.))
                    .gap_1()
                    .child(
                        Button::new("add-domain")
                            .small()
                            .label("➕ 新增域名")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_add_domain(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("edit-domain")
                            .small()
                            .label("✏️ 修改域名")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_edit_domain(window, cx)
                            })),
                    )
                    .child(
                        Button::new("remove-domain")
                            .small()
                            .label("🗑️ 删除域名")
                            .on_click(cx.listener(|this, _, _, cx| this.ask_remove_domain(cx))),
                    ),
            )
    }

    /// 右侧：IP 环境配置面板
    pub(crate) fn render_ip_panel(&self, cx: &mut Context<Self>) -> Div {
        let domain = self.selected_domain.clone();
        let title = match &domain {
            Some(domain) => format!("域名: {domain}"),
            None => "未选择域名".to_string(),
        };
        let remark = domain
            .as_ref()
            .and_then(|domain| self.remarks.get(domain))
            .cloned()
            .unwrap_or_default();
        let remark_text = if remark.is_empty() {
            "备注: 无".to_string()
        } else {
            format!("备注: {remark}")
        };

        theme::panel_frame("IP 环境配置")
            .flex_1()
            .child(
                v_flex()
                    .w_full()
                    .px_2()
                    .pt_1()
                    .pb(px(3.))
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(rgb(theme::TEXT))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(remark_text),
                    ),
            )
            .child(theme::h_line())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(DataTable::new(&self.ip_table).xsmall()),
            )
            .child(theme::h_line())
            .child(
                h_flex()
                    .w_full()
                    .px_2()
                    .py(px(3.))
                    .gap_1()
                    .child(
                        Button::new("add-ip")
                            .small()
                            .label("➕ 添加 IP")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_add_ip(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("edit-ip")
                            .small()
                            .label("✏️ 修改 IP")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_edit_ip(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("remove-ip")
                            .small()
                            .label("🗑️ 删除 IP")
                            .on_click(cx.listener(|this, _, _, cx| this.ask_remove_ip(cx))),
                    )
                    .child(theme::v_line())
                    .child(
                        Button::new("enable-ip")
                            .small()
                            .primary()
                            .label("✅ 启用")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_selected_enabled(true, cx)
                            })),
                    )
                    .child(
                        Button::new("disable-ip")
                            .small()
                            .label("❌ 禁用")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_selected_enabled(false, cx)
                            })),
                    ),
            )
    }
}