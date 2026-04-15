//! toml-query — jq for TOML.
//!
//!   main.rs    → CLI entry, dispatch, exit codes
//!   cli.rs     → clap definitions
//!   path.rs    → parse "a.b[2].c" into segments
//!   query.rs   → walk a toml::Value by path, get/set/exists/keys/length
//!   format.rs  → render raw/json/toml output, parse --edit RHS
//!
//! Exit codes:
//!   0 — found / success
//!   1 — not found (path missing, --exists false, read failure in most cases)
//!   2 — bad args, parse error, type mismatch

mod cli;
mod format;
mod path;
mod query;

use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, EditTypeArg, FormatArg};
use crate::format::{parse_edit_value, render, EditType, Format};
use crate::query::QueryError;

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(&cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("toml-query: {}", e);
            ExitCode::from(2)
        }
    }
}

fn run(cli: &Cli) -> Result<ExitCode, String> {
    // Read input.
    let input = if cli.file == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("stdin read: {}", e))?;
        buf
    } else {
        fs::read_to_string(&cli.file).map_err(|e| format!("{}: {}", cli.file, e))?
    };

    // Parse path.
    let segments = path::parse(&cli.path).map_err(|e| e.to_string())?;

    // --edit branch runs first: load, mutate, write back.
    if let Some(edit_raw) = &cli.edit {
        if cli.file == "-" {
            return Err("--edit does not support stdin".into());
        }
        let mut doc: toml::Value = input.parse().map_err(|e| format!("toml parse: {}", e))?;
        let ty = match cli.edit_type {
            EditTypeArg::String => EditType::String,
            EditTypeArg::Int => EditType::Int,
            EditTypeArg::Float => EditType::Float,
            EditTypeArg::Bool => EditType::Bool,
            EditTypeArg::Json => EditType::Json,
        };
        let new_val = parse_edit_value(edit_raw, ty)?;
        query::set(&mut doc, &segments, new_val).map_err(|e| e.to_string())?;
        let serialized = toml::to_string(&doc).map_err(|e| format!("toml emit: {}", e))?;
        fs::write(&cli.file, serialized).map_err(|e| format!("{}: {}", cli.file, e))?;
        return Ok(ExitCode::SUCCESS);
    }

    // Parse input for read path.
    let doc: toml::Value = input.parse().map_err(|e| format!("toml parse: {}", e))?;

    // --exists: pure predicate, no output.
    if cli.exists {
        return Ok(if query::exists(&doc, &segments) {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }

    // Walk the path.
    let found = query::get(&doc, &segments);

    let value = match found {
        Ok(v) => v,
        Err(QueryError::NotFound(_)) => {
            // --default fallback.
            if let Some(d) = &cli.default {
                println!("{}", d);
                return Ok(ExitCode::SUCCESS);
            }
            return Ok(ExitCode::from(1));
        }
        Err(QueryError::TypeMismatch(msg)) => {
            return Err(msg);
        }
    };

    // --keys: sorted key list.
    if cli.keys {
        let ks = query::keys(value).map_err(|e| e.to_string())?;
        let out = ks.join("\n");
        println!("{}", out);
        return Ok(ExitCode::SUCCESS);
    }

    // --length: count.
    if cli.length {
        let n = query::length(value).map_err(|e| e.to_string())?;
        println!("{}", n);
        return Ok(ExitCode::SUCCESS);
    }

    // Normal output.
    let fmt = match cli.format {
        FormatArg::Raw => Format::Raw,
        FormatArg::Json => Format::Json,
        FormatArg::Toml => Format::Toml,
    };
    let rendered = render(value, fmt)?;
    // toml/json may contain a trailing newline already; normalize.
    let out = io::stdout();
    let mut out = out.lock();
    if rendered.ends_with('\n') {
        write!(out, "{}", rendered).ok();
    } else {
        writeln!(out, "{}", rendered).ok();
    }
    Ok(ExitCode::SUCCESS)
}
