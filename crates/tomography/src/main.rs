//! The `tomography` command.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use tomography::project::Project;

mod cli;

use cli::Format;

/// Check a codebase against a map of the architecture it should have.
#[derive(Parser)]
#[command(name = "tomography", version, about, max_term_width = 100)]
struct Arguments {
    /// The map to use. Without it, the nearest tomography.yaml at or above the current folder.
    #[arg(long, global = true, value_name = "FILE")]
    map: Option<PathBuf>,
    /// The codebase to scan. Without it, the folder the map is in.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,
    /// Facts another tool found, for files in a language Tomography doesn't read. May be given more than once.
    #[arg(long, global = true, value_name = "FILE")]
    facts: Vec<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Report where the code and the map differ. Exits 1 when there are errors.
    Check {
        /// Report only on these files and folders. The whole codebase is still scanned.
        paths: Vec<PathBuf>,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
        /// Write the errors found now to tomography.baseline.json, so that only new ones fail the check.
        #[arg(long)]
        update_baseline: bool,
        /// Fail on every error, whatever tomography.baseline.json lists.
        #[arg(long)]
        no_baseline: bool,
    },
    /// List what goes over the map's size and complexity limits, for a reviewer. Never fails.
    Complexity {
        /// Report only on these files and folders.
        paths: Vec<PathBuf>,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
    },
    /// Say what a rule means, how to fix what it finds, and how to excuse it. Without a rule, list them all.
    Explain {
        rule: Option<String>,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
    },
    /// Say what the map holds a file, folder, module, pipeline or pin to. A path doesn't have to exist yet.
    Show {
        /// A path, or the id of a module, pipeline or pin. `module:x`, `pipeline:x`, `pin:x` and `file:x` say which is meant.
        thing: String,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
    },
    /// Draft a tomography.yaml from the codebase as it is: a module for each folder, and every use that exists permitted.
    Init {
        /// Write over a map that is there already.
        #[arg(long)]
        force: bool,
    },
    /// Show the board in a browser, scanning again whenever the page asks.
    Serve {
        /// 0 picks a free one.
        #[arg(long, default_value_t = 8765)]
        port: u16,
        /// Offer every map in this folder, in place of the project's own.
        #[arg(long, value_name = "DIR")]
        maps: Option<PathBuf>,
    },
    /// Write the result of a scan for an app to embed. Exits 0 whatever the scan finds.
    Export {
        /// Where to write it. Without it, to standard output.
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
        /// Write one self-contained page that shows the board, in place of the JSON document.
        #[arg(long)]
        html: bool,
        /// The theme to put in the page. Without it, the tomography.css beside the map, if there is one.
        #[arg(long, value_name = "FILE", requires = "html")]
        css: Option<PathBuf>,
    },
    /// Write tomography.css beside the map: every colour and font of the board, ready to change.
    Theme {
        /// Write over a theme file that is there already.
        #[arg(long)]
        force: bool,
    },
    /// Print the JSON Schema of something Tomography reads or writes, as this version understands it.
    Schema {
        #[arg(value_enum)]
        of: SchemaOf,
    },
    /// Print what the analyzers found in each file, with every import followed: the document `--facts` reads.
    Facts,
    /// Print each file's facts as the analyzers found them, before imports are resolved.
    #[command(hide = true)]
    RawFacts,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum SchemaOf {
    /// The map: tomography.yaml.
    Map,
    /// The result document that check --format json and export write.
    Result,
    /// The facts document that facts writes and --facts reads.
    Facts,
    /// A measurements file, named under `measurements` in a map.
    Measurements,
}

fn project(arguments: &Arguments) -> Result<Project, i32> {
    let found = Project::find(arguments.map.as_deref(), arguments.root.as_deref()).map_err(|problem| {
        eprintln!("{problem}");
        2
    })?;
    Ok(Project { facts: arguments.facts.clone(), ..found })
}

fn run(arguments: &Arguments) -> Result<i32, i32> {
    Ok(match &arguments.command {
        Command::Check { paths, format, update_baseline, no_baseline } => cli::check::run(&project(arguments)?, paths, *format, *update_baseline, *no_baseline),
        Command::Complexity { paths, format } => cli::complexity::run(&project(arguments)?, paths, *format),
        Command::Explain { rule, format } => cli::explain::run(rule.as_deref(), *format),
        Command::Init { force } => cli::init::run(arguments.map.as_deref(), arguments.root.as_deref(), *force),
        Command::Show { thing, format } => cli::show::run(&project(arguments)?, thing, *format),
        Command::Serve { port, maps: Some(maps) } => {
            if !maps.is_dir() {
                eprintln!("map: {} is not a folder of maps", maps.display());
                return Err(2);
            }
            let root = arguments.root.clone().unwrap_or_else(|| PathBuf::from("."));
            cli::serve::run(std::path::absolute(maps).unwrap_or_else(|_| maps.clone()), std::path::absolute(&root).unwrap_or(root), arguments.facts.clone(), *port)
        }
        Command::Serve { port, maps: None } => {
            let project = project(arguments)?;
            cli::serve::run(project.map, project.root, project.facts, *port)
        }
        Command::Export { output, html, css } => cli::export::run(&project(arguments)?, output.as_deref(), *html, css.as_deref()),
        Command::Theme { force } => cli::theme::run(&project(arguments)?, *force),
        Command::Facts => cli::facts::run(&project(arguments)?),
        Command::Schema { of } => {
            println!("{}", match of {
                SchemaOf::Map => tomography::schemas::MAP,
                SchemaOf::Result => tomography::schemas::RESULT,
                SchemaOf::Facts => tomography::schemas::FACTS,
                SchemaOf::Measurements => tomography::schemas::MEASUREMENTS,
            }.trim_end());
            0
        }
        Command::RawFacts => {
            let root = arguments.root.clone().unwrap_or_else(|| PathBuf::from("."));
            match tomography::lang::scan(&root) {
                Ok(facts) => {
                    println!("{}", serde_json::to_string(&facts).unwrap_or_default());
                    0
                }
                Err(error) => {
                    eprintln!("scan: {error}");
                    2
                }
            }
        }
    })
}

fn main() -> ExitCode {
    let code = run(&Arguments::parse()).unwrap_or_else(|code| code);
    ExitCode::from(code as u8)
}
