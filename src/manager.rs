//! Hosts 文件管理核心逻辑（Rust 移植版，配置格式与原 Python 版保持一致）

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

pub const START_MARKER: &str = "# ===== Hosts Manager 自动管理区域开始 =====";
pub const END_MARKER: &str = "# ===== Hosts Manager 自动管理区域结束 =====";
/// 最多保留的历史备份数量
pub const BACKUP_KEEP: usize = 5;

/// 一条 hosts 记录（一个 IP + 域名），enabled 表示当前是否启用
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostEntry {
    pub ip: String,
    pub hostname: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub alias: String,
}

impl HostEntry {
    pub fn new(
        ip: impl Into<String>,
        hostname: impl Into<String>,
        enabled: bool,
        alias: impl Into<String>,
    ) -> Self {
        Self {
            ip: ip.into(),
            hostname: hostname.into(),
            enabled,
            alias: alias.into(),
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
struct ConfigFile {
    entries: Vec<HostEntry>,
    #[serde(default)]
    domain_remarks: HashMap<String, String>,
}

/// 系统 hosts 文件与本地配置的管理器
pub struct HostsManager {
    pub hosts_path: PathBuf,
    pub config_dir: PathBuf,
    pub backup_dir: PathBuf,
    pub saved_config_path: PathBuf,
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 宽松判断一个 token 是否是点分四段的 IPv4 写法（解析 hosts 用，不做范围校验）
fn looks_like_ipv4(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
}

fn render_line(entry: &HostEntry, disabled: bool) -> String {
    let alias = if entry.alias.is_empty() {
        String::new()
    } else {
        format!("  # {}", entry.alias)
    };
    if disabled {
        format!("# {}\t{}{}", entry.ip, entry.hostname, alias)
    } else {
        format!("{}\t{}{}", entry.ip, entry.hostname, alias)
    }
}

impl Default for HostsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HostsManager {
    pub fn new() -> Self {
        let hosts_path = if cfg!(windows) {
            PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
        } else {
            PathBuf::from("/etc/hosts")
        };
        let config_dir = home_dir().join(".hosts_manager");
        let _ = fs::create_dir_all(&config_dir);
        let backup_dir = config_dir.join("backups");
        let _ = fs::create_dir_all(&backup_dir);
        let saved_config_path = config_dir.join("hosts_config.json");
        Self {
            hosts_path,
            config_dir,
            backup_dir,
            saved_config_path,
        }
    }

    // ---------- 校验 ----------

    /// 严格校验用户输入的 IPv4：四段、每段 1~3 位数字且在 0~255 之间
    pub fn validate_ip(ip: &str) -> bool {
        let parts: Vec<&str> = ip.split('.').collect();
        if parts.len() != 4 {
            return false;
        }
        parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.chars().all(|c| c.is_ascii_digit())
                && p.parse::<u16>().map(|n| n <= 255).unwrap_or(false)
        })
    }

    // ---------- 读取 ----------

    /// 以“非法字节替换”的方式读取文本，避免编码问题导致原文件内容丢失
    fn read_text_lossy(path: &Path) -> Option<String> {
        fs::read(path)
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// 解析 hosts 文本中本工具托管的区块
    pub fn parse_hosts_content(content: &str) -> Vec<HostEntry> {
        let mut entries = Vec::new();
        let mut in_managed = false;

        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if line == START_MARKER {
                in_managed = true;
                continue;
            }
            if line == END_MARKER {
                in_managed = false;
                continue;
            }
            if !in_managed {
                continue;
            }
            if line.starts_with("# 更新时间:")
                || line.starts_with("# 以下为禁用/备选环境:")
                || line.starts_with("# Hosts 文件")
            {
                continue;
            }

            let (enabled, rest) = match line.strip_prefix('#') {
                Some(rest) => (false, rest.trim_start()),
                None => (true, line),
            };
            let mut tokens = rest.split_whitespace();
            let Some(ip) = tokens.next() else { continue };
            if !looks_like_ipv4(ip) {
                continue;
            }
            let Some(hostname) = tokens.next() else {
                continue;
            };

            let alias = if line.starts_with('#') {
                line.splitn(3, '#').nth(2).map(str::trim).unwrap_or("")
            } else {
                line.splitn(2, '#').nth(1).map(str::trim).unwrap_or("")
            };

            entries.push(HostEntry {
                ip: ip.to_string(),
                hostname: hostname.to_string(),
                enabled,
                alias: alias.to_string(),
            });
        }
        entries
    }

    /// 读取系统 hosts 并解析为条目，失败时返回错误（用于同步状态检测）
    pub fn try_read_current_hosts(&self) -> Result<Vec<HostEntry>, String> {
        if !self.hosts_path.exists() {
            return Ok(Vec::new());
        }
        let text = Self::read_text_lossy(&self.hosts_path)
            .ok_or_else(|| "无法读取系统 hosts 文件".to_string())?;
        Ok(Self::parse_hosts_content(&text))
    }

    /// hostname -> 该域名下所有记录的下标
    pub fn grouped_indices(&self, entries: &[HostEntry]) -> HashMap<String, Vec<usize>> {
        let mut grouped: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            grouped.entry(entry.hostname.clone()).or_default().push(index);
        }
        grouped
    }

    /// 域名当前启用的 IP（同一域名只会有一个）
    pub fn enabled_ip<'a>(entries: &'a [HostEntry], domain: &str) -> Option<&'a str> {
        entries
            .iter()
            .find(|e| e.hostname == domain && e.enabled)
            .map(|e| e.ip.as_str())
    }

    // ---------- 生成 / 写入 ----------

    pub fn generate_managed_block(&self, entries: &[HostEntry]) -> String {
        let mut enabled_map: HashMap<&str, &HostEntry> = HashMap::new();
        let mut disabled: Vec<&HostEntry> = Vec::new();
        for entry in entries {
            if entry.enabled && !enabled_map.contains_key(entry.hostname.as_str()) {
                enabled_map.insert(entry.hostname.as_str(), entry);
            } else {
                disabled.push(entry);
            }
        }

        let mut lines: Vec<String> = vec![
            START_MARKER.to_string(),
            "# Hosts 文件 - 由 Hosts Manager 管理".to_string(),
            format!("# 更新时间: {}", Local::now().format("%Y-%m-%d %H:%M:%S")),
            String::new(),
        ];

        let mut hostnames: Vec<&str> = enabled_map.keys().copied().collect();
        hostnames.sort_unstable();
        for hostname in hostnames {
            if let Some(entry) = enabled_map.get(hostname) {
                lines.push(render_line(entry, false));
            }
        }

        if !disabled.is_empty() {
            lines.push(String::new());
            lines.push("# 以下为禁用/备选环境:".to_string());
            for entry in disabled {
                lines.push(render_line(entry, true));
            }
        }

        lines.push(END_MARKER.to_string());
        lines.join("\n")
    }

    pub fn preview_hosts(&self, entries: &[HostEntry]) -> String {
        self.generate_managed_block(entries)
    }

    /// 只替换托管区块，保留 hosts 中其他软件的配置
    pub fn write_hosts(&self, entries: &[HostEntry]) -> Result<(), String> {
        self.write_hosts_to(&self.hosts_path, entries)
    }

    fn write_hosts_to(&self, path: &Path, entries: &[HostEntry]) -> Result<(), String> {
        let original = Self::read_text_lossy(path).unwrap_or_default();
        let mut output: Vec<String> = Vec::new();
        let mut in_managed = false;

        for line in original.lines() {
            let trimmed = line.trim();
            if trimmed == START_MARKER {
                in_managed = true;
                continue;
            }
            if trimmed == END_MARKER {
                in_managed = false;
                continue;
            }
            if !in_managed {
                output.push(line.to_string());
            }
        }

        while output
            .last()
            .map(|line| line.trim().is_empty())
            .unwrap_or(false)
        {
            output.pop();
        }

        // 没有托管条目时整体移除托管区块，而不是留一个空区块
        if !entries.is_empty() {
            let block = self.generate_managed_block(entries);
            if !output.is_empty() {
                output.push(String::new());
            }
            output.extend(block.lines().map(|line| line.to_string()));
        }

        let text = format!("{}\n", output.join("\n"));
        fs::write(path, text).map_err(|e| format!("写入 hosts 失败: {e}（请确保以管理员身份运行）"))
    }

    /// 备份（首次基线 + 时间戳备份，仅保留最近若干份）后再写入
    pub fn apply_to_system(&self, entries: &[HostEntry]) -> Result<(), String> {
        if self.hosts_path.exists() {
            let _ = fs::create_dir_all(&self.backup_dir);

            let baseline = self.backup_dir.join("hosts_initial_baseline.txt");
            if !baseline.exists() {
                fs::copy(&self.hosts_path, &baseline)
                    .map_err(|e| format!("备份原始 hosts 失败: {e}"))?;
            }

            let stamp = Local::now().format("%Y%m%d_%H%M%S");
            let backup = self.backup_dir.join(format!("hosts_backup_{stamp}.txt"));
            fs::copy(&self.hosts_path, &backup).map_err(|e| format!("备份 hosts 失败: {e}"))?;

            self.prune_backups();
        }

        self.write_hosts(entries)
    }

    fn prune_backups(&self) {
        let Ok(dir) = fs::read_dir(&self.backup_dir) else {
            return;
        };
        let mut backups: Vec<PathBuf> = dir
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with("hosts_backup_"))
                    .unwrap_or(false)
            })
            .collect();
        // 文件名带时间戳，按名称升序即为从旧到新
        backups.sort();
        while backups.len() > BACKUP_KEEP {
            let oldest = backups.remove(0);
            let _ = fs::remove_file(oldest);
        }
    }

    // ---------- 本地配置 ----------

    pub fn save_config(
        &self,
        entries: &[HostEntry],
        remarks: &HashMap<String, String>,
    ) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.config_dir);
        let data = ConfigFile {
            entries: entries.to_vec(),
            domain_remarks: remarks.clone(),
        };
        let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        fs::write(&self.saved_config_path, text).map_err(|e| format!("保存配置失败: {e}"))
    }

    pub fn load_config(&self) -> (Vec<HostEntry>, HashMap<String, String>) {
        let Ok(text) = fs::read_to_string(&self.saved_config_path) else {
            return (Vec::new(), HashMap::new());
        };
        match serde_json::from_str::<ConfigFile>(&text) {
            Ok(config) => (config.entries, config.domain_remarks),
            Err(_) => (Vec::new(), HashMap::new()),
        }
    }

    // ---------- 条目操作 ----------

    /// 新增记录；同一域名已有启用记录时，新记录默认禁用
    pub fn add_entry(entries: &mut Vec<HostEntry>, ip: &str, hostname: &str, alias: &str) -> bool {
        if entries.iter().any(|e| e.ip == ip && e.hostname == hostname) {
            return false;
        }
        let has_enabled = entries.iter().any(|e| e.hostname == hostname && e.enabled);
        entries.push(HostEntry::new(ip, hostname, !has_enabled, alias));
        true
    }

    pub fn remove_entry(entries: &mut Vec<HostEntry>, ip: &str, hostname: &str) -> bool {
        match entries
            .iter()
            .position(|e| e.ip == ip && e.hostname == hostname)
        {
            Some(index) => {
                entries.remove(index);
                true
            }
            None => false,
        }
    }

    /// 启用某个 IP（同域名互斥，其余 IP 自动禁用）
    pub fn enable_entry(entries: &mut Vec<HostEntry>, ip: &str, hostname: &str) -> bool {
        let Some(index) = entries
            .iter()
            .position(|e| e.ip == ip && e.hostname == hostname)
        else {
            return false;
        };
        for entry in entries.iter_mut().filter(|e| e.hostname == hostname) {
            entry.enabled = false;
        }
        entries[index].enabled = true;
        true
    }

    pub fn disable_entry(entries: &mut Vec<HostEntry>, ip: &str, hostname: &str) -> bool {
        match entries
            .iter_mut()
            .find(|e| e.ip == ip && e.hostname == hostname)
        {
            Some(entry) => {
                entry.enabled = false;
                true
            }
            None => false,
        }
    }

    pub fn update_entry(
        entries: &mut Vec<HostEntry>,
        old_ip: &str,
        hostname: &str,
        new_ip: &str,
        alias: &str,
    ) -> bool {
        match entries
            .iter_mut()
            .find(|e| e.ip == old_ip && e.hostname == hostname)
        {
            Some(entry) => {
                entry.ip = new_ip.to_string();
                entry.alias = alias.to_string();
                true
            }
            None => false,
        }
    }

    /// 重命名域名（保留其下所有 IP 与启用状态）
    pub fn rename_domain(entries: &mut [HostEntry], old: &str, new: &str) {
        for entry in entries.iter_mut().filter(|e| e.hostname == old) {
            entry.hostname = new.to_string();
        }
    }

    /// 删除域名及其下所有记录，返回删除的条数
    pub fn remove_domain(entries: &mut Vec<HostEntry>, domain: &str) -> usize {
        let before = entries.len();
        entries.retain(|e| e.hostname != domain);
        before - entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_hosts(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hosts-manager-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&dir);
        dir.join("hosts")
    }

    #[test]
    fn validate_ip_rejects_invalid_values() {
        assert!(HostsManager::validate_ip("192.168.1.10"));
        assert!(HostsManager::validate_ip("0.0.0.0"));
        assert!(!HostsManager::validate_ip("256.1.1.1"));
        assert!(!HostsManager::validate_ip("1.2.3"));
        assert!(!HostsManager::validate_ip("1.2.3.4.5"));
        assert!(!HostsManager::validate_ip("a.b.c.d"));
        assert!(!HostsManager::validate_ip(" 1.2.3.4"));
    }

    #[test]
    fn add_entry_keeps_only_one_enabled() {
        let mut entries = Vec::new();
        assert!(HostsManager::add_entry(&mut entries, "1.1.1.1", "a.com", ""));
        assert!(entries[0].enabled);
        assert!(HostsManager::add_entry(&mut entries, "2.2.2.2", "a.com", "测试"));
        assert!(!entries[1].enabled);
        assert!(HostsManager::enable_entry(&mut entries, "2.2.2.2", "a.com"));
        assert!(!entries[0].enabled);
        assert!(entries[1].enabled);
        assert!(HostsManager::disable_entry(&mut entries, "2.2.2.2", "a.com"));
        assert_eq!(HostsManager::enabled_ip(&entries, "a.com"), None);
    }

    #[test]
    fn managed_block_roundtrip() {
        let manager = HostsManager::new();
        let entries = vec![
            HostEntry::new("2.2.2.2", "b.com", true, "测试环境"),
            HostEntry::new("1.1.1.1", "a.com", true, ""),
            HostEntry::new("3.3.3.3", "a.com", false, "备用"),
        ];
        let block = manager.generate_managed_block(&entries);
        let parsed = HostsManager::parse_hosts_content(&block);
        assert_eq!(parsed.len(), 3);
        assert_eq!(HostsManager::enabled_ip(&parsed, "a.com"), Some("1.1.1.1"));
        assert_eq!(HostsManager::enabled_ip(&parsed, "b.com"), Some("2.2.2.2"));
        assert!(parsed
            .iter()
            .any(|e| e.ip == "3.3.3.3" && !e.enabled && e.alias == "备用"));
        // 启用的域名按字母序输出
        let first = block.find("1.1.1.1").unwrap();
        let second = block.find("2.2.2.2").unwrap();
        assert!(first < second);
    }

    #[test]
    fn write_hosts_preserves_foreign_lines() {
        let path = temp_hosts("preserve");
        fs::write(&path, "127.0.0.1 localhost\n# 其他软件写入的内容\n").unwrap();

        let manager = HostsManager::new();
        let entries = vec![HostEntry::new("1.1.1.1", "a.com", true, "")];
        manager.write_hosts_to(&path, &entries).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("127.0.0.1 localhost"));
        assert!(text.contains("# 其他软件写入的内容"));
        assert!(text.contains("1.1.1.1\ta.com"));

        // 再写一次不会累积托管区块
        manager.write_hosts_to(&path, &entries).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(START_MARKER).count(), 1);
        assert_eq!(text.matches(END_MARKER).count(), 1);

        // 清空后托管区块被移除，其他内容仍在
        manager.write_hosts_to(&path, &[]).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(START_MARKER).count(), 0);
        assert!(text.contains("127.0.0.1 localhost"));
    }

    #[test]
    fn rename_and_remove_domain() {
        let mut entries = vec![
            HostEntry::new("1.1.1.1", "old.com", true, ""),
            HostEntry::new("2.2.2.2", "old.com", false, ""),
            HostEntry::new("3.3.3.3", "other.com", true, ""),
        ];
        HostsManager::rename_domain(&mut entries, "old.com", "new.com");
        assert_eq!(entries.iter().filter(|e| e.hostname == "new.com").count(), 2);
        assert_eq!(HostsManager::remove_domain(&mut entries, "new.com"), 2);
        assert_eq!(entries.len(), 1);
    }
}