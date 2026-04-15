//! CLI definition.

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatArg {
    Raw,
    Json,
    Toml,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum EditTypeArg {
    String,
    Int,
    Float,
    Bool,
    Json,
}

/// jq for TOML — query, edit, and reformat TOML files from the shell.
#[derive(Parser, Debug)]
#[command(
    name = "toml-query",
    version,
    about = "Query, edit, and reformat TOML files from the shell",
    long_about = "toml-query reads a TOML file (or stdin) and prints the value at a \
                  given dot-path. Supports multiple output formats, in-place edits, \
                  key listing, length queries, and shell-script defaults."
)]
pub struct Cli {
    /// Input file (use `-` for stdin).
    pub file: String,

    /// Dot-path into the document. Examples: `package.name`, `bin[0].name`.
    /// Omit (or pass empty string) to address the root.
    #[arg(default_value = "")]
    pub path: String,

    /// Output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Raw)]
    pub format: FormatArg,

    /// Return exit code only: 0 if path exists, 1 otherwise.
    #[arg(long, conflicts_with_all = ["keys", "length", "edit", "default"])]
    pub exists: bool,

    /// Print the sorted list of keys at the addressed table.
    #[arg(long, conflicts_with_all = ["length", "edit"])]
    pub keys: bool,

    /// Print the length of the addressed array or table.
    #[arg(long, conflicts_with_all = ["edit"])]
    pub length: bool,

    /// If the path is not found, print this default instead and exit 0.
    #[arg(long, value_name = "VALUE")]
    pub default: Option<String>,

    /// Set the value at `path` to this string (or typed, see --type). Writes in place.
    #[arg(long, value_name = "VALUE")]
    pub edit: Option<String>,

    /// Type hint for --edit. Default: string.
    #[arg(long = "type", value_enum, default_value_t = EditTypeArg::String)]
    pub edit_type: EditTypeArg,
}
