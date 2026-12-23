//! 解析 UA 黑白名单，供请求拦截和管理页试匹配共用

use std::str::from_utf8;

use gateway_plugin_sdk::call::middleware::MiddlewareHeader;
use serde::{Deserialize, Serialize};

/// 由宿主按实例版本保存，开关关闭时保留对应的规则
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// 沿用旧版开关和规则字段，升级时保留白名单状态
    pub enforce: bool,
    /// 每行一个允许的 UA 前缀
    pub patterns: Vec<String>,
    /// 旧版配置升级时默认关闭黑名单
    #[serde(default)]
    pub block_enabled: bool,
    /// 每行一个拦截的 UA 前缀
    #[serde(default)]
    pub block_patterns: Vec<String>,
}

/// 保留管理员输入的大小写以便回显，匹配只使用归一化后的内容
struct Pattern {
    original: String,
    folded: String,
}

/// 单份名单的开关及按输入顺序去重的规则
struct List {
    enabled: bool,
    patterns: Vec<Pattern>,
}

impl List {
    fn compile(
        lines: &[String],
        enabled: bool,
        empty_error: &'static str,
    ) -> Result<Self, &'static str> {
        let mut patterns = Vec::<Pattern>::new();
        for line in lines {
            let pattern = line.trim();
            if pattern.is_empty() {
                continue;
            }
            if pattern.len() > 256 || pattern.chars().any(char::is_control) {
                return Err("单条规则最多 256 字节，请移除换行或控制字符");
            }
            let folded = pattern.to_lowercase();
            if patterns.iter().any(|rule| rule.folded == folded) {
                continue;
            }
            if patterns.len() == 32 {
                return Err("每份名单最多配置 32 条不同的 UA 规则");
            }
            patterns.push(Pattern {
                original: pattern.to_owned(),
                folded,
            });
        }
        if enabled && patterns.is_empty() {
            return Err(empty_error);
        }
        Ok(Self { enabled, patterns })
    }

    fn into_patterns(self) -> Vec<String> {
        self.patterns
            .into_iter()
            .map(|rule| rule.original)
            .collect()
    }

    fn matched(&self, folded: &str) -> Option<&str> {
        if folded.is_empty() {
            return None;
        }
        self.patterns
            .iter()
            .find(|rule| matches_prefix(folded, &rule.folded))
            .map(|rule| rule.original.as_str())
    }
}

/// 试匹配同时显示两份草稿的命中情况，最终结果只考虑已开启的名单
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview<'a> {
    /// 当前组合是否放行样本
    pub allowed: bool,
    /// 白名单首条匹配原文
    pub allow_match: Option<&'a str>,
    /// 黑名单首条匹配原文
    pub block_match: Option<&'a str>,
}

/// 一次发布对应一份不可变的黑白名单
pub struct Rules {
    allow: List,
    block: List,
}

impl Rules {
    /// 分别校验两份名单，避免空白名单意外封锁业务
    /// @param config 待启用的配置或管理页草稿
    /// @return 编译后的规则，错误时返回可直接展示的提示
    pub fn compile(config: &Config) -> Result<Self, &'static str> {
        Ok(Self {
            allow: List::compile(
                &config.patterns,
                config.enforce,
                "请至少填写一条白名单规则再开启白名单",
            )?,
            block: List::compile(
                &config.block_patterns,
                config.block_enabled,
                "请至少填写一条黑名单规则再开启黑名单",
            )?,
        })
    }

    /// 保存时沿用每份名单中首条规则的原文
    /// @return 清理空行和重复项后的配置
    pub fn into_config(self) -> Config {
        Config {
            enforce: self.allow.enabled,
            patterns: self.allow.into_patterns(),
            block_enabled: self.block.enabled,
            block_patterns: self.block.into_patterns(),
        }
    }

    /// 读取入口快照，拒绝多值以免不同代理取首值或尾值造成歧义
    /// @param headers 宿主在任何中间件改写前保存的请求头
    /// @return 当前策略是否放行请求
    pub fn allows(&self, headers: &[MiddlewareHeader]) -> bool {
        if !self.allow.enabled && !self.block.enabled {
            return true;
        }
        let mut values = headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("user-agent"));
        let Some(header) = values.next() else {
            return !self.allow.enabled;
        };
        values.next().is_none()
            && from_utf8(&header.value).is_ok_and(|ua| self.evaluate(ua, false).allowed)
    }

    /// 用两份草稿试匹配，允许管理员在开启前核对命中详情
    /// @param user_agent 管理员输入的单条 UA
    /// @return 最终放行结果与各名单命中项
    pub fn preview(&self, user_agent: &str) -> Preview<'_> {
        self.evaluate(user_agent, true)
    }

    fn evaluate(&self, user_agent: &str, preview: bool) -> Preview<'_> {
        let folded = user_agent.trim().to_lowercase();
        // 实际请求跳过停用的名单，黑名单已拒绝时也无需再扫描白名单
        let block_match = if self.block.enabled || preview {
            self.block.matched(&folded)
        } else {
            None
        };
        let blocked = self.block.enabled && block_match.is_some();
        let allow_match = if preview || (self.allow.enabled && !blocked) {
            self.allow.matched(&folded)
        } else {
            None
        };
        Preview {
            allowed: !blocked && (!self.allow.enabled || allow_match.is_some()),
            allow_match,
            block_match,
        }
    }
}

// 只锚定开头，最后一段之后仍可带版本、系统等后缀
// 每段取剩余文本中的最早匹配，给后续片段保留最大空间，避免回溯
fn matches_prefix(value: &str, pattern: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = value.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    for part in parts.filter(|part| !part.is_empty()) {
        let Some((_, suffix)) = rest.split_once(part) else {
            return false;
        };
        rest = suffix;
    }
    true
}
