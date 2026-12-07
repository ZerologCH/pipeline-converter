use clap::{Parser, Subcommand};
use pipeline_core::{
    build_dag_mermaid, build_sarif_report, build_validate_sarif_report, convert_pipeline,
    detect_platform, engine_metadata, validate_pipeline, ConvertOptions, ConvertRequest, Platform,
    ENGINE_VERSION,
};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "zl-pipeline-convert",
    version = ENGINE_VERSION,
    about = "ZeroLog offline CI/CD Pipeline Converter (GitHub Actions, GitLab CI, Forgejo Actions, Woodpecker CI, Jenkins Declarative, Gitea Actions, Drone CI, Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI, Tekton Pipelines, Argo Workflows)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Convert a CI/CD pipeline between supported platforms (12 platforms / 132 directions)
    Convert {
        /// Source platform (github-actions, gitlab-ci, forgejo-actions, woodpecker-ci, jenkins-declarative, gitea-actions, drone-ci, azure-pipelines, bitbucket-pipelines, circleci, tekton, argo-workflows)
        #[arg(long)]
        from: String,

        /// Target platform (github-actions, gitlab-ci, forgejo-actions, woodpecker-ci, jenkins-declarative, gitea-actions, drone-ci, azure-pipelines, bitbucket-pipelines, circleci, tekton, argo-workflows)
        #[arg(long)]
        to: String,

        /// Path to input pipeline file (use '-' to read from stdin)
        #[arg(short, long)]
        input: String,

        /// Optional path to write converted pipeline output
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Optional path to write Markdown migration report
        #[arg(long)]
        report: Option<PathBuf>,

        /// Optional path to write zero-value .env.example secret setup template
        #[arg(long)]
        env_example: Option<PathBuf>,

        /// Optional path to write target-platform secret setup CLI script (zero secret values)
        #[arg(long)]
        secret_script: Option<PathBuf>,

        /// Optional path to write deterministic zero-secret OASIS SARIF 2.1.0 security & migration audit JSON
        #[arg(long)]
        sarif: Option<PathBuf>,

        /// Optional path to write deterministic Mermaid Execution DAG (.mmd)
        #[arg(long)]
        mermaid: Option<PathBuf>,

        /// Report language: en or de (default: en)
        #[arg(long, default_value = "en")]
        lang: String,

        /// Emit full ConvertResponse JSON to stdout
        #[arg(long)]
        json: bool,

        /// Enforce strict supply-chain pinning (mutable tags / unpinned images become blockers)
        #[arg(long)]
        strict_pins: bool,

        /// Disable inline annotation comments in output
        #[arg(long)]
        no_annotate: bool,

        /// Default runner label for Actions targets (default: ubuntu-latest)
        #[arg(long)]
        default_runner: Option<String>,

        /// Default container image for container-native targets (default: ubuntu:24.04)
        #[arg(long)]
        default_image: Option<String>,
    },

    /// Validate a CI/CD pipeline for syntax safety, secret literals, and supply-chain pins
    Validate {
        /// Platform (github-actions, gitlab-ci, forgejo-actions, woodpecker-ci, jenkins-declarative, gitea-actions, drone-ci, azure-pipelines, bitbucket-pipelines, circleci, tekton, argo-workflows)
        #[arg(short, long)]
        platform: String,

        /// Path to input pipeline file (use '-' to read from stdin)
        #[arg(short, long)]
        input: String,

        /// Optional path to write deterministic zero-secret OASIS SARIF 2.1.0 security audit JSON
        #[arg(long)]
        sarif: Option<PathBuf>,

        /// Report language for SARIF output: en or de (default: en)
        #[arg(long, default_value = "en")]
        lang: String,

        /// Enforce strict supply-chain pinning
        #[arg(long)]
        strict_pins: bool,

        /// Emit full JSON validation result
        #[arg(long)]
        json: bool,
    },

    /// Auto-detect the CI/CD platform of a pipeline file locally (12 platforms)
    Detect {
        /// Path to input pipeline file (use '-' to read from stdin)
        #[arg(short, long)]
        input: String,

        /// Emit DetectPlatformResponse JSON
        #[arg(long)]
        json: bool,
    },

    /// Display supported platforms (12 platforms / 132 bidirectional directions)
    Matrix {
        /// Emit EngineMetadata JSON
        #[arg(long)]
        json: bool,
    },
}

fn read_input(path: &str) -> io::Result<(String, Option<String>)> {
    if path == "-" {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        Ok((buf, None))
    } else {
        let content = fs::read_to_string(path)?;
        let fname = Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string());
        Ok((content, fname))
    }
}

fn write_output_file(path: &Path, content: &str, label: &str) -> Result<(), ExitCode> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    if let Err(e) = fs::write(path, content) {
        eprintln!("Error writing {} '{}': {}", label, path.display(), e);
        return Err(ExitCode::from(2));
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Convert {
            from,
            to,
            input,
            output,
            report,
            env_example,
            secret_script,
            sarif,
            mermaid,
            lang,
            json,
            strict_pins,
            no_annotate,
            default_runner,
            default_image,
        } => {
            let (input_yaml, filename) = match read_input(&input) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("Error reading input '{}': {}", input, e);
                    return ExitCode::from(2);
                }
            };

            let source_uri_hint = if input == "-" {
                None
            } else {
                Some(input.as_str())
            };

            let req = ConvertRequest {
                source_platform: from,
                target_platform: to,
                input_yaml,
                filename,
                options: ConvertOptions {
                    strict_supply_chain_pins: strict_pins,
                    annotate_yaml: !no_annotate,
                    default_runner,
                    default_image,
                },
            };

            let resp = convert_pipeline(req);

            if let Some(ref out_path) = output {
                if resp.ok {
                    if let Err(code) = write_output_file(out_path, &resp.output_yaml, "output") {
                        return code;
                    }
                }
            }

            if let Some(ref rep_path) = report {
                let md = if lang.eq_ignore_ascii_case("de") {
                    &resp.report_markdown_de
                } else {
                    &resp.report_markdown_en
                };
                if let Err(code) = write_output_file(rep_path, md, "report") {
                    return code;
                }
            }

            if let Some(ref env_path) = env_example {
                if let Err(code) =
                    write_output_file(env_path, &resp.secret_checklist.env_example, "env example")
                {
                    return code;
                }
            }

            if let Some(ref script_path) = secret_script {
                if let Err(code) = write_output_file(
                    script_path,
                    &resp.secret_checklist.setup_script,
                    "secret setup script",
                ) {
                    return code;
                }
            }

            if let Some(ref sarif_path) = sarif {
                let sarif_json = build_sarif_report(&resp, &lang, source_uri_hint);
                if let Err(code) = write_output_file(sarif_path, &sarif_json, "SARIF report") {
                    return code;
                }
            }

            if let Some(ref mermaid_path) = mermaid {
                let mmd = build_dag_mermaid(
                    &resp.dag_preview,
                    &resp.source_platform,
                    &resp.target_platform,
                );
                if let Err(code) = write_output_file(mermaid_path, &mmd, "Mermaid DAG") {
                    return code;
                }
            }

            if json {
                match serde_json::to_string_pretty(&resp) {
                    Ok(s) => println!("{}", s),
                    Err(e) => {
                        eprintln!("Serialization error: {}", e);
                        return ExitCode::from(2);
                    }
                }
            } else if !resp.ok {
                eprintln!(
                    "Conversion failed: {}",
                    resp.error.as_deref().unwrap_or("unknown error")
                );
                return ExitCode::from(1);
            } else if output.is_none() {
                print!("{}", resp.output_yaml);
            } else {
                eprintln!(
                    "Converted {} -> {} ({}) | readiness={} | jobs={} | steps={} | waves={} | refs={} | secrets_setup={} | diagnostics={}",
                    resp.source_platform,
                    resp.target_platform,
                    output.as_ref().unwrap().display(),
                    resp.readiness.as_str(),
                    resp.summary.jobs_total,
                    resp.summary.steps_total,
                    resp.dag_preview.total_waves,
                    resp.supply_chain_refs.len(),
                    resp.secret_checklist.total_secrets,
                    resp.diagnostics.len()
                );
            }

            if resp.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }

        Commands::Validate {
            platform,
            input,
            sarif,
            lang,
            strict_pins,
            json,
        } => {
            let (input_yaml, filename) = match read_input(&input) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("Error reading input '{}': {}", input, e);
                    return ExitCode::from(2);
                }
            };

            let source_uri_hint = if input == "-" {
                None
            } else {
                Some(input.as_str())
            };

            let res = validate_pipeline(&platform, &input_yaml, filename.as_deref(), strict_pins);

            if let Some(ref sarif_path) = sarif {
                let sarif_json = build_validate_sarif_report(&res, &lang, source_uri_hint);
                if let Err(code) = write_output_file(sarif_path, &sarif_json, "SARIF report") {
                    return code;
                }
            }

            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!(
                    "Platform: {} | ok={} | jobs={} | steps={} | secrets_ref={} | secret_literals={} | supply_chain_refs={} | diagnostics={}",
                    res.platform,
                    res.ok,
                    res.jobs_total,
                    res.steps_total,
                    res.secrets_referenced,
                    res.secret_literals_detected,
                    res.supply_chain_refs.len(),
                    res.diagnostics.len()
                );
                if let Some(ref err) = res.error {
                    eprintln!("Error: {}", err);
                }
                for d in &res.diagnostics {
                    println!(
                        "  [{}] {:?} {} (line {:?}): {}",
                        d.code, d.severity, d.source_path, d.source_line, d.message_en
                    );
                }
            }

            if res.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }

        Commands::Detect { input, json } => {
            let content = match read_input(&input) {
                Ok((c, _)) => c,
                Err(e) => {
                    eprintln!("Error reading input '{}': {}", input, e);
                    return ExitCode::from(2);
                }
            };
            let hint = if input == "-" {
                None
            } else {
                Some(input.as_str())
            };
            let res = detect_platform(&content, hint);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".to_string())
                );
            } else if res.detected {
                println!(
                    "Platform: {} | confidence={} | {}",
                    res.platform.as_deref().unwrap_or("unknown"),
                    res.confidence,
                    res.reason_en
                );
            } else {
                println!("Detected: false | confidence=none | {}", res.reason_en);
            }
            if res.detected {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }

        Commands::Matrix { json } => {
            let meta = engine_metadata();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&meta).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!(
                    "ZeroLog Pipeline Converter v{} ({}) - {} platforms / {} bidirectional directions",
                    meta.engine_version,
                    meta.ir_schema_version,
                    meta.platforms.len(),
                    meta.directions_count
                );
                println!("\nPlatforms:");
                for p in &meta.platforms {
                    println!(
                        "  - {:<20} | {:<22} | {:<6} | default: {:<34} | linter: {}",
                        p.id, p.name, p.status, p.default_filename, p.native_linter
                    );
                }
                println!("\nSupported Directions ({}):", meta.directions_count);
                for src in Platform::ALL {
                    for dst in Platform::ALL {
                        if src != dst {
                            println!("  {} -> {}", src.id(), dst.id());
                        }
                    }
                }
            }
            ExitCode::SUCCESS
        }
    }
}
