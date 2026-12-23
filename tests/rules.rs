//! 用公开入口验证规则解析、UA 匹配及异常请求头边界

use cpr_ua_allowlist::{Config, Rules};
use gateway_plugin_sdk::call::middleware::MiddlewareHeader;
use serde_json::{from_value, json};

fn compile(lines: &[&str]) -> Result<Rules, &'static str> {
    Rules::compile(&Config {
        enforce: true,
        patterns: lines.iter().map(|s| (*s).to_owned()).collect(),
        ..Config::default()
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
            compile(&[pattern]).unwrap().preview(ua).allowed,
            expected,
            "规则 {pattern:?} 与样例 {ua:?}"
        );
    }
}

#[test]
fn first_match_keeps_the_original_spelling() {
    let rules = compile(&["", " other/ ", " Pi/*node/ ", "pi/*NODE/", "pi/"]).unwrap();
    assert_eq!(
        rules.preview("pi/1.8 (linux; node/v26)").allow_match,
        Some("Pi/*node/")
    );
    assert_eq!(rules.into_config().patterns, ["other/", "Pi/*node/", "pi/"]);
}

#[test]
fn only_inactive_config_can_have_no_effective_rules() {
    assert!(Rules::compile(&Config::default()).is_ok());
    assert!(
        Rules::compile(&Config {
            block_enabled: true,
            block_patterns: vec!["  ".into()],
            ..Config::default()
        })
        .is_err()
    );
    assert!(compile(&[]).is_err());
    assert!(compile(&[" ", "\t", ""]).is_err());
}

#[test]
fn limits_apply_after_deduplication_and_in_utf8_bytes() {
    let mut config = Config {
        enforce: true,
        patterns: (0..32).map(|i| format!("Client-{i}")).collect(),
        block_enabled: true,
        block_patterns: (0..32).map(|i| format!("Block-{i}")).collect(),
    };
    config.patterns.push("client-0".into());
    let saved = Rules::compile(&config).unwrap().into_config();
    assert_eq!(saved.patterns.len(), 32);
    assert_eq!(saved.block_patterns.len(), 32);
    config.block_patterns.push("extra".into());
    assert!(Rules::compile(&config).is_err());
    config.block_patterns.pop();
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
fn allowlist_rejects_missing_corrupt_or_duplicate_user_agents() {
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

#[test]
fn both_lists_use_the_same_policy_for_requests_and_preview() {
    for (enforce, block_enabled, expected) in [
        (false, false, [true, true, true, true]),
        (true, false, [true, true, false, false]),
        (false, true, [true, false, false, true]),
        (true, true, [true, false, false, false]),
    ] {
        let rules = Rules::compile(&Config {
            enforce,
            block_enabled,
            patterns: vec!["Client/".into()],
            block_patterns: vec!["*TEST".into(), "Client/1*".into()],
        })
        .unwrap();
        for (ua, allowed) in ["Client/2", "client/1 test", "Test/3", "Other/1"]
            .into_iter()
            .zip(expected)
        {
            let preview = rules.preview(ua);
            assert_eq!(preview.allowed, allowed);
            assert_eq!(
                rules.allows(&[header("User-Agent", ua.as_bytes())]),
                allowed
            );
        }
        let both = rules.preview("client/1 test");
        assert_eq!(both.allow_match, Some("Client/"));
        assert_eq!(both.block_match, Some("*TEST"));
    }
}

#[test]
fn block_only_allows_missing_ua_and_rejects_ambiguous_values() {
    let config = Config {
        block_enabled: true,
        block_patterns: vec![" bad/ ".into(), "BAD/".into()],
        ..Config::default()
    };
    let rules = Rules::compile(&config).unwrap();
    assert!(rules.allows(&[]));
    assert!(rules.preview("   ").allowed);
    assert!(rules.allows(&[header("User-Agent", b"  ")]));
    assert!(!rules.allows(&[header("User-Agent", b"\xff")]));
    let multiple = [
        header("User-Agent", b"good"),
        header("USER-AGENT", b"bad/1"),
    ];
    assert!(!rules.allows(&multiple));
    assert!(
        Rules::compile(&Config::default())
            .unwrap()
            .allows(&multiple)
    );
    assert_eq!(rules.into_config().block_patterns, ["bad/"]);
}

#[test]
fn old_config_preserves_allowlist_and_defaults_blocklist_to_off() {
    for enforce in [true, false] {
        let config: Config =
            from_value(json!({"enforce":enforce, "patterns":["client/"]})).unwrap();
        let rules = Rules::compile(&config).unwrap();
        assert!(rules.allows(&[header("User-Agent", b"Client/1")]));
        assert_eq!(rules.allows(&[header("User-Agent", b"Other/1")]), !enforce);
        let saved = rules.into_config();
        assert_eq!(saved.patterns, ["client/"]);
        assert!(!saved.block_enabled && saved.block_patterns.is_empty());
    }
}
