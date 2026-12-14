//! 基于 gpui-component DataTable 的域名 / IP 列表
//!
//! 用组件化表格替代原先手写的固定像素行，从而获得：
//! - 表头拖拽调整列宽（双击可自适应内容宽度）
//! - 列宽不足时自动省略号 + 横向滚动
//! - 选中行蓝底白字（配色见 [`super::theme::apply_table_theme`]）

use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::*;

use super::theme;

/// 单元格文字：统一省略号，选中行刷成白字
fn cell(text: impl Into<SharedString>, color: u32, selected: bool) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .truncate()
        .text_sm()
        .text_color(rgb(if selected {
            theme::SELECT_TEXT
        } else {
            color
        }))
        .child(text.into())
        .into_any_element()
}

/// 左侧域名表的一行
#[derive(Clone)]
pub struct DomainRow {
    pub domain: String,
    pub ip_count: usize,
    pub enabled_ip: String,
    pub remark: String,
}

/// 域名列表的数据源（由 `HostsApp` 在数据变化时重新填充）
#[derive(Default)]
pub struct DomainTable {
    pub rows: Vec<DomainRow>,
    /// 当前选中的域名：仅用于把该行文字刷成白色
    pub selected: Option<String>,
}

impl TableDelegate for DomainTable {
    fn columns_count(&self, _: &App) -> usize {
        4
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            0 => Column::new("domain", "域名")
                .width(px(200.))
                .min_width(px(100.)),
            1 => Column::new("ip_count", "IP数量")
                .width(px(70.))
                .min_width(px(50.))
                .text_center(),
            2 => Column::new("enabled_ip", "当前启用 IP")
                .width(px(130.))
                .min_width(px(90.))
                .text_center(),
            _ => Column::new("remark", "备注")
                .width(px(150.))
                .min_width(px(60.)),
        }
    }

    fn render_tr(
        &mut self,
        row_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        div().id(("domain-row", row_ix))
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let selected = self.selected.as_deref() == Some(row.domain.as_str());
        match col_ix {
            0 => cell(row.domain.clone(), theme::TEXT, selected),
            1 => cell(row.ip_count.to_string(), theme::TEXT_MUTED, selected),
            2 => cell(row.enabled_ip.clone(), theme::TEXT, selected),
            _ => cell(row.remark.clone(), theme::TEXT_MUTED, selected),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let row = self.rows.get(row_ix)?;
        Some(
            match col_ix {
                0 => row.domain.clone(),
                1 => row.ip_count.to_string(),
                2 => row.enabled_ip.clone(),
                _ => row.remark.clone(),
            }
            .into(),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(theme::empty_hint("暂无域名，点击下方“➕ 新增域名”开始配置"))
            .into_any_element()
    }
}

/// 右侧 IP 表的一行
#[derive(Clone)]
pub struct IpRow {
    pub ip: String,
    pub alias: String,
    pub enabled: bool,
}

/// IP 列表的数据源
#[derive(Default)]
pub struct IpTable {
    pub rows: Vec<IpRow>,
    /// 当前选中的 IP：仅用于把该行文字刷成白色
    pub selected: Option<String>,
}

impl TableDelegate for IpTable {
    fn columns_count(&self, _: &App) -> usize {
        3
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            0 => Column::new("status", "状态")
                .width(px(90.))
                .min_width(px(70.))
                .text_center(),
            1 => Column::new("ip", "IP 地址")
                .width(px(180.))
                .min_width(px(120.)),
            _ => Column::new("alias", "环境别名")
                .width(px(190.))
                .min_width(px(80.)),
        }
    }

    fn render_tr(
        &mut self,
        row_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        // 已启用的 IP 整行浅绿（对应原版 Treeview 的 tag 配色）
        let enabled = self.rows.get(row_ix).is_some_and(|row| row.enabled);
        let row = div().id(("ip-row", row_ix));
        if enabled {
            row.bg(rgb(theme::ENABLED_BG))
        } else {
            row
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let selected = self.selected.as_deref() == Some(row.ip.as_str());
        match col_ix {
            0 => {
                if row.enabled {
                    cell("● 启用", theme::GREEN, selected)
                } else {
                    cell("○ 禁用", theme::DISABLED_ROW, selected)
                }
            }
            1 => cell(row.ip.clone(), theme::TEXT, selected),
            _ => {
                if row.alias.is_empty() {
                    cell("", theme::TEXT_MUTED, selected)
                } else {
                    cell(row.alias.clone(), theme::TEXT, selected)
                }
            }
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let row = self.rows.get(row_ix)?;
        Some(
            match col_ix {
                0 => {
                    if row.enabled {
                        "启用".to_string()
                    } else {
                        "禁用".to_string()
                    }
                }
                1 => row.ip.clone(),
                _ => row.alias.clone(),
            }
            .into(),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(theme::empty_hint("请先在左侧选择一个域名"))
            .into_any_element()
    }
}