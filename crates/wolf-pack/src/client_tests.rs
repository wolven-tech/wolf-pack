//! What each client can run and how it installs.

use super::client::{Client, Install};

#[test]
fn only_claude_code_runs_hooks() {
    assert!(Client::ClaudeCode.runs_hooks());
    assert!(!Client::ClaudeChat.runs_hooks());
    assert!(!Client::Codex.runs_hooks());
}

#[test]
fn chat_has_no_shell() {
    assert!(Client::ClaudeCode.has_shell());
    assert!(Client::Codex.has_shell());
    assert!(!Client::ClaudeChat.has_shell());
}

#[test]
fn every_client_parses_back_from_its_name() {
    for client in Client::ALL {
        assert_eq!(Client::parse(client.name()), Some(client));
    }
    assert_eq!(Client::parse("cursor"), None);
}

#[test]
fn each_client_installs_its_own_way() {
    assert_eq!(
        Client::ClaudeCode.install("spec-writing", "pack"),
        Install::Command("claude plugin install spec-writing@pack".into())
    );
    assert_eq!(
        Client::Codex.install("spec-writing", "pack"),
        Install::Command("codex plugin add spec-writing@pack".into())
    );
    assert_eq!(
        Client::ClaudeChat.install("spec-writing", "pack"),
        Install::Ui("Customize → Plugins → spec-writing".into())
    );
}
