//! 用公开入口验证规则解析、UA 匹配及异常请求头边界

use cpr_ua_allowlist::{Config, Rules};
use gateway_plugin_sdk::call::middleware::MiddlewareHeader;

fn compile(lines: &[&str]) -> Result<Rules, &'static str> {
    Rules::compile(&Config {
        enforce: true,
        patterns: lines.iter().map(|s| (*s).to_owned()).collect(),
    })
}

#[test]
fn prefix_and_star_follow_custom_client_patterns() {
    for (pattern, ua, expected) in [
        ("client/", " Client/1.2.3 ", true),
        ("client/", "other-client/1.2.3", false),
        ("client/*", "client/", true),
        ("client/*", "wrapper client/1", false),
        ("*client/1.2", "wrapper client/1.2.3", true),
        ("client*foo*bar", "client bar foo", false),
        ("client*foo*bar", "client foobar v2", true),
        ("aa*aa", "aaa", false),
        ("a**b***c", "abc", true),
        ("*a*a", "abc", false),
        ("cli.?", "cliX1", false),
        ("cli.?", "cli.?/1", true),
        ("客户端*版", "客户端 1.0 版 (x64)", true),
        ("*", "curl/8.0", true),
        ("*", "", false),
        ("**", "  ", false),
    ] {
        assert_eq!(
            compile(&[pattern]).unwrap().matched(ua).is_some(),
            expected,
            "规则 {pattern:?} 与样例 {ua:?}"
        );
    }
}

#[test]
fn first_match_keeps_the_original_spelling() {
    let rules = compile(&["", " other/ ", " Pi/*node/ ", "pi/*NODE/", "pi/"]).unwrap();
    assert_eq!(rules.matched("pi/1.8 (linux; node/v26)"), Some("Pi/*node/"));
    assert_eq!(rules.into_patterns(), ["other/", "Pi/*node/", "pi/"]);
}

#[test]
fn only_inactive_config_can_have_no_effective_rules() {
    assert!(
        Rules::compile(&Config {
            enforce: false,
            patterns: vec![]
        })
        .is_ok()
    );
    assert!(compile(&[]).is_err());
    assert!(compile(&[" ", "\t", ""]).is_err());
}

#[test]
fn limits_apply_after_deduplication_and_in_utf8_bytes() {
    let mut config = Config {
        enforce: true,
        patterns: (0..32).map(|i| format!("Client-{i}")).collect(),
    };
    config.patterns.push("client-0".into());
    assert_eq!(Rules::compile(&config).unwrap().into_patterns().len(), 32);
    config.patterns.push("extra".into());
    assert!(Rules::compile(&config).is_err());
    assert!(compile(&[&"a".repeat(256)]).is_ok());
    assert!(compile(&[&"中".repeat(86)]).is_err());
    assert!(compile(&["foo\nbar"]).is_err());
}

fn header(name: &str, value: &[u8]) -> MiddlewareHeader {
    MiddlewareHeader {
        name: name.into(),
        value: value.to_vec(),
    }
}

#[test]
fn missing_corrupt_or_duplicate_user_agents_never_grant_access() {
    let policy = compile(&["*"]).unwrap();
    assert!(!policy.allows(&[]));
    assert!(!policy.allows(&[header("originator", b"codex-tui")]));
    assert!(!policy.allows(&[header("user-agent", b"  ")]));
    assert!(!policy.allows(&[header("user-agent", b"\xff")]));
    assert!(!policy.allows(&[header("User-Agent", b"abc"), header("USER-AGENT", b"def")]));
}

#[test]
fn ignores_unrelated_headers_and_supports_a_later_matching_rule() {
    let rules = compile(&["Codex Desktop/", "codex-tui/*Orca/"]).unwrap();
    assert!(rules.allows(&[
        header("x-other", b"ignore"),
        header("uSeR-AgEnT", b"codex-tui/0.177.4 (Linux) Orca/1.4.296"),
    ]));
}
