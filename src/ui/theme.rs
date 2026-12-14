//! 统一样式常量与基础容器（贴近原 Tkinter 版的浅色外观）

use gpui_kit::base::StyledExt;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

// ---------- 配色 ----------
pub const APP_BG: u32 = 0xf0f0f0;
pub const PANEL_BG: u32 = 0xffffff;
pub const HEADER_BG: u32 = 0xf0f0f0;
pub const BORDER: u32 = 0xa6a6a6;
pub const BORDER_SOFT: u32 = 0xdcdcdc;
pub const TEXT: u32 = 0x1f2328;
pub const TEXT_MUTED: u32 = 0x6b7280;
/// 选中行背景（原版 Treeview 的蓝底）
pub const SELECT_BG: u32 = 0x0078d7;
/// 选中行文字（蓝底白字）
pub const SELECT_TEXT: u32 = 0xffffff;
/// 鼠标悬停行的背景
pub const HOVER_BG: u32 = 0xeaf3fb;
/// 已启用 IP 行的背景（原版为浅绿）
pub const ENABLED_BG: u32 = 0xe8f5e9;
pub const GREEN: u32 = 0x16a34a;
pub const AMBER: u32 = 0xd97706;
pub const RED: u32 = 0xdc2626;
pub const DISABLED_ROW: u32 = 0x9ca3af;

// ---------- 尺寸 ----------
/// 左侧域名面板宽度（对应原版 Treeview 各列宽之和）
pub const LEFT_W: f32 = 560.0;

/// 覆盖 gpui-component 的表格配色：选中行改成“蓝底白字”，表头浅灰，
/// 悬停时才是浅蓝，整体贴近原 Tkinter 版观感。
pub fn apply_table_theme(cx: &mut App) {
    let theme = gpui_kit::component::theme::Theme::global_mut(cx);
    // true：选中行用 table_active 而不是 accent（强调色）作背景
    theme.list.active_highlight = true;
    theme.tokens.table_active = token(SELECT_BG);
    theme.tokens.table_active_border = token(SELECT_BG);
    theme.tokens.table_head = token(HEADER_BG);
    theme.tokens.table_head_foreground = token(TEXT);
    theme.tokens.table_row_border = token(BORDER_SOFT);
    theme.tokens.table_hover = token(HOVER_BG);
    theme.tokens.table_even = token(PANEL_BG);
}

/// 0xRRGGBB 转成主题色 token（gpui 的 rgb() 给的是 Rgba，token 需要 Hsla）
fn token(hex: u32) -> gpui_kit::component::theme::ThemeToken {
    let color: Hsla = rgb(hex).into();
    color.into()
}

/// 标题栏 + 白色内容区的分组框（对应 Tk 的 LabelFrame）
pub fn panel_frame(title: &str) -> Div {
    v_flex()
        .h_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(PANEL_BG))
        .child(
            h_flex()
                .w_full()
                .px_2()
                .py(px(3.))
                .bg(rgb(HEADER_BG))
                .child(
                    div()
                        .text_xs()
                        .font_bold()
                        .text_color(rgb(TEXT))
                        .child(title.to_string()),
                ),
        )
        .child(h_line())
}

/// 1px 横线
pub fn h_line() -> Div {
    div().w_full().h(px(1.)).bg(rgb(BORDER_SOFT))
}

/// 竖直分隔线（对应 Tk 的 Separator）
pub fn v_line() -> Div {
    div().w(px(1.)).h(px(18.)).mx_1().bg(rgb(BORDER_SOFT))
}

/// 空列表提示
pub fn empty_hint(text: &str) -> Div {
    div()
        .text_xs()
        .text_color(rgb(TEXT_MUTED))
        .child(text.to_string())
}