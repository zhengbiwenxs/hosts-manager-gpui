//! 应用状态、业务动作与主渲染入口

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::table::{TableEvent, TableState};
use gpui_kit::*;

use crate::manager::{HostEntry, HostsManager};
use crate::ui;
use crate::ui::tables::{DomainRow, DomainTable, IpRow, IpTable};

/// 系统 hosts 与本地配置的同步状态
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SyncState {
    Synced,
    Dirty,
    Unknown,
}

/// 状态栏消息类型（决定颜色与是否自动复位）
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Success,
    Error,
}

pub struct Status {
    pub(crate) text: String,
    pub(crate) kind: StatusKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    Apply,
    Clear,
    RemoveDomain,
    RemoveIp,
    Exit,
}

/// 当前打开的对话框
#[derive(Clone)]
pub enum Dialog {
    AddDomain {
        domain: Entity<InputState>,
        remark: Entity<InputState>,
        ip: Entity<InputState>,
        error: Option<String>,
    },
    EditDomain {
        old: String,
        domain: Entity<InputState>,
        remark: Entity<InputState>,
        error: Option<String>,
    },
    AddIp {
        ip: Entity<InputState>,
        alias: Entity<InputState>,
        error: Option<String>,
    },
    EditIp {
        old_ip: String,
        ip: Entity<InputState>,
        alias: Entity<InputState>,
        error: Option<String>,
    },
    Confirm {
        title: String,
        message: String,
        action: Option<ConfirmAction>,
    },
    Preview {
        content: String,
    },
}

pub struct HostsApp {
    pub(crate) core: HostsManager,
    pub(crate) entries: Vec<HostEntry>,
    pub(crate) remarks: HashMap<String, String>,
    pub(crate) selected_domain: Option<String>,
    /// 右侧列表中选中的 IP（配合 selected_domain 唯一定位一条记录）
    pub(crate) selected_ip: Option<String>,
    pub(crate) search: Entity<InputState>,
    /// 左侧域名表格
    pub(crate) domain_table: Entity<TableState<DomainTable>>,
    /// 右侧 IP 表格
    pub(crate) ip_table: Entity<TableState<IpTable>>,
    pub(crate) sync: SyncState,
    pub(crate) status: Status,
    pub(crate) dialog: Option<Dialog>,
    exit_confirmed: bool,
    status_seq: u64,
    /// 表格自身发出的选中事件回填状态时，避免再次同步导致递归
    syncing_tables: bool,
    _table_subscriptions: Vec<Subscription>,
}

impl HostsApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let core = HostsManager::new();

        let (entries, remarks, status_text) = if core.saved_config_path.exists() {
            let (entries, remarks) = core.load_config();
            let text = format!("已加载本地配置 - 共 {} 条记录", entries.len());
            (entries, remarks, text)
        } else {
            let entries: Vec<HostEntry> = Vec::new();
            let remarks: HashMap<String, String> = HashMap::new();
            let _ = core.save_config(&entries, &remarks);
            (
                entries,
                remarks,
                "首次运行，已初始化空配置。请手动添加或忽略系统现有 Hosts。".to_string(),
            )
        };

        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索域名..."));
        let domain_table = cx.new(|cx| TableState::new(DomainTable::default(), window, cx));
        let ip_table = cx.new(|cx| TableState::new(IpTable::default(), window, cx));

        let mut this = Self {
            core,
            entries,
            remarks,
            selected_domain: None,
            selected_ip: None,
            search,
            domain_table,
            ip_table,
            sync: SyncState::Unknown,
            status: Status {
                text: status_text,
                kind: StatusKind::Info,
            },
            dialog: None,
            exit_confirmed: false,
            status_seq: 0,
            syncing_tables: false,
            _table_subscriptions: Vec::new(),
        };

        // 搜索框内容变化时立刻刷新域名列表（原版需要点“搜索”按钮）
        cx.subscribe(&this.search, |this, _state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.refresh_domain_table(cx);
                cx.notify();
            }
        })
        .detach();

        // 表格内点击选中行 → 回填到应用状态（syncing_tables 防止递归）
        let domain_events = cx.subscribe_in(
            &this.domain_table,
            window,
            |this, table, event, _window, cx| {
                if this.syncing_tables {
                    return;
                }
                if let TableEvent::SelectRow(row_ix) = event {
                    if let Some(domain) = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*row_ix)
                        .map(|row| row.domain.clone())
                    {
                        this.select_domain(domain, cx);
                    }
                }
            },
        );
        let ip_events = cx.subscribe_in(
            &this.ip_table,
            window,
            |this, table, event, _window, cx| {
                if this.syncing_tables {
                    return;
                }
                if let TableEvent::SelectRow(row_ix) = event {
                    if let Some(ip) = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*row_ix)
                        .map(|row| row.ip.clone())
                    {
                        this.select_ip(ip, cx);
                    }
                }
            },
        );
        this._table_subscriptions = vec![domain_events, ip_events];

        // 关闭窗口时，若配置尚未应用则先确认（用 WeakEntity 避免引用环）
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_window, cx| {
            view.update(cx, |this, cx| this.request_close(cx))
                .unwrap_or(true)
        });

        this.check_sync();
        this.refresh_domain_table(cx);
        this.refresh_ip_table(cx);
        this
    }

    // ---------- 表格数据同步 ----------

    /// 按当前搜索词构建左侧域名表的数据
    fn build_domain_rows(&self, cx: &App) -> Vec<DomainRow> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut domains: Vec<String> = self
            .entries
            .iter()
            .map(|entry| entry.hostname.clone())
            .filter(|domain| query.is_empty() || domain.to_lowercase().contains(&query))
            .collect();
        domains.sort();
        domains.dedup();

        domains
            .into_iter()
            .map(|domain| {
                let ip_count = self
                    .entries
                    .iter()
                    .filter(|entry| entry.hostname == domain)
                    .count();
                let enabled_ip = HostsManager::enabled_ip(&self.entries, &domain)
                    .unwrap_or("无")
                    .to_string();
                let remark = self.remarks.get(&domain).cloned().unwrap_or_default();
                DomainRow {
                    domain,
                    ip_count,
                    enabled_ip,
                    remark,
                }
            })
            .collect()
    }

    /// 按当前选中域名构建右侧 IP 表的数据
    fn build_ip_rows(&self) -> Vec<IpRow> {
        self.domain_entry_indices()
            .into_iter()
            .map(|index| {
                let entry = &self.entries[index];
                IpRow {
                    ip: entry.ip.clone(),
                    alias: entry.alias.clone(),
                    enabled: entry.enabled,
                }
            })
            .collect()
    }

    /// 重建域名表并同步选中行（不销毁表格，保证列宽不被重置）
    pub(crate) fn refresh_domain_table(&mut self, cx: &mut Context<Self>) {
        let rows = self.build_domain_rows(cx);
        self.syncing_tables = true;
        self.domain_table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            cx.notify();
        });
        self.syncing_tables = false;
        self.set_domain_selection(cx);
    }

    /// 重建 IP 表并同步选中行
    pub(crate) fn refresh_ip_table(&mut self, cx: &mut Context<Self>) {
        let rows = self.build_ip_rows();
        self.syncing_tables = true;
        self.ip_table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            cx.notify();
        });
        self.syncing_tables = false;
        self.set_ip_selection(cx);
    }

    fn set_domain_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.selected_domain.clone();
        let index = selected.as_ref().and_then(|domain| {
            self.domain_table
                .read(cx)
                .delegate()
                .rows
                .iter()
                .position(|row| &row.domain == domain)
        });
        self.syncing_tables = true;
        self.domain_table.update(cx, |table, cx| {
            // 同步给 delegate：选中行文字要刷成白色
            table.delegate_mut().selected = selected;
            match index {
                Some(index) => table.set_selected_row(index, cx),
                None => table.clear_selection(cx),
            }
        });
        self.syncing_tables = false;
    }

    fn set_ip_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.selected_ip.clone();
        let index = selected.as_ref().and_then(|ip| {
            self.ip_table
                .read(cx)
                .delegate()
                .rows
                .iter()
                .position(|row| &row.ip == ip)
        });
        self.syncing_tables = true;
        self.ip_table.update(cx, |table, cx| {
            table.delegate_mut().selected = selected;
            match index {
                Some(index) => table.set_selected_row(index, cx),
                None => table.clear_selection(cx),
            }
        });
        self.syncing_tables = false;
    }

    // ---------- 状态 ----------

    pub(crate) fn set_status(
        &mut self,
        text: impl Into<String>,
        kind: StatusKind,
        cx: &mut Context<Self>,
    ) {
        self.status = Status {
            text: text.into(),
            kind,
        };
        self.status_seq = self.status_seq.wrapping_add(1);
        let seq = self.status_seq;
        cx.notify();

        // 成功提示 2 秒后自动恢复为“就绪”
        if kind == StatusKind::Success {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(2))
                    .await;
                _ = this.update(cx, |this, cx| {
                    if this.status_seq == seq {
                        this.status = Status {
                            text: "就绪".to_string(),
                            kind: StatusKind::Info,
                        };
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    fn set_status_error(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.set_status(text, StatusKind::Error, cx);
    }

    /// 保存配置 + 刷新同步徽章（对应原版 mark_dirty）
    pub(crate) fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        match self.core.save_config(&self.entries, &self.remarks) {
            Ok(()) => self.set_status("✅ 配置已自动保存", StatusKind::Success, cx),
            Err(err) => self.set_status_error(format!("保存配置失败: {err}"), cx),
        }
        self.check_sync();
        self.refresh_domain_table(cx);
        self.refresh_ip_table(cx);
        cx.notify();
    }

    pub(crate) fn check_sync(&mut self) {
        self.sync = match self.core.try_read_current_hosts() {
            Ok(system_entries) => {
                let system_set: BTreeSet<(String, String, bool)> = system_entries
                    .into_iter()
                    .map(|entry| (entry.ip, entry.hostname, entry.enabled))
                    .collect();
                let app_set: BTreeSet<(String, String, bool)> = self
                    .entries
                    .iter()
                    .map(|entry| (entry.ip.clone(), entry.hostname.clone(), entry.enabled))
                    .collect();
                if system_set == app_set {
                    SyncState::Synced
                } else {
                    SyncState::Dirty
                }
            }
            Err(_) => SyncState::Unknown,
        };
    }

    pub(crate) fn info(&mut self, title: &str, message: impl Into<String>, cx: &mut Context<Self>) {
        self.dialog = Some(Dialog::Confirm {
            title: title.to_string(),
            message: message.into(),
            action: None,
        });
        cx.notify();
    }

    pub(crate) fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    fn set_dialog_error(&mut self, message: &str, cx: &mut Context<Self>) {
        if let Some(dialog) = self.dialog.as_mut() {
            match dialog {
                Dialog::AddDomain { error, .. }
                | Dialog::EditDomain { error, .. }
                | Dialog::AddIp { error, .. }
                | Dialog::EditIp { error, .. } => *error = Some(message.to_string()),
                _ => {}
            }
        }
        cx.notify();
    }

    // ---------- 列表选中 ----------

    pub(crate) fn select_domain(&mut self, domain: String, cx: &mut Context<Self>) {
        if self.selected_domain.as_deref() == Some(domain.as_str()) {
            return;
        }
        self.selected_domain = Some(domain);
        self.selected_ip = None;
        self.refresh_ip_table(cx);
        self.set_domain_selection(cx);
        cx.notify();
    }

    pub(crate) fn select_ip(&mut self, ip: String, cx: &mut Context<Self>) {
        if self.selected_ip.as_deref() == Some(ip.as_str()) {
            return;
        }
        self.selected_ip = Some(ip);
        self.set_ip_selection(cx);
        cx.notify();
    }

    // ---------- 对话框打开 ----------

    fn with_value(window: &mut Window, cx: &mut Context<Self>, value: &str) -> Entity<InputState> {
        let state = cx.new(|cx| InputState::new(window, cx));
        if !value.is_empty() {
            let value = value.to_string();
            state.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        state
    }

    pub(crate) fn open_add_domain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let domain = cx.new(|cx| InputState::new(window, cx));
        let remark = cx.new(|cx| InputState::new(window, cx));
        let ip = cx.new(|cx| InputState::new(window, cx));
        window.focus(&domain.read(cx).focus_handle(cx), cx);
        self.dialog = Some(Dialog::AddDomain {
            domain,
            remark,
            ip,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn open_edit_domain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.selected_domain.clone() else {
            self.info("提示", "请先在左侧列表中选中一个域名！", cx);
            return;
        };
        let remark = self.remarks.get(&old).cloned().unwrap_or_default();
        let domain = Self::with_value(window, cx, &old);
        let remark = Self::with_value(window, cx, &remark);
        window.focus(&domain.read(cx).focus_handle(cx), cx);
        self.dialog = Some(Dialog::EditDomain {
            old,
            domain,
            remark,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn ask_remove_domain(&mut self, cx: &mut Context<Self>) {
        let Some(domain) = self.selected_domain.clone() else {
            self.info("提示", "请先在左侧列表中选中一个域名！", cx);
            return;
        };
        let count = self
            .entries
            .iter()
            .filter(|entry| entry.hostname == domain)
            .count();
        self.dialog = Some(Dialog::Confirm {
            title: "高危确认".to_string(),
            message: format!(
                "确定要删除域名 [{domain}] 及其下的 {count} 个 IP 配置吗？\n此操作不可逆。"
            ),
            action: Some(ConfirmAction::RemoveDomain),
        });
        cx.notify();
    }

    pub(crate) fn open_add_ip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_domain.is_none() {
            self.info("提示", "请先在左侧选中一个域名！", cx);
            return;
        }
        let ip = cx.new(|cx| InputState::new(window, cx));
        let alias = cx.new(|cx| InputState::new(window, cx));
        window.focus(&ip.read(cx).focus_handle(cx), cx);
        self.dialog = Some(Dialog::AddIp {
            ip,
            alias,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn open_edit_ip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.current_ip_entry().cloned() else {
            self.info("提示", "请先在右侧列表中选中一条 IP 记录！", cx);
            return;
        };
        let ip = Self::with_value(window, cx, &entry.ip);
        let alias = Self::with_value(window, cx, &entry.alias);
        window.focus(&ip.read(cx).focus_handle(cx), cx);
        self.dialog = Some(Dialog::EditIp {
            old_ip: entry.ip,
            ip,
            alias,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn ask_remove_ip(&mut self, cx: &mut Context<Self>) {
        let Some(ip) = self.current_ip_entry().map(|entry| entry.ip.clone()) else {
            self.info("提示", "请先在右侧列表中选中一条 IP 记录！", cx);
            return;
        };
        self.dialog = Some(Dialog::Confirm {
            title: "确认".to_string(),
            message: format!("确定删除 IP {ip} 吗？"),
            action: Some(ConfirmAction::RemoveIp),
        });
        cx.notify();
    }

    pub(crate) fn open_preview(&mut self, cx: &mut Context<Self>) {
        if self.entries.is_empty() {
            self.info("提示", "当前没有配置，无法预览", cx);
            return;
        }
        let content = self.core.preview_hosts(&self.entries);
        self.dialog = Some(Dialog::Preview { content });
        cx.notify();
    }

    pub(crate) fn ask_apply(&mut self, cx: &mut Context<Self>) {
        self.dialog = Some(Dialog::Confirm {
            title: "确认".to_string(),
            message:
                "确定将当前配置应用到系统 Hosts 吗？\n(将保留其他软件配置，仅更新本工具区域)"
                    .to_string(),
            action: Some(ConfirmAction::Apply),
        });
        cx.notify();
    }

    pub(crate) fn ask_clear(&mut self, cx: &mut Context<Self>) {
        self.dialog = Some(Dialog::Confirm {
            title: "确认清除".to_string(),
            message: "确定要撤销本工具写入系统 Hosts 的配置吗？\n\n注意：此操作仅移除系统 hosts 里的托管区块，你软件里保存的所有域名和 IP 配置依然会保留。撤销后，系统将不加载这些配置。"
                .to_string(),
            action: Some(ConfirmAction::Clear),
        });
        cx.notify();
    }

    fn current_ip_entry(&self) -> Option<&HostEntry> {
        let domain = self.selected_domain.as_deref()?;
        let ip = self.selected_ip.as_deref()?;
        self.entries
            .iter()
            .find(|entry| entry.hostname == domain && entry.ip == ip)
    }

    /// 当前域名下的记录下标（右栏列表顺序）
    pub(crate) fn domain_entry_indices(&self) -> Vec<usize> {
        let Some(domain) = self.selected_domain.as_deref() else {
            return Vec::new();
        };
        self.core
            .grouped_indices(&self.entries)
            .remove(domain)
            .unwrap_or_default()
    }

    // ---------- 对话确定 ----------

    pub(crate) fn confirm_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };

        match dialog {
            Dialog::AddDomain {
                domain, remark, ip, ..
            } => {
                let domain = domain.read(cx).value().trim().to_string();
                let remark = remark.read(cx).value().trim().to_string();
                let ip = ip.read(cx).value().trim().to_string();

                if domain.is_empty() {
                    self.set_dialog_error("域名不能为空", cx);
                    return;
                }
                if !HostsManager::validate_ip(&ip) {
                    self.set_dialog_error("IP 格式不正确", cx);
                    return;
                }
                if self
                    .entries
                    .iter()
                    .any(|entry| entry.hostname == domain)
                {
                    self.set_dialog_error("该域名已存在，请在右侧添加 IP", cx);
                    return;
                }

                HostsManager::add_entry(&mut self.entries, &ip, &domain, "");
                if remark.is_empty() {
                    self.remarks.remove(&domain);
                } else {
                    self.remarks.insert(domain.clone(), remark);
                }
                self.dialog = None;
                self.selected_domain = Some(domain);
                self.selected_ip = None;
                self.mark_dirty(cx);
            }
            Dialog::EditDomain {
                old,
                domain,
                remark,
                ..
            } => {
                let new_domain = domain.read(cx).value().trim().to_string();
                let new_remark = remark.read(cx).value().trim().to_string();

                if new_domain.is_empty() {
                    self.set_dialog_error("域名不能为空", cx);
                    return;
                }
                if new_domain != old
                    && self
                        .entries
                        .iter()
                        .any(|entry| entry.hostname == new_domain)
                {
                    self.set_dialog_error("该新域名已存在，请使用其他名称", cx);
                    return;
                }

                if new_domain != old {
                    HostsManager::rename_domain(&mut self.entries, &old, &new_domain);
                    self.remarks.remove(&old);
                    if self.selected_domain.as_deref() == Some(old.as_str()) {
                        self.selected_domain = Some(new_domain.clone());
                    }
                }
                if new_remark.is_empty() {
                    self.remarks.remove(&new_domain);
                } else {
                    self.remarks.insert(new_domain.clone(), new_remark);
                }
                self.dialog = None;
                self.mark_dirty(cx);
            }
            Dialog::AddIp { ip, alias, .. } => {
                let Some(domain) = self.selected_domain.clone() else {
                    self.dialog = None;
                    self.info("提示", "请先在左侧选中一个域名！", cx);
                    return;
                };
                let ip = ip.read(cx).value().trim().to_string();
                let alias = alias.read(cx).value().trim().to_string();

                if !HostsManager::validate_ip(&ip) {
                    self.set_dialog_error("IP 格式不正确", cx);
                    return;
                }
                if self
                    .entries
                    .iter()
                    .any(|entry| entry.ip == ip && entry.hostname == domain)
                {
                    self.set_dialog_error("该 IP 已存在于当前域名配置中", cx);
                    return;
                }

                HostsManager::add_entry(&mut self.entries, &ip, &domain, &alias);
                self.dialog = None;
                self.selected_ip = Some(ip);
                self.mark_dirty(cx);
            }
            Dialog::EditIp {
                old_ip, ip, alias, ..
            } => {
                let Some(domain) = self.selected_domain.clone() else {
                    self.dialog = None;
                    self.info("提示", "请先在左侧选中一个域名！", cx);
                    return;
                };
                let new_ip = ip.read(cx).value().trim().to_string();
                let new_alias = alias.read(cx).value().trim().to_string();

                if !HostsManager::validate_ip(&new_ip) {
                    self.set_dialog_error("IP 格式不正确", cx);
                    return;
                }
                if new_ip != old_ip
                    && self
                        .entries
                        .iter()
                        .any(|entry| entry.ip == new_ip && entry.hostname == domain)
                {
                    self.set_dialog_error("该 IP 已存在于当前域名配置中", cx);
                    return;
                }
                if !HostsManager::update_entry(
                    &mut self.entries,
                    &old_ip,
                    &domain,
                    &new_ip,
                    &new_alias,
                ) {
                    self.dialog = None;
                    self.info("提示", "该 IP 记录已不存在，可能已被删除", cx);
                    return;
                }
                self.dialog = None;
                if self.selected_ip.as_deref() == Some(old_ip.as_str()) {
                    self.selected_ip = Some(new_ip);
                }
                self.mark_dirty(cx);
            }
            Dialog::Confirm {
                action: Some(ConfirmAction::Apply),
                ..
            } => {
                self.dialog = None;
                self.do_apply(cx);
            }
            Dialog::Confirm {
                action: Some(ConfirmAction::Clear),
                ..
            } => {
                self.dialog = None;
                self.do_clear(cx);
            }
            Dialog::Confirm {
                action: Some(ConfirmAction::RemoveDomain),
                ..
            } => {
                self.dialog = None;
                self.do_remove_domain(cx);
            }
            Dialog::Confirm {
                action: Some(ConfirmAction::RemoveIp),
                ..
            } => {
                self.dialog = None;
                self.do_remove_ip(cx);
            }
            Dialog::Confirm {
                action: Some(ConfirmAction::Exit),
                ..
            } => {
                self.confirm_exit(window, cx);
            }
            Dialog::Confirm { action: None, .. } | Dialog::Preview { .. } => {
                self.dialog = None;
                cx.notify();
            }
        }
    }

    // ---------- 业务动作 ----------

    fn do_apply(&mut self, cx: &mut Context<Self>) {
        match self.core.apply_to_system(&self.entries) {
            Ok(()) => {
                self.check_sync();
                self.set_status("✅ 已成功应用到系统 Hosts", StatusKind::Success, cx);
                self.dialog = Some(Dialog::Confirm {
                    title: "成功".to_string(),
                    message: "已成功应用到系统 Hosts！\n其他软件的配置已被完整保留。".to_string(),
                    action: None,
                });
            }
            Err(err) => {
                self.set_status_error(err.clone(), cx);
                self.dialog = Some(Dialog::Confirm {
                    title: "错误".to_string(),
                    message: format!("应用失败: {err}\n(请确保以管理员身份运行此程序)"),
                    action: None,
                });
            }
        }
        cx.notify();
    }

    fn do_clear(&mut self, cx: &mut Context<Self>) {
        match self.core.write_hosts(&[]) {
            Ok(()) => {
                self.check_sync();
                self.set_status("✅ 已从系统撤销托管配置", StatusKind::Success, cx);
                self.dialog = Some(Dialog::Confirm {
                    title: "成功".to_string(),
                    message: "已撤销系统 Hosts 配置。\n你的本地配置数据已安全保留，可随时重新应用。"
                        .to_string(),
                    action: None,
                });
            }
            Err(err) => {
                self.set_status_error(err.clone(), cx);
                self.dialog = Some(Dialog::Confirm {
                    title: "错误".to_string(),
                    message: format!("清除失败: {err}\n(请确保以管理员身份运行此程序)"),
                    action: None,
                });
            }
        }
        cx.notify();
    }

    fn do_remove_domain(&mut self, cx: &mut Context<Self>) {
        let Some(domain) = self.selected_domain.clone() else {
            return;
        };
        HostsManager::remove_domain(&mut self.entries, &domain);
        self.remarks.remove(&domain);
        self.selected_domain = None;
        self.selected_ip = None;
        self.mark_dirty(cx);
    }

    fn do_remove_ip(&mut self, cx: &mut Context<Self>) {
        let (Some(domain), Some(ip)) = (self.selected_domain.clone(), self.selected_ip.clone())
        else {
            return;
        };
        HostsManager::remove_entry(&mut self.entries, &ip, &domain);
        self.selected_ip = None;
        self.mark_dirty(cx);
    }

    /// 启用 / 禁用选中 IP（带状态防呆提示）
    pub(crate) fn set_selected_enabled(&mut self, enable: bool, cx: &mut Context<Self>) {
        let Some(entry) = self.current_ip_entry().cloned() else {
            self.info("提示", "请先在右侧列表中选中一条 IP 记录！", cx);
            return;
        };
        if entry.enabled == enable {
            let message = if enable {
                "选中的 IP 已经是【启用】状态，无需重复操作。"
            } else {
                "选中的 IP 已经是【禁用】状态，无需重复操作。"
            };
            self.info("提示", message, cx);
            return;
        }

        let result = if enable {
            HostsManager::enable_entry(&mut self.entries, &entry.ip, &entry.hostname)
        } else {
            HostsManager::disable_entry(&mut self.entries, &entry.ip, &entry.hostname)
        };
        if !result {
            self.info("提示", "该 IP 记录已不存在，可能已被删除", cx);
            return;
        }
        self.mark_dirty(cx);
    }

    pub(crate) fn copy_preview(&mut self, cx: &mut Context<Self>) {
        let Some(content) = self.dialog.as_ref().and_then(|dialog| match dialog {
            Dialog::Preview { content } => Some(content.clone()),
            _ => None,
        }) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(content));
        self.set_status("✅ 已复制到剪贴板", StatusKind::Success, cx);
    }

    // ---------- 关闭窗口 ----------

    fn request_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.exit_confirmed || self.sync == SyncState::Synced {
            return true;
        }
        let already_asking = matches!(
            self.dialog,
            Some(Dialog::Confirm {
                action: Some(ConfirmAction::Exit),
                ..
            })
        );
        if !already_asking {
            self.dialog = Some(Dialog::Confirm {
                title: "退出提醒".to_string(),
                message: "您当前的配置尚未应用到系统 Hosts 中！\n\n如果现在退出，系统 Hosts 将保持原样（配置已保存在软件本地）。\n确定要退出吗？".to_string(),
                action: Some(ConfirmAction::Exit),
            });
        }
        cx.notify();
        false
    }

    pub(crate) fn confirm_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.exit_confirmed = true;
        self.dialog = None;
        cx.notify();
        window.remove_window();
    }
}

impl Render for HostsApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ui::render(self, cx)
    }
}