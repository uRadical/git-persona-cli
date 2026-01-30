use anyhow::{Context, Result};
use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{display_path, Persona};

/// Write a local .gitconfig file for a persona
pub fn write_local_config(persona: &Persona, dir: &Path) -> Result<PathBuf> {
    let config_path = dir.join(".gitconfig");

    let mut lines = vec![
        "[user]".to_string(),
        format!("\tname = {}", persona.user_name),
        format!("\temail = {}", persona.email),
    ];

    if let Some(ref gpg_key) = persona.gpg_key {
        if !gpg_key.is_empty() {
            lines.push(format!("\tsigningkey = {}", gpg_key));
            lines.push(String::new());
            lines.push("[commit]".to_string());
            lines.push("\tgpgsign = true".to_string());
        }
    }

    if let Some(ref ssh_key) = persona.ssh_key {
        if !ssh_key.is_empty() {
            // Expand ~ in ssh key path
            let expanded_key = expand_tilde(ssh_key);
            lines.push(String::new());
            lines.push("[core]".to_string());
            lines.push(format!(
                "\tsshCommand = ssh -i {} -o IdentitiesOnly=yes",
                expanded_key
            ));
        }
    }

    lines.push(String::new());

    let content = lines.join("\n");
    fs::write(&config_path, content)
        .with_context(|| format!("Failed to write {}", config_path.display()))?;

    Ok(config_path)
}

/// Remove the local .gitconfig file
pub fn remove_local_config(dir: &Path) -> Result<()> {
    let config_path = dir.join(".gitconfig");

    if config_path.exists() {
        fs::remove_file(&config_path)
            .with_context(|| format!("Failed to remove {}", config_path.display()))?;
    }

    Ok(())
}

/// Generate the includeIf directive string
pub fn generate_include_if(dir: &Path) -> String {
    let dir_str = display_path(dir);
    // Ensure trailing slash for gitdir matching
    let dir_with_slash = if dir_str.ends_with('/') {
        dir_str
    } else {
        format!("{}/", dir_str)
    };

    format!(
        "[includeIf \"gitdir:{}\"]\n\tpath = {}.gitconfig",
        dir_with_slash, dir_with_slash
    )
}

/// Add includeIf to global gitconfig (with backup)
pub fn add_include_if_to_global(dir: &Path) -> Result<Option<PathBuf>> {
    let global_config = global_gitconfig_path()?;
    let include_if = generate_include_if(dir);
    let dir_display = display_path(dir);

    // Read existing content
    let existing = if global_config.exists() {
        fs::read_to_string(&global_config)
            .with_context(|| format!("Failed to read {}", global_config.display()))?
    } else {
        String::new()
    };

    // Check if includeIf already exists for this directory
    if existing.contains(&dir_display) {
        return Ok(None); // Already configured
    }

    // Create backup
    let backup_path = if global_config.exists() {
        Some(backup_global_gitconfig(&global_config)?)
    } else {
        None
    };

    // Append includeIf
    let new_content = if existing.is_empty() {
        include_if
    } else if existing.ends_with('\n') {
        format!("{}{}\n", existing, include_if)
    } else {
        format!("{}\n\n{}\n", existing, include_if)
    };

    fs::write(&global_config, new_content)
        .with_context(|| format!("Failed to write {}", global_config.display()))?;

    Ok(backup_path)
}

/// Remove includeIf from global gitconfig
pub fn remove_include_if_from_global(dir: &Path) -> Result<bool> {
    let global_config = global_gitconfig_path()?;

    if !global_config.exists() {
        return Ok(false);
    }

    let content = fs::read_to_string(&global_config)
        .with_context(|| format!("Failed to read {}", global_config.display()))?;

    let dir_display = display_path(dir);

    // Check if this directory is referenced
    if !content.contains(&dir_display) {
        return Ok(false);
    }

    // Backup before modifying
    backup_global_gitconfig(&global_config)?;

    // Remove the includeIf block for this directory
    let lines: Vec<&str> = content.lines().collect();
    let mut new_lines: Vec<&str> = Vec::new();
    let mut skip_next = false;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        if line.contains("[includeIf") && line.contains(&dir_display) {
            // Skip this line and the next (path = ...) line
            skip_next = true;
            i += 1;
            continue;
        }

        if skip_next && line.trim().starts_with("path") {
            skip_next = false;
            i += 1;
            continue;
        }

        skip_next = false;
        new_lines.push(line);
        i += 1;
    }

    // Clean up extra blank lines
    let new_content = new_lines.join("\n");
    let new_content = new_content.trim_end().to_string() + "\n";

    fs::write(&global_config, new_content)
        .with_context(|| format!("Failed to write {}", global_config.display()))?;

    Ok(true)
}

/// Get the global gitconfig path
pub fn global_gitconfig_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("Could not determine home directory")?;
    Ok(home.join(".gitconfig"))
}

/// Create a backup of global gitconfig
fn backup_global_gitconfig(path: &Path) -> Result<PathBuf> {
    let backup_base = path.with_extension("gitconfig.bak");

    let backup_path = if backup_base.exists() {
        // Use timestamp if .bak already exists
        let timestamp = Local::now().format("%Y%m%dT%H%M%S");
        path.with_extension(format!("gitconfig.bak.{}", timestamp))
    } else {
        backup_base
    };

    fs::copy(path, &backup_path)
        .with_context(|| format!("Failed to create backup at {}", backup_path.display()))?;

    Ok(backup_path)
}

/// Expand ~ to home directory
fn expand_tilde(path: &str) -> String {
    if path.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return format!("{}{}", home.display(), &path[1..]);
        }
    }
    path.to_string()
}
