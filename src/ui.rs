//! Terminal styling for stderr (design brief §4): raw ANSI, only when stderr is a TTY
//! and `NO_COLOR` is unset or empty. Piped output is always plain.

use std::io::IsTerminal;

pub const BOLD_CYAN: &str = "\x1b[1;36m";
pub const DIM: &str = "\x1b[2m";
pub const RED: &str = "\x1b[31m";
pub const YELLOW: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

pub fn colour() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

/// Wraps `text` in `code` when colour is on, otherwise returns it unchanged.
pub fn paint(code: &str, text: &str) -> String {
    if colour() {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}
