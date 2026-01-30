use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Persona {
    pub name: String,
    pub user_name: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpg_key: Option<String>,
    #[serde(default = "default_color")]
    pub color: String,
}

fn default_color() -> String {
    "white".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Location {
    pub path: PathBuf,
    pub persona_name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub personas: HashMap<String, Persona>,
    #[serde(default)]
    pub locations: Vec<Location>,
}

const COLORS: &[&str] = &["blue", "green", "cyan", "magenta", "yellow", "red", "white"];

impl Config {
    /// Load config from disk, or return empty config if file doesn't exist
    pub fn load() -> Result<Self> {
        let path = config_path()?;

        if !path.exists() {
            return Ok(Config::default());
        }

        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config from {}", path.display()))?;

        let config: Config =
            serde_json::from_str(&content).with_context(|| "Failed to parse config file")?;

        Ok(config)
    }

    /// Save config to disk
    pub fn save(&self) -> Result<()> {
        let path = config_path()?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create config directory: {}", parent.display())
            })?;
        }

        let content =
            serde_json::to_string_pretty(self).with_context(|| "Failed to serialize config")?;

        fs::write(&path, content)
            .with_context(|| format!("Failed to write config to {}", path.display()))?;

        Ok(())
    }

    /// Add a new persona
    pub fn add_persona(&mut self, persona: Persona) -> Result<()> {
        if self.personas.contains_key(&persona.name) {
            anyhow::bail!("Persona '{}' already exists", persona.name);
        }
        self.personas.insert(persona.name.clone(), persona);
        Ok(())
    }

    /// Get a persona by name
    pub fn get_persona(&self, name: &str) -> Option<&Persona> {
        self.personas.get(name)
    }

    /// Get a mutable persona by name
    pub fn get_persona_mut(&mut self, name: &str) -> Option<&mut Persona> {
        self.personas.get_mut(name)
    }

    /// Remove a persona, returns locations that were using it
    pub fn remove_persona(&mut self, name: &str, force: bool) -> Result<Vec<Location>> {
        if !self.personas.contains_key(name) {
            anyhow::bail!("Persona '{}' does not exist", name);
        }

        let in_use: Vec<Location> = self
            .locations
            .iter()
            .filter(|l| l.persona_name == name)
            .cloned()
            .collect();

        if !in_use.is_empty() && !force {
            anyhow::bail!(
                "Persona '{}' is in use at {} location(s). Use --force to remove anyway.",
                name,
                in_use.len()
            );
        }

        // Remove the persona
        self.personas.remove(name);

        // Remove associated locations
        self.locations.retain(|l| l.persona_name != name);

        Ok(in_use)
    }

    /// Get all locations for a persona
    pub fn get_locations_for_persona(&self, name: &str) -> Vec<&Location> {
        self.locations
            .iter()
            .filter(|l| l.persona_name == name)
            .collect()
    }

    /// Get the persona for a given path (checks if path is under any registered location)
    pub fn get_persona_for_path(&self, path: &Path) -> Option<&Persona> {
        let abs_path = path.canonicalize().ok()?;

        // Find the most specific (longest) matching location
        let mut best_match: Option<&Location> = None;

        for loc in &self.locations {
            if let Ok(loc_canonical) = loc.path.canonicalize() {
                if abs_path.starts_with(&loc_canonical) {
                    match best_match {
                        None => best_match = Some(loc),
                        Some(current) => {
                            if loc.path.components().count() > current.path.components().count() {
                                best_match = Some(loc);
                            }
                        }
                    }
                }
            }
        }

        best_match.and_then(|loc| self.personas.get(&loc.persona_name))
    }

    /// Add or update a location
    pub fn apply_persona_to_location(&mut self, persona_name: &str, path: PathBuf) -> Result<()> {
        if !self.personas.contains_key(persona_name) {
            anyhow::bail!("Persona '{}' does not exist", persona_name);
        }

        let abs_path = path
            .canonicalize()
            .with_context(|| format!("Failed to resolve path: {}", path.display()))?;

        // Check if location already exists
        for loc in &mut self.locations {
            if loc.path == abs_path {
                loc.persona_name = persona_name.to_string();
                return Ok(());
            }
        }

        self.locations.push(Location {
            path: abs_path,
            persona_name: persona_name.to_string(),
        });

        Ok(())
    }

    /// Remove a location
    pub fn remove_location(&mut self, path: &Path) -> Result<()> {
        let abs_path = path
            .canonicalize()
            .with_context(|| format!("Failed to resolve path: {}", path.display()))?;

        let len_before = self.locations.len();
        self.locations.retain(|l| l.path != abs_path);

        if self.locations.len() == len_before {
            anyhow::bail!("No persona applied at {}", path.display());
        }

        Ok(())
    }

    /// Get the next available color (one not already in use)
    pub fn next_available_color(&self) -> String {
        let used_colors: Vec<&str> = self.personas.values().map(|p| p.color.as_str()).collect();

        for color in COLORS {
            if !used_colors.contains(color) {
                return color.to_string();
            }
        }

        // All colors used, return first color
        COLORS[0].to_string()
    }

    /// Get all persona names (for completion)
    pub fn persona_names(&self) -> Vec<&str> {
        self.personas.keys().map(|s| s.as_str()).collect()
    }
}

/// Get the config file path
pub fn config_path() -> Result<PathBuf> {
    let config_dir = if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(xdg)
    } else {
        dirs::home_dir()
            .context("Could not determine home directory")?
            .join(".config")
    };

    Ok(config_dir.join("git-persona").join("config.json"))
}

/// Expand ~ in paths for display
pub fn display_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(stripped) = path.strip_prefix(&home) {
            return format!("~/{}", stripped.display());
        }
    }
    path.display().to_string()
}

/// Parse color string and validate
pub fn validate_color(color: &str) -> Result<String> {
    let valid_colors = [
        "black",
        "red",
        "green",
        "yellow",
        "blue",
        "magenta",
        "cyan",
        "white",
        "bright-black",
        "bright-red",
        "bright-green",
        "bright-yellow",
        "bright-blue",
        "bright-magenta",
        "bright-cyan",
        "bright-white",
    ];

    let color = color.to_lowercase();
    if valid_colors.contains(&color.as_str()) {
        Ok(color)
    } else {
        anyhow::bail!(
            "Invalid color '{}'. Valid colors: {}",
            color,
            valid_colors.join(", ")
        )
    }
}
