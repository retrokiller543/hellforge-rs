//! Completions for `cargo hellforge`, by shell.

use std::io::{self, Write};

use clap::{Command, CommandFactory};
use clap_complete::{Shell, generate};

use crate::Cli;

pub fn write(shell: Shell, out: &mut dyn Write) -> io::Result<()> {
    let mut script = Vec::new();
    match shell {
        // Cargo's own completions for these two ask the ones of `cargo-hellforge` about `cargo hellforge`.
        Shell::Bash => {
            // clap's script mixes up its own names when the command's has a `-`, so only the last line has it.
            generate(shell, &mut Cli::command(), "cargo_hellforge", &mut script);
            script = String::from_utf8_lossy(&script).replace(" cargo_hellforge\n", " cargo-hellforge\n").into_bytes();
        }
        Shell::Zsh => generate(shell, &mut Cli::command(), "cargo-hellforge", &mut script),
        // In the others, they are of `cargo` itself, with this as its only command.
        _ => {
            let hellforge = Cli::command().name("hellforge").bin_name("cargo hellforge").disable_version_flag(true);
            let mut cargo =
                Command::new("cargo").disable_help_flag(true).disable_help_subcommand(true).subcommand(hellforge);
            generate(shell, &mut cargo, "cargo", &mut script);
        }
    }
    out.write_all(&script)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completions(shell: Shell) -> String {
        let mut text = Vec::new();
        write(shell, &mut text).unwrap();
        String::from_utf8(text).unwrap()
    }

    #[test]
    fn each_shell_completes_what_people_type() {
        let commands = [
            (Shell::Bash, "-o default cargo-hellforge\n"),
            (Shell::Zsh, "#compdef cargo-hellforge"),
            (Shell::Fish, "complete -c cargo -n \"__fish_cargo_using_subcommand hellforge"),
            (Shell::PowerShell, "-CommandName 'cargo'"),
            (Shell::Elvish, "arg-completer[cargo]"),
        ];
        for (shell, command) in commands {
            let text = completions(shell);
            assert!(text.contains(command), "{shell}: {text}");
            assert!(text.contains("install") && text.contains("author"), "{shell}");
        }
    }

    #[test]
    fn bash_finds_the_options_of_each_command() {
        let text = completions(Shell::Bash);
        let commands: Vec<_> =
            text.lines().filter_map(|line| line.trim().strip_prefix("cmd=\"")?.strip_suffix('"')).collect();
        assert!(commands.iter().any(|command| command.ends_with("install")));
        for command in commands.into_iter().filter(|command| !command.is_empty()) {
            assert!(text.contains(&format!("        {command})\n")), "{command}");
        }
    }
}
