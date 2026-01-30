use colored::Color;

/// Get bash shell integration script
pub fn bash_init() -> &'static str {
    r#"# git-persona shell integration for bash
# Add this to your ~/.bashrc

_git_persona_prompt() {
    local info
    info=$(git-persona status --prompt 2>/dev/null)
    if [[ -n "$info" ]]; then
        printf '%b' "$info"
    fi
}

# Add to your PS1, for example:
# PS1='\w$(_git_persona_prompt)\$ '

# Enable completions
eval "$(git-persona completion bash)"
"#
}

/// Get zsh shell integration script
pub fn zsh_init() -> &'static str {
    r#"# git-persona shell integration for zsh
# Add this to your ~/.zshrc

_git_persona_prompt() {
    local info
    info=$(git-persona status --prompt 2>/dev/null)
    if [[ -n "$info" ]]; then
        printf '%b' "$info"
    fi
}

# Add to your PROMPT, for example:
# PROMPT='%~$(_git_persona_prompt)%# '

# Enable completions
eval "$(git-persona completion zsh)"
"#
}

/// Get fish shell integration script
pub fn fish_init() -> &'static str {
    r#"# git-persona shell integration for fish
# Add this to your ~/.config/fish/config.fish

function _git_persona_prompt
    set -l info (git-persona status --prompt 2>/dev/null)
    if test -n "$info"
        printf '%b' "$info"
    end
end

# Add to your fish_prompt function, for example:
# function fish_prompt
#     echo -n (prompt_pwd)(_git_persona_prompt)'> '
# end

# Enable completions
git-persona completion fish | source
"#
}

/// Convert color name to ANSI escape code
pub fn color_to_ansi(color: &str) -> &'static str {
    match color.to_lowercase().as_str() {
        "black" => "\x1b[30m",
        "red" => "\x1b[31m",
        "green" => "\x1b[32m",
        "yellow" => "\x1b[33m",
        "blue" => "\x1b[34m",
        "magenta" => "\x1b[35m",
        "cyan" => "\x1b[36m",
        "white" => "\x1b[37m",
        "bright-black" => "\x1b[90m",
        "bright-red" => "\x1b[91m",
        "bright-green" => "\x1b[92m",
        "bright-yellow" => "\x1b[93m",
        "bright-blue" => "\x1b[94m",
        "bright-magenta" => "\x1b[95m",
        "bright-cyan" => "\x1b[96m",
        "bright-white" => "\x1b[97m",
        _ => "\x1b[37m", // default to white
    }
}

/// ANSI reset code
pub fn ansi_reset() -> &'static str {
    "\x1b[0m"
}

/// Convert color name to colored crate Color
pub fn color_to_colored(color: &str) -> Color {
    match color.to_lowercase().as_str() {
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "white" => Color::White,
        "bright-black" => Color::BrightBlack,
        "bright-red" => Color::BrightRed,
        "bright-green" => Color::BrightGreen,
        "bright-yellow" => Color::BrightYellow,
        "bright-blue" => Color::BrightBlue,
        "bright-magenta" => Color::BrightMagenta,
        "bright-cyan" => Color::BrightCyan,
        "bright-white" => Color::BrightWhite,
        _ => Color::White,
    }
}
