//! 解析每行一条的 UA 前缀规则，供请求拦截和管理页试匹配共用

use std::str::from_utf8;

use gateway_plugin_sdk::call::middleware::MiddlewareHeader;
use serde::{Deserialize, Serialize};

/// 由宿主按实例版本保存，开关关闭时保留已配置的规则
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// 是否在已绑定的外部请求上拦截
    pub enforce: bool,
    /// 按编辑顺序保存的 UA 前缀，每个元素对应一行
    pub patterns: Vec<String>,
}

/// 保留管理员输入的大小写以便回显，匹配只使用归一化后的内容
struct Pattern {
    original: String,
    folded: String,
}

/// 已校验、去重的有序白名单
pub struct Rules(Vec<Pattern>);

impl Rules {
    /// 校验配置，避免空名单意外封锁全部业务或超限时丢失部分规则
    /// @param config 待启用的配置或管理页草稿
    /// @return 编译后的规则，错误时返回可直接展示的提示
    pub fn compile(config: &Config) -> Result<Self, &'static str> {
        let mut rules = Vec::<Pattern>::new();
        for line in &config.patterns {
            let pattern = line.trim();
            if pattern.is_empty() {
                continue;
            }
            if pattern.len() > 256 || pattern.chars().any(char::is_control) {
                return Err("单条规则最多 256 字节，请移除换行或控制字符");
            }
            let folded = pattern.to_lowercase();
            if rules.iter().any(|rule| rule.folded == folded) {
                continue;
            }
            if rules.len() == 32 {
                return Err("最多配置 32 条不同的 UA 规则");
            }
            rules.push(Pattern {
                original: pattern.to_owned(),
                folded,
            });
        }
        if config.enforce && rules.is_empty() {
            return Err("请至少填写一条 UA 规则再开启拦截");
        }
        Ok(Self(rules))
    }

    /// 保存时沿用首条原文，忽略空行和仅大小写不同的重复项
    /// @return 清理后的有序配置
    pub fn into_patterns(self) -> Vec<String> {
        self.0.into_iter().map(|rule| rule.original).collect()
    }

    /// 读取入口快照，拒绝多值以免不同代理取首值或尾值造成歧义
    /// @param headers 宿主在任何中间件改写前保存的请求头
    /// @return 存在唯一合法且命中的 UA 时放行
    pub fn allows(&self, headers: &[MiddlewareHeader]) -> bool {
        let mut values = headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("user-agent"));
        let Some(header) = values.next() else {
            return false;
        };
        values.next().is_none()
            && from_utf8(&header.value).is_ok_and(|ua| self.matched(ua).is_some())
    }

    /// 查找首条命中规则，单独的星号也只允许非空 UA
    /// @param user_agent 客户端 UA 或管理员输入的样本
    /// @return 匹配的规则原文
    pub fn matched(&self, user_agent: &str) -> Option<&str> {
        let ua = user_agent.trim();
        if ua.is_empty() {
            return None;
        }
        let folded = ua.to_lowercase();
        self.0
            .iter()
            .find(|rule| matches_prefix(&folded, &rule.folded))
            .map(|rule| rule.original.as_str())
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
