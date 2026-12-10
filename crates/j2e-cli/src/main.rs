use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use j2e_core::erc::{ErcReport, Severity};
use j2e_core::netlist::Netlist;
use j2e_parts::PartResolver;
use j2e_sch_layout::LayoutOptions;

#[derive(Parser, Debug)]
#[command(
    name = "j2e",
    version,
    about = "J2E — AI-Native Electronic Design Automation CLI (.mao)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Parse a .mao file and display its AST summary or JSON representation
    Parse {
        /// Path to the .mao circuit file
        file: PathBuf,
        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Compile netlist and run Electrical Rule Checks (ERC)
    Check {
        /// Path to the .mao circuit file
        file: PathBuf,
        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Compile and inspect the resolved electrical netlist
    Netlist {
        /// Path to the .mao circuit file
        file: PathBuf,
        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Import a KiCad schematic (.kicad_sch) into a .mao file
    ImportKicad {
        /// Path to the input .kicad_sch file
        input: PathBuf,
        /// Optional output .mao file path (prints to stdout if omitted)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optional project name override
        #[arg(long)]
        project: Option<String>,
        /// Existing .mao file to UID-sync against (preserving role, constraints, and # comments)
        #[arg(long)]
        sync: Option<PathBuf>,
    },
    /// Export a .mao circuit file into a KiCad 8/9 schematic (.kicad_sch)
    ExportKicad {
        /// Path to the input .mao file
        input: PathBuf,
        /// Optional output .kicad_sch file path (prints to stdout if omitted)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Synchronize a full companion KiCad 8/9 project (kicad/*.kicad_pro, lib-tables, .kicad_sch)
    Sync {
        /// Path to the input .mao file
        file: PathBuf,
        /// Optional target kicad/ directory override
        #[arg(long)]
        kicad_dir: Option<PathBuf>,
    },
    /// Compute automatic schematic layout and output JSON scene or summary
    Layout {
        /// Path to the input .mao file
        file: PathBuf,
        /// Output full SchematicScene as JSON
        #[arg(long)]
        json: bool,
    },
    /// Render a .mao schematic directly to a standalone SVG diagram
    Render {
        /// Path to the input .mao file
        input: PathBuf,
        /// Optional output .svg file path (prints to stdout if omitted)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Open interactive GPU schematic viewer (j2e-studio on anomalyco/rune)
    View {
        /// Path to the input .mao file
        file: PathBuf,
    },
    /// Render a headless GPU PNG snapshot via j2e-studio (anomalyco/rune --snap)
    Snap {
        /// Path to the input .mao file
        input: PathBuf,
        /// Output PNG file path
        #[arg(short, long)]
        output: PathBuf,
    },
}

fn compile_and_check_with_parts(
    path: &Path,
) -> Result<(Netlist, ErcReport, HashMap<String, j2e_parts::ResolvedPart>), String> {
    let (doc, statements) = j2e_core::parse_mao_file(path).map_err(|e| e.to_string())?;
    let netlist = j2e_core::netlist::compile_netlist(&doc, &statements);
    let resolver = PartResolver::for_mao_path(path);
    let resolved_parts = resolver.resolve_netlist_parts(&netlist);
    let catalog = resolver.build_erc_catalog(&netlist);
    let report = j2e_core::run_erc_with_catalog(&netlist, &catalog);
    Ok((netlist, report, resolved_parts))
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { file, json } => match j2e_core::parse_mao_file(&file) {
            Ok((doc, statements)) => {
                if json {
                    let payload = serde_json::json!({
                        "document": doc,
                        "statements": statements,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload).unwrap());
                } else {
                    println!("Project : {} (.mao v{})", doc.project, doc.mao);
                    if let Some(desc) = &doc.description {
                        println!("Desc    : {desc}");
                    }
                    println!(
                        "Summary : {} rails, {} parts, {} wire statements, {} constraints",
                        doc.rails.len(),
                        doc.parts.len(),
                        statements.len(),
                        doc.constraints.len()
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Check { file, json } => match compile_and_check_with_parts(&file) {
            Ok((netlist, report, _)) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap());
                } else {
                    println!(
                        "ERC Report for '{}' ({} parts, {} resolved nets):",
                        report.project,
                        netlist.parts.len(),
                        netlist.nets.len()
                    );
                    if report.diagnostics.is_empty() {
                        println!("  [PASS] 0 errors, 0 warnings");
                    } else {
                        for diag in &report.diagnostics {
                            let tag = match diag.severity {
                                Severity::Error => "ERROR",
                                Severity::Warning => "WARN ",
                            };
                            println!("  [{tag}] {}: {}", diag.code, diag.message);
                        }
                        let status = if report.passed { "PASS" } else { "FAIL" };
                        println!(
                            "Result: [{status}] {} error(s), {} warning(s)",
                            report.error_count, report.warning_count
                        );
                    }
                }
                if report.passed {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Netlist { file, json } => match j2e_core::check_mao_file(&file) {
            Ok((netlist, _)) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&netlist).unwrap());
                } else {
                    println!(
                        "Resolved Netlist for '{}' ({} nets):",
                        netlist.project,
                        netlist.nets.len()
                    );
                    for (name, net) in &netlist.nets {
                        let rail_tag = if net.is_rail { " [RAIL]" } else { "" };
                        let pins: Vec<String> = net.pins.iter().map(|p| p.to_string()).collect();
                        let attrs_str = if net.attrs.is_empty() {
                            String::new()
                        } else {
                            let pairs: Vec<String> =
                                net.attrs.iter().map(|(k, v)| format!("{k}:{v}")).collect();
                            format!(" {{{}}}", pairs.join(", "))
                        };
                        println!("  {name}{rail_tag}{attrs_str}: {}", pins.join(", "));
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::ImportKicad {
            input,
            output,
            project,
            sync,
        } => {
            let result = if let Some(existing_path) = sync.as_deref() {
                std::fs::read_to_string(existing_path)
                    .map_err(|e| e.to_string())
                    .and_then(|existing_raw| {
                        let (existing_doc, _) =
                            j2e_core::parse_mao_str(&existing_raw).map_err(|e| e.to_string())?;
                        let kicad_content =
                            std::fs::read_to_string(&input).map_err(|e| e.to_string())?;
                        let merged = j2e_kicad::import_kicad_sch_sync(&existing_doc, &kicad_content)
                            .map_err(|e| e.to_string())?;
                        let yaml = j2e_kicad::serialize_mao_preserving_comments(
                            &merged,
                            Some(&existing_raw),
                        )
                        .map_err(|e| e.to_string())?;
                        Ok((merged, yaml))
                    })
            } else {
                j2e_kicad::import_kicad_sch_file(&input, project.as_deref())
                    .and_then(|doc| j2e_kicad::serialize_mao(&doc).map(|yaml| (doc, yaml)))
                    .map_err(|e| e.to_string())
            };
            match result {
                Ok((doc, yaml)) => {
                    let target_out = output.or(sync);
                    if let Some(out_path) = target_out {
                        if let Err(e) = std::fs::write(&out_path, &yaml) {
                            eprintln!("error writing {}: {e}", out_path.display());
                            return ExitCode::FAILURE;
                        }
                        println!(
                            "Imported '{}' ({} parts, {} rails, {} nets) -> {}",
                            doc.project,
                            doc.parts.len(),
                            doc.rails.len(),
                            doc.nets.len(),
                            out_path.display()
                        );
                    } else {
                        print!("{yaml}");
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::ExportKicad { input, output } => match compile_and_check_with_parts(&input) {
            Ok((netlist, report, resolved_parts)) => {
                if !report.passed {
                    eprintln!(
                        "warning: exporting '{}' with {} ERC error(s)",
                        report.project, report.error_count
                    );
                }
                let scene = j2e_sch_layout::layout_schematic_with_options(
                    &netlist,
                    &HashMap::new(),
                    &LayoutOptions {
                        resolved_parts: resolved_parts.clone(),
                        ..LayoutOptions::default()
                    },
                );
                let opts = j2e_kicad::KiCadExportOptions {
                    resolved_parts,
                    scene: Some(scene),
                };
                match j2e_kicad::export_kicad_sch_str_with_options(&netlist, &opts) {
                    Ok(sch) => {
                        if let Some(out_path) = output {
                            if let Err(e) = std::fs::write(&out_path, &sch) {
                                eprintln!("error writing {}: {e}", out_path.display());
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "Exported '{}' ({} parts, {} nets) -> {}",
                                netlist.project,
                                netlist.parts.len(),
                                netlist.nets.len(),
                                out_path.display()
                            );
                        } else {
                            print!("{sch}");
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("error: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Sync { file, kicad_dir } => match compile_and_check_with_parts(&file) {
            Ok((netlist, report, resolved_parts)) => {
                if !report.passed {
                    eprintln!(
                        "warning: syncing '{}' with {} ERC error(s)",
                        report.project, report.error_count
                    );
                }
                let scene = j2e_sch_layout::layout_schematic_with_options(
                    &netlist,
                    &HashMap::new(),
                    &LayoutOptions {
                        resolved_parts: resolved_parts.clone(),
                        ..LayoutOptions::default()
                    },
                );
                let opts = j2e_kicad::KiCadExportOptions {
                    resolved_parts,
                    scene: Some(scene),
                };
                match j2e_kicad::sync_kicad_companion_project(
                    &file,
                    &netlist,
                    &opts,
                    kicad_dir.as_deref(),
                ) {
                    Ok(res) => {
                        println!(
                            "Synced KiCad project '{}' -> {}",
                            netlist.project,
                            res.sch_path.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("error: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Layout { file, json } => match compile_and_check_with_parts(&file) {
            Ok((netlist, _, resolved_parts)) => {
                let scene = j2e_sch_layout::layout_schematic_with_options(
                    &netlist,
                    &HashMap::new(),
                    &LayoutOptions {
                        resolved_parts,
                        ..LayoutOptions::default()
                    },
                );
                if json {
                    println!("{}", serde_json::to_string_pretty(&scene).unwrap());
                } else {
                    println!(
                        "Schematic Layout '{}' ({:.0}x{:.0}): {} symbols, {} wires, {} junctions, {} rail symbols, {} labels",
                        scene.project,
                        scene.width,
                        scene.height,
                        scene.symbols.len(),
                        scene.wires.len(),
                        scene.junctions.len(),
                        scene.rail_symbols.len(),
                        scene.labels.len()
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::Render { input, output } => match compile_and_check_with_parts(&input) {
            Ok((netlist, _, resolved_parts)) => {
                let scene = j2e_sch_layout::layout_schematic_with_options(
                    &netlist,
                    &HashMap::new(),
                    &LayoutOptions {
                        resolved_parts,
                        ..LayoutOptions::default()
                    },
                );
                let svg = j2e_sch_layout::render_svg(&scene);
                if let Some(out_path) = output {
                    if let Err(e) = std::fs::write(&out_path, &svg) {
                        eprintln!("error writing {}: {e}", out_path.display());
                        return ExitCode::FAILURE;
                    }
                    println!(
                        "Rendered '{}' ({:.0}x{:.0}) -> {}",
                        scene.project,
                        scene.width,
                        scene.height,
                        out_path.display()
                    );
                } else {
                    print!("{svg}");
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Commands::View { file } => {
            let status = std::process::Command::new("j2e-studio")
                .env("J2E_FILE", &file)
                .status()
                .or_else(|_| {
                    std::process::Command::new("cargo")
                        .args(["run", "-q", "-p", "j2e-studio", "--"])
                        .env("J2E_FILE", &file)
                        .status()
                });
            match status {
                Ok(s) if s.success() => ExitCode::SUCCESS,
                Ok(_) => ExitCode::FAILURE,
                Err(e) => {
                    eprintln!("error launching j2e-studio: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Snap { input, output } => {
            let out_str = output.to_string_lossy().to_string();
            let status = std::process::Command::new("j2e-studio")
                .env("J2E_FILE", &input)
                .args(["--snap", &out_str])
                .status()
                .or_else(|_| {
                    std::process::Command::new("cargo")
                        .args(["run", "-q", "-p", "j2e-studio", "--", "--snap", &out_str])
                        .env("J2E_FILE", &input)
                        .status()
                });
            match status {
                Ok(s) if s.success() => {
                    println!("Rendered headless GPU PNG -> {}", output.display());
                    ExitCode::SUCCESS
                }
                Ok(_) => ExitCode::FAILURE,
                Err(e) => {
                    eprintln!("error running j2e-studio --snap: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
