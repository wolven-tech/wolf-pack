//! The agent clients a hub installs into, and what each can run.
//!
//! The router, the marketplace builder and the install guide all read this one table, so a new
//! client is a new variant here rather than prose in three places.

/// An agent app that runs hub entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Client {
    /// Claude Code in a terminal or the Claude Desktop Code tab.
    ClaudeCode,
    /// Claude Desktop Chat or Cowork, or claude.ai: no shell.
    ClaudeChat,
    /// Codex CLI, IDE extension or desktop app.
    Codex,
}

/// How a person installs one plugin in a client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Install {
    /// A command the agent runs for the user, after asking.
    Command(String),
    /// Steps in the client's UI; there is no shell to run a command in.
    Ui(String),
}

impl Client {
    pub const ALL: [Client; 3] = [Client::ClaudeCode, Client::ClaudeChat, Client::Codex];

    /// The name the CLI and the catalogue use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Client::ClaudeCode => "claude-code",
            Client::ClaudeChat => "claude-chat",
            Client::Codex => "codex",
        }
    }

    /// The client a CLI or catalogue name stands for.
    #[must_use]
    pub fn parse(name: &str) -> Option<Client> {
        Client::ALL.into_iter().find(|client| client.name() == name)
    }

    /// Hooks and output styles run only in Claude Code.
    #[must_use]
    pub fn runs_hooks(self) -> bool {
        matches!(self, Client::ClaudeCode)
    }

    /// Whether the client has a shell, which the developer-session audience proxy needs.
    #[must_use]
    pub fn has_shell(self) -> bool {
        matches!(self, Client::ClaudeCode | Client::Codex)
    }

    /// The install step for `plugin` from `marketplace`, as this client takes it.
    #[must_use]
    pub fn install(self, plugin: &str, marketplace: &str) -> Install {
        match self {
            Client::ClaudeCode => {
                Install::Command(format!("claude plugin install {plugin}@{marketplace}"))
            }
            Client::ClaudeChat => Install::Ui(format!("Customize → Plugins → {plugin}")),
            Client::Codex => Install::Command(format!("codex plugin add {plugin}@{marketplace}")),
        }
    }
}
