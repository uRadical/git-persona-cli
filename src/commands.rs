use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use colored::Colorize;
use dialoguer::{Input, Select};
use std::env;
use std::io;

use crate::config::{display_path, validate_color, Config, Persona};
use crate::gitconfig::{
    add_include_if_to_global, generate_include_if, remove_include_if_from_global,
    remove_local_config, write_local_config,
};
use crate::shell::{ansi_reset, bash_init, color_to_ansi, color_to_colored, fish_init, zsh_init};

#[derive(Parser)]
#[command(name = "git-persona")]
#[command(about = "Manage multiple Git identities with ease")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// List all personas
    List {
        /// Show locations where each persona is applied
        #[arg(short, long)]
        all: bool,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Add a new persona
    Add {
        /// Name for the persona
        name: Option<String>,
        /// Git user.name
        #[arg(short = 'n', long = "name")]
        user_name: Option<String>,
        /// Git user.email
        #[arg(short, long)]
        email: Option<String>,
        /// Path to SSH key
        #[arg(short = 'k', long)]
        ssh_key: Option<String>,
        /// GPG signing key ID
        #[arg(short, long)]
        gpg_key: Option<String>,
        /// Color for prompt display
        #[arg(short, long)]
        color: Option<String>,
    },
    /// Edit an existing persona
    Edit {
        /// Name of the persona to edit
        name: String,
    },
    /// Remove a persona
    Rm {
        /// Name of the persona to remove
        name: String,
        /// Force removal even if persona is in use
        #[arg(short, long)]
        force: bool,
    },
    /// Apply a persona to the current directory
    Apply {
        /// Name of the persona to apply
        name: Option<String>,
        /// Only output the includeIf directive, don't modify files
        #[arg(long)]
        manual: bool,
    },
    /// Remove persona from current directory
    Unapply,
    /// Show the current persona for this directory
    Status {
        /// Output as JSON
        #[arg(long)]
        json: bool,
        /// Output colored string for shell prompt
        #[arg(long)]
        prompt: bool,
    },
    /// Show detailed config resolution for current directory
    Which,
    /// Output shell integration script
    Init {
        /// Shell type
        #[arg(value_enum)]
        shell: ShellType,
    },
    /// Output shell completion script
    Completion {
        /// Shell type
        #[arg(value_enum)]
        shell: ShellType,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ShellType {
    Bash,
    Zsh,
    Fish,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::List { all, json } => cmd_list(all, json),
        Commands::Add {
            name,
            user_name,
            email,
            ssh_key,
            gpg_key,
            color,
        } => cmd_add(name, user_name, email, ssh_key, gpg_key, color),
        Commands::Edit { name } => cmd_edit(name),
        Commands::Rm { name, force } => cmd_rm(name, force),
        Commands::Apply { name, manual } => cmd_apply(name, manual),
        Commands::Unapply => cmd_unapply(),
        Commands::Status { json, prompt } => cmd_status(json, prompt),
        Commands::Which => cmd_which(),
        Commands::Init { shell } => cmd_init(shell),
        Commands::Completion { shell } => cmd_completion(shell),
    }
}

fn cmd_list(all: bool, json: bool) -> Result<()> {
    let config = Config::load()?;
    let cwd = env::current_dir()?;
    let current_persona = config.get_persona_for_path(&cwd);

    if json {
        println!("{}", serde_json::to_string_pretty(&config)?);
        return Ok(());
    }

    if config.personas.is_empty() {
        println!("No personas configured. Use 'git-persona add' to create one.");
        return Ok(());
    }

    for (name, persona) in &config.personas {
        let is_current = current_persona.is_some_and(|p| p.name == *name);
        let marker = if is_current { "*" } else { " " };
        let color = color_to_colored(&persona.color);
        let name_colored = name.color(color);

        if all {
            println!("{} {} ({})", marker, name_colored, persona.color);
            let locations = config.get_locations_for_persona(name);
            if locations.is_empty() {
                println!("    (not applied anywhere)");
            } else {
                for loc in locations {
                    println!("    {}", display_path(&loc.path));
                }
            }
            println!();
        } else {
            let suffix = if is_current { " ← current" } else { "" };
            println!("{} {} ({}){}", marker, name_colored, persona.color, suffix);
        }
    }

    Ok(())
}

fn cmd_add(
    name: Option<String>,
    user_name: Option<String>,
    email: Option<String>,
    ssh_key: Option<String>,
    gpg_key: Option<String>,
    color: Option<String>,
) -> Result<()> {
    let mut config = Config::load()?;

    // Check if we have enough info for non-interactive mode
    let is_interactive = name.is_none() || user_name.is_none() || email.is_none();

    let name = match name {
        Some(n) => n,
        None => Input::new().with_prompt("Persona name").interact_text()?,
    };

    if config.personas.contains_key(&name) {
        anyhow::bail!(
            "Persona '{}' already exists. Use 'git-persona edit' to modify.",
            name
        );
    }

    let user_name = match user_name {
        Some(n) => n,
        None => Input::new().with_prompt("Git user.name").interact_text()?,
    };

    let email = match email {
        Some(e) => e,
        None => Input::new().with_prompt("Git user.email").interact_text()?,
    };

    let ssh_key = match ssh_key {
        Some(k) => {
            if k.is_empty() {
                None
            } else {
                Some(k)
            }
        }
        None if is_interactive => {
            let key: String = Input::new()
                .with_prompt("SSH key path (optional)")
                .allow_empty(true)
                .interact_text()?;
            if key.is_empty() {
                None
            } else {
                Some(key)
            }
        }
        None => None,
    };

    let gpg_key = match gpg_key {
        Some(g) => {
            if g.is_empty() {
                None
            } else {
                Some(g)
            }
        }
        None if is_interactive => {
            let key: String = Input::new()
                .with_prompt("GPG key ID (optional)")
                .allow_empty(true)
                .interact_text()?;
            if key.is_empty() {
                None
            } else {
                Some(key)
            }
        }
        None => None,
    };

    let color = match color {
        Some(c) => validate_color(&c)?,
        None if is_interactive => {
            let colors = vec!["blue", "green", "cyan", "magenta", "yellow", "red", "white"];
            let default_idx = colors
                .iter()
                .position(|&c| c == config.next_available_color())
                .unwrap_or(0);

            let selection = Select::new()
                .with_prompt("Color for prompt")
                .items(&colors)
                .default(default_idx)
                .interact()?;

            colors[selection].to_string()
        }
        None => config.next_available_color(),
    };

    let persona = Persona {
        name: name.clone(),
        user_name,
        email,
        ssh_key,
        gpg_key,
        color: color.clone(),
    };

    config.add_persona(persona)?;
    config.save()?;

    let color_display = color_to_colored(&color);
    println!(
        "{} Created persona '{}'",
        "✓".green(),
        name.color(color_display)
    );

    Ok(())
}

fn cmd_edit(name: String) -> Result<()> {
    let mut config = Config::load()?;

    let persona = config
        .get_persona_mut(&name)
        .ok_or_else(|| anyhow::anyhow!("Persona '{}' does not exist", name))?;

    println!(
        "Editing persona '{}' (press Enter to keep current value)\n",
        name
    );

    let new_user_name: String = Input::new()
        .with_prompt("Git user.name")
        .with_initial_text(&persona.user_name)
        .interact_text()?;
    persona.user_name = new_user_name;

    let new_email: String = Input::new()
        .with_prompt("Git user.email")
        .with_initial_text(&persona.email)
        .interact_text()?;
    persona.email = new_email;

    let current_ssh = persona.ssh_key.clone().unwrap_or_default();
    let new_ssh: String = Input::new()
        .with_prompt("SSH key path")
        .with_initial_text(&current_ssh)
        .allow_empty(true)
        .interact_text()?;
    persona.ssh_key = if new_ssh.is_empty() {
        None
    } else {
        Some(new_ssh)
    };

    let current_gpg = persona.gpg_key.clone().unwrap_or_default();
    let new_gpg: String = Input::new()
        .with_prompt("GPG key ID")
        .with_initial_text(&current_gpg)
        .allow_empty(true)
        .interact_text()?;
    persona.gpg_key = if new_gpg.is_empty() {
        None
    } else {
        Some(new_gpg)
    };

    let colors = vec!["blue", "green", "cyan", "magenta", "yellow", "red", "white"];
    let current_idx = colors.iter().position(|&c| c == persona.color).unwrap_or(0);
    let selection = Select::new()
        .with_prompt("Color for prompt")
        .items(&colors)
        .default(current_idx)
        .interact()?;
    persona.color = colors[selection].to_string();

    config.save()?;

    // Update any existing .gitconfig files for this persona
    let locations = config.get_locations_for_persona(&name);
    let persona = config.get_persona(&name).unwrap();
    for loc in locations {
        write_local_config(persona, &loc.path)?;
    }

    println!("\n{} Updated persona '{}'", "✓".green(), name);

    Ok(())
}

fn cmd_rm(name: String, force: bool) -> Result<()> {
    let mut config = Config::load()?;

    // Check if in use
    let locations = config.get_locations_for_persona(&name);
    if !locations.is_empty() && !force {
        println!(
            "{} Persona '{}' is in use at {} location(s):",
            "Error:".red(),
            name,
            locations.len()
        );
        for loc in &locations {
            println!("  {}", display_path(&loc.path));
        }
        println!("\nUse --force to remove anyway.");
        std::process::exit(1);
    }

    // Remove persona and get locations that were using it
    let removed_locations = config.remove_persona(&name, force)?;

    // Clean up .gitconfig files and includeIf entries
    for loc in &removed_locations {
        remove_local_config(&loc.path)?;
        println!(
            "{} Removed {}.gitconfig",
            "✓".green(),
            display_path(&loc.path)
        );

        if remove_include_if_from_global(&loc.path)? {
            println!("{} Updated ~/.gitconfig", "✓".green());
        }
    }

    config.save()?;
    println!("{} Deleted persona '{}'", "✓".green(), name);

    Ok(())
}

fn cmd_apply(name: Option<String>, manual: bool) -> Result<()> {
    let mut config = Config::load()?;
    let cwd = env::current_dir()?;

    // Determine which persona to apply
    let persona_name = match name {
        Some(n) => n,
        None => {
            let names: Vec<&str> = config.persona_names();
            if names.is_empty() {
                anyhow::bail!("No personas configured. Use 'git-persona add' to create one.");
            }
            if names.len() == 1 {
                names[0].to_string()
            } else {
                let selection = Select::new()
                    .with_prompt("Select persona to apply")
                    .items(&names)
                    .interact()?;
                names[selection].to_string()
            }
        }
    };

    let persona = config
        .get_persona(&persona_name)
        .ok_or_else(|| anyhow::anyhow!("Persona '{}' does not exist", persona_name))?
        .clone();

    if manual {
        println!("Add this to your ~/.gitconfig:\n");
        println!("{}", generate_include_if(&cwd));
        return Ok(());
    }

    // Write local .gitconfig
    let config_path = write_local_config(&persona, &cwd)?;
    println!("{} Created {}", "✓".green(), display_path(&config_path));

    // Update global gitconfig
    if let Some(backup) = add_include_if_to_global(&cwd)? {
        println!(
            "{} Updated ~/.gitconfig (backup: {})",
            "✓".green(),
            display_path(&backup)
        );
    } else {
        println!("{} Updated ~/.gitconfig", "✓".green());
    }

    // Record the location
    config.apply_persona_to_location(&persona_name, cwd)?;
    config.save()?;

    Ok(())
}

fn cmd_unapply() -> Result<()> {
    let mut config = Config::load()?;
    let cwd = env::current_dir()?;

    // Check if there's a persona applied here
    if config.get_persona_for_path(&cwd).is_none() {
        anyhow::bail!("No persona applied at {}", display_path(&cwd));
    }

    // Remove local .gitconfig
    remove_local_config(&cwd)?;
    println!("{} Removed {}.gitconfig", "✓".green(), display_path(&cwd));

    // Remove from global gitconfig
    if remove_include_if_from_global(&cwd)? {
        println!("{} Updated ~/.gitconfig", "✓".green());
    }

    // Remove location from config
    config.remove_location(&cwd)?;
    config.save()?;

    Ok(())
}

fn cmd_status(json: bool, prompt: bool) -> Result<()> {
    let config = Config::load()?;
    let cwd = env::current_dir()?;

    match config.get_persona_for_path(&cwd) {
        Some(persona) => {
            if json {
                let output = serde_json::json!({
                    "persona": persona.name,
                    "user_name": persona.user_name,
                    "email": persona.email,
                    "color": persona.color,
                });
                println!("{}", serde_json::to_string(&output)?);
            } else if prompt {
                // Output colored escape sequence for shell prompt
                let ansi_color = color_to_ansi(&persona.color);
                let reset = ansi_reset();
                print!(" {}[{}]{}", ansi_color, persona.name, reset);
            } else {
                println!("{}", persona.name);
            }
            Ok(())
        }
        None => {
            if json {
                println!("null");
            }
            // Exit 1 when no persona (useful for prompt scripts)
            std::process::exit(1);
        }
    }
}

fn cmd_which() -> Result<()> {
    let config = Config::load()?;
    let cwd = env::current_dir()?;

    match config.get_persona_for_path(&cwd) {
        Some(persona) => {
            let color = color_to_colored(&persona.color);

            println!("{}", "Persona".bold());
            println!("  Name:  {}", persona.name.color(color));
            println!("  Color: {}", persona.color);
            println!();
            println!("{}", "Git Config".bold());
            println!("  user.name:  {}", persona.user_name);
            println!("  user.email: {}", persona.email);
            if let Some(ref key) = persona.ssh_key {
                println!("  core.sshCommand: ssh -i {} -o IdentitiesOnly=yes", key);
            }
            if let Some(ref key) = persona.gpg_key {
                println!("  user.signingkey: {}", key);
                println!("  commit.gpgsign: true");
            }
            println!();
            println!("{}", "Source".bold());
            println!("  Config: {}", display_path(&crate::config::config_path()?));
            println!("  Local:  {}.gitconfig", display_path(&cwd));
        }
        None => {
            println!("No persona applied at {}", display_path(&cwd));
            std::process::exit(1);
        }
    }

    Ok(())
}

fn cmd_init(shell: ShellType) -> Result<()> {
    let script = match shell {
        ShellType::Bash => bash_init(),
        ShellType::Zsh => zsh_init(),
        ShellType::Fish => fish_init(),
    };
    println!("{}", script);
    Ok(())
}

fn cmd_completion(shell: ShellType) -> Result<()> {
    match shell {
        ShellType::Zsh => {
            print!("{}", ZSH_COMPLETION);
        }
        _ => {
            let mut cmd = Cli::command();
            let shell = match shell {
                ShellType::Bash => Shell::Bash,
                ShellType::Fish => Shell::Fish,
                _ => unreachable!(),
            };
            generate(shell, &mut cmd, "git-persona", &mut io::stdout());
        }
    }
    Ok(())
}

const ZSH_COMPLETION: &str = r#"#compdef git-persona

_git-persona() {
  local curcontext="$curcontext"

  if (( CURRENT > 2 )) && [[ "$words[2]" != -* ]]; then
    case $words[2] in
      list)
        local -a opts
        opts=('-a:Show locations where each persona is applied' '--all:Show locations' '--json:Output as JSON' '-h:Print help' '--help:Print help')
        _describe 'option' opts
        return ;;
      add)
        if [[ "$words[CURRENT-1]" == -n || "$words[CURRENT-1]" == --name || "$words[CURRENT-1]" == -e || "$words[CURRENT-1]" == --email || "$words[CURRENT-1]" == -k || "$words[CURRENT-1]" == --ssh-key || "$words[CURRENT-1]" == -g || "$words[CURRENT-1]" == --gpg-key || "$words[CURRENT-1]" == -c || "$words[CURRENT-1]" == --color ]]; then
          if [[ "$words[CURRENT-1]" == -k || "$words[CURRENT-1]" == --ssh-key ]]; then _files; else _message 'value'; fi
          return
        fi
        local -a opts
        opts=('-n:Git user.name' '--name:Git user.name' '-e:Git user.email' '--email:Git user.email' '-k:Path to SSH key' '--ssh-key:Path to SSH key' '-g:GPG signing key ID' '--gpg-key:GPG signing key ID' '-c:Color for prompt display' '--color:Color for prompt display' '-h:Print help' '--help:Print help')
        _describe 'option' opts
        return ;;
      edit|rm|apply)
        if [[ "$PREFIX" == -* ]]; then
          local -a opts
          case $words[2] in
            rm) opts=('-f:Force removal' '--force:Force removal' '-h:Print help' '--help:Print help') ;;
            apply) opts=('--manual:Only output the includeIf directive' '-h:Print help' '--help:Print help') ;;
            *) opts=('-h:Print help' '--help:Print help') ;;
          esac
          _describe 'option' opts
        else
          __git_persona_names
        fi
        return ;;
      unapply|status|which) return ;;
      init|completion)
        if (( CURRENT == 3 )); then
          local -a shells; shells=(bash zsh fish)
          _describe 'shell' shells
        fi
        return ;;
      help)
        local -a cmds
        cmds=(list add edit rm apply unapply status which init completion)
        _describe 'command' cmds
        return ;;
    esac
  fi

  if [[ "$PREFIX" == -* ]]; then
    local -a opts
    opts=('-h:Print help' '--help:Print help' '-V:Print version' '--version:Print version')
    _describe 'option' opts
  else
    local -a commands
    commands=(
      'list:List all personas'
      'add:Add a new persona'
      'edit:Edit an existing persona'
      'rm:Remove a persona'
      'apply:Apply a persona to the current directory'
      'unapply:Remove persona from current directory'
      'status:Show the current persona for this directory'
      'which:Show detailed config resolution for current directory'
      'init:Output shell integration script'
      'completion:Output shell completion script'
      'help:Print this message or the help of the given subcommand(s)'
    )
    _describe 'command' commands
  fi
}

__git_persona_names() {
  local -a personas
  personas=("${(@f)$(git-persona list 2>/dev/null | grep '^  ' | sed 's/^ *//' | cut -d' ' -f1)}")
  [[ -n "$personas" ]] && _describe 'persona' personas
}

_git-persona "$@"
"#;
