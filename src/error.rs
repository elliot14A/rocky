use snafu::Snafu;
use std::path::PathBuf;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum RockyError {
    #[snafu(display("I/O error at {}: {source}", path.display()))]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },

    #[snafu(display("Failed to copy from {} to {}: {source}", src.display(), dst.display()))]
    Copy {
        src: PathBuf,
        dst: PathBuf,
        source: std::io::Error,
    },

    #[snafu(display("'{}' is not a directory", path.display()))]
    NotADirectory { path: PathBuf },

    #[snafu(display("Directory '{}' is not empty", path.display()))]
    TargetNotEmpty { path: PathBuf },

    #[snafu(display("Failed to execute process '{command}': {source}"))]
    ProcessSpawn {
        command: String,
        source: std::io::Error,
    },

    #[snafu(display(
        "Command '{command}' failed with exit code {status}{}: {stderr}",
        log_path.as_ref().map(|p| format!(" (see log: {})", p.display())).unwrap_or_default()
    ))]
    CommandExecution {
        command: String,
        status: i32,
        stderr: String,
        log_path: Option<PathBuf>,
    },

    #[snafu(display("Command '{command}' was terminated by signal"))]
    CommandSignaled { command: String },

    #[snafu(display("{kind} '{name}' already exists"))]
    AlreadyExists {
        kind: Kind,
        name: String,
        path: PathBuf,
    },

    #[snafu(display("{kind} '{name}' not found"))]
    NotFound {
        kind: Kind,
        name: String,
        path: PathBuf,
    },

    #[snafu(display("Invalid {kind} '{name}'"))]
    InvalidName { kind: Kind, name: String },

    #[snafu(display("Insecure path '{}'", path.display()))]
    InsecurePath { path: PathBuf, reason: String },

    #[snafu(display("Failed to parse Nix file at {}: {reason}", path.display()))]
    NixParse { path: PathBuf, reason: String },

    #[snafu(display("Failed to parse target '{raw}': {reason}"))]
    TargetParse { raw: String, reason: String },

    #[snafu(display("Identity key not specified: pass -i, --identity <path>"))]
    MissingIdentity,

    #[snafu(display("Missing target IP address for host '{host}'"))]
    MissingTargetIp { host: String },

    #[snafu(display(
        "Multiple environments found ([{}]); specify target environment with --env <name>",
        environments.join(", ")
    ))]
    AmbiguousEnvironment { environments: Vec<String> },

    #[snafu(display(
        "Invalid key-value syntax on line {line} in secret content: '{line_content}'"
    ))]
    InvalidSecretSyntax { line: usize, line_content: String },

    #[snafu(display("Mesh error: {reason}"))]
    Mesh { reason: String },

    #[snafu(display("Terminal error: {source}"))]
    Terminal { source: std::io::Error },

    #[snafu(display(
        "Tailscale mesh probe timed out for host '{host}' at {target}:{port} after {timeout}s: {stderr}"
    ))]
    TailscaleProbeTimeout {
        host: String,
        target: String,
        port: u16,
        timeout: u64,
        stderr: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fleet,
    Template,
    Provider,
    Environment,
    Host,
    Service,
    Secret,
    Mesh,
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fleet => write!(f, "Fleet"),
            Self::Template => write!(f, "Template"),
            Self::Provider => write!(f, "Provider"),
            Self::Environment => write!(f, "Environment"),
            Self::Host => write!(f, "Host"),
            Self::Service => write!(f, "Service"),
            Self::Secret => write!(f, "Secret"),
            Self::Mesh => write!(f, "Mesh"),
        }
    }
}

pub type Result<T, E = RockyError> = std::result::Result<T, E>;
