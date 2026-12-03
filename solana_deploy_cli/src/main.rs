use clap::{Arg, Command as ClapCommand};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let matches = ClapCommand::new("Solana Deploy CLI")
        .version("0.1")
        .author("Rayane Farkh")
        .about("Simple CLI to deploy Solana smart contracts easily")
        .arg(
            Arg::new("path")
                .short('p')
                .long("path")
                .value_name("DIR")
                .help("Path to the Anchor workspace directory")
                .required(true),
        )
        .arg(
            Arg::new("network")
                .short('n')
                .long("network")
                .value_name("NETWORK")
                .help("Cluster: devnet, testnet, mainnet, mainnet-beta, localhost, or localnet")
                .default_value("devnet"),
        )
        .get_matches();

    let path = matches
        .get_one::<String>("path")
        .map(PathBuf::from)
        .expect("Path is required");
    let network = matches
        .get_one::<String>("network")
        .expect("Network has a default");

    if let Err(err) = execute(&path, network, &mut SystemRunner) {
        eprintln!("❌ {err}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

trait CommandRunner {
    fn run(
        &mut self,
        program: &str,
        args: &[String],
        current_dir: Option<&Path>,
    ) -> Result<bool, String>;
}

struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn run(
        &mut self,
        program: &str,
        args: &[String],
        current_dir: Option<&Path>,
    ) -> Result<bool, String> {
        let mut command = Command::new(program);
        command.args(args);
        if let Some(dir) = current_dir {
            command.current_dir(dir);
        }
        let status = command
            .status()
            .map_err(|err| format!("Failed to run {program}: {err}"))?;
        Ok(status.success())
    }
}

fn execute(workspace: &Path, network: &str, runner: &mut impl CommandRunner) -> Result<(), String> {
    let url = rpc_url_for_network(network)?;
    if !workspace.is_dir() {
        return Err(format!(
            "{} is not a directory. --path must be an Anchor workspace.",
            workspace.display()
        ));
    }
    if !workspace.join("Anchor.toml").is_file() {
        return Err(format!(
            "Anchor.toml not found in {}. --path must be an Anchor workspace.",
            workspace.display()
        ));
    }

    println!("🚀 Building smart contract...");
    let build_args = vec!["build".to_string()];
    let built = runner.run("anchor", &build_args, Some(workspace))?;
    if !built {
        return Err("anchor build failed".to_string());
    }
    println!("✅ Build complete!");

    let so_path = resolve_program_artifact(workspace)?;
    println!("🚀 Deploying {}...", so_path.display());
    let deploy_args = vec![
        "program".to_string(),
        "deploy".to_string(),
        so_path.display().to_string(),
        "--url".to_string(),
        url.to_string(),
    ];
    let deployed = runner.run("solana", &deploy_args, None)?;
    if !deployed {
        return Err("solana program deploy failed".to_string());
    }
    println!("🎉 Deployment successful!");
    Ok(())
}

fn rpc_url_for_network(network: &str) -> Result<&'static str, String> {
    match network.trim().to_ascii_lowercase().as_str() {
        "devnet" => Ok("https://api.devnet.solana.com"),
        "testnet" => Ok("https://api.testnet.solana.com"),
        "mainnet" | "mainnet-beta" => Ok("https://api.mainnet-beta.solana.com"),
        "localhost" | "localnet" => Ok("http://127.0.0.1:8899"),
        other => Err(format!(
            "Unknown network '{other}'. Expected one of: devnet, testnet, mainnet, mainnet-beta, localhost, localnet."
        )),
    }
}

fn normalize_program_name(name: &str) -> String {
    name.replace('-', "_")
}

/// Program names from `[programs]` / `[programs.<cluster>]` tables.
/// Hyphens are normalized to underscores so they match Anchor `.so` filenames.
fn program_names(anchor_toml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_programs = false;
    for raw_line in anchor_toml.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            in_programs = section == "programs" || section.starts_with("programs.");
            continue;
        }
        if !in_programs {
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"').trim();
        if key.is_empty() {
            continue;
        }
        let normalized = normalize_program_name(key);
        if !names.contains(&normalized) {
            names.push(normalized);
        }
    }
    names
}

fn list_so_files(deploy_dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !deploy_dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(deploy_dir)
        .map_err(|err| format!("Cannot read {}: {err}", deploy_dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| format!("Cannot read {}: {err}", deploy_dir.display()))?;
        let path = entry.path();
        let is_so = path.is_file() && path.extension().is_some_and(|ext| ext == "so");
        if is_so {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("?")
        .to_string()
}

fn resolve_program_artifact(workspace: &Path) -> Result<PathBuf, String> {
    let anchor_path = workspace.join("Anchor.toml");
    let text = fs::read_to_string(&anchor_path)
        .map_err(|err| format!("Cannot read {}: {err}", anchor_path.display()))?;
    let names = program_names(&text);
    let deploy_dir = workspace.join("target").join("deploy");
    let so_files = list_so_files(&deploy_dir)?;
    if so_files.is_empty() {
        return Err(format!("No program .so found in {}.", deploy_dir.display()));
    }

    if !names.is_empty() {
        let matches: Vec<PathBuf> = so_files
            .iter()
            .filter(|path| {
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| {
                        names
                            .iter()
                            .any(|name| name == &normalize_program_name(stem))
                    })
            })
            .cloned()
            .collect();
        if matches.len() == 1 {
            return Ok(matches.into_iter().next().expect("length checked"));
        }
        if matches.is_empty() {
            let found = so_files
                .iter()
                .map(|path| file_label(path))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "No .so in {} matches the programs in Anchor.toml ({}). Found: {found}.",
                deploy_dir.display(),
                names.join(", ")
            ));
        }
        let found = matches
            .iter()
            .map(|path| file_label(path))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "Multiple program artifacts match Anchor.toml: {found}."
        ));
    }

    if so_files.len() == 1 {
        return Ok(so_files.into_iter().next().expect("length checked"));
    }
    let found = so_files
        .iter()
        .map(|path| file_label(path))
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "Anchor.toml has no [programs.*] entries and {} contains multiple .so files: {found}.",
        deploy_dir.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct RecordedCall {
        program: String,
        args: Vec<String>,
        current_dir: Option<PathBuf>,
    }

    struct ScriptedRunner {
        results: VecDeque<Result<bool, String>>,
        calls: Vec<RecordedCall>,
    }

    impl ScriptedRunner {
        fn returning(results: Vec<Result<bool, String>>) -> Self {
            Self {
                results: VecDeque::from(results),
                calls: Vec::new(),
            }
        }
    }

    impl CommandRunner for ScriptedRunner {
        fn run(
            &mut self,
            program: &str,
            args: &[String],
            current_dir: Option<&Path>,
        ) -> Result<bool, String> {
            self.calls.push(RecordedCall {
                program: program.to_string(),
                args: args.to_vec(),
                current_dir: current_dir.map(Path::to_path_buf),
            });
            self.results
                .pop_front()
                .unwrap_or_else(|| Err(format!("unexpected command: {program}")))
        }
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("solana_deploy_cli_test_{}_{n}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_workspace(anchor_toml: &str, so_names: &[&str]) -> TempDir {
        let dir = TempDir::new();
        fs::write(dir.0.join("Anchor.toml"), anchor_toml).unwrap();
        let deploy = dir.0.join("target").join("deploy");
        fs::create_dir_all(&deploy).unwrap();
        for name in so_names {
            fs::write(deploy.join(format!("{name}.so")), b"").unwrap();
        }
        dir
    }

    #[test]
    fn maps_known_clusters_and_rejects_unknown_networks() {
        assert_eq!(
            rpc_url_for_network("devnet").unwrap(),
            "https://api.devnet.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("  DeVNeT ").unwrap(),
            "https://api.devnet.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("testnet").unwrap(),
            "https://api.testnet.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("mainnet").unwrap(),
            "https://api.mainnet-beta.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("mainnet-beta").unwrap(),
            "https://api.mainnet-beta.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("MAINNET").unwrap(),
            "https://api.mainnet-beta.solana.com"
        );
        assert_eq!(
            rpc_url_for_network("localhost").unwrap(),
            "http://127.0.0.1:8899"
        );
        assert_eq!(
            rpc_url_for_network("localnet").unwrap(),
            "http://127.0.0.1:8899"
        );

        let err = rpc_url_for_network("mainnet.solana.com").unwrap_err();
        assert!(err.contains("Unknown network"));
        assert!(
            execute(
                &PathBuf::from("/nope"),
                "preview",
                &mut ScriptedRunner::returning(vec![])
            )
            .is_err()
        );
    }

    #[test]
    fn unknown_network_does_not_run_anchor_or_solana() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let mut runner = ScriptedRunner::returning(vec![]);
        let err = execute(&workspace.0, "forknet", &mut runner).unwrap_err();
        assert!(err.contains("Unknown network 'forknet'"));
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn missing_anchor_toml_fails_before_any_command() {
        let dir = TempDir::new();
        let mut runner = ScriptedRunner::returning(vec![]);
        let err = execute(&dir.0, "devnet", &mut runner).unwrap_err();
        assert!(err.contains("Anchor.toml"));
        assert!(runner.calls.is_empty());
    }

    #[test]
    fn resolves_so_from_anchor_program_name_not_directory_name() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let artifact = resolve_program_artifact(&workspace.0).unwrap();
        assert_eq!(artifact.file_name().unwrap(), "escrow.so");
        assert_ne!(
            workspace.0.file_name().unwrap(),
            artifact.file_stem().unwrap()
        );
    }

    #[test]
    fn matches_hyphenated_anchor_name_to_underscore_so() {
        let workspace = write_workspace(
            "[programs.localnet]\nmy-program = \"11111111111111111111111111111111\"\n",
            &["my_program"],
        );
        let artifact = resolve_program_artifact(&workspace.0).unwrap();
        assert_eq!(artifact.file_name().unwrap(), "my_program.so");
    }

    #[test]
    fn missing_so_is_an_error() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &[],
        );
        let err = resolve_program_artifact(&workspace.0).unwrap_err();
        assert!(err.contains("No program .so found"));
    }

    #[test]
    fn so_that_does_not_match_anchor_toml_is_an_error() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["other_program"],
        );
        let err = resolve_program_artifact(&workspace.0).unwrap_err();
        assert!(err.contains("No .so"));
        assert!(err.contains("other_program.so"));
    }

    #[test]
    fn multiple_matching_programs_are_rejected() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"111\"\ntoken_pool = \"222\"\n",
            &["escrow", "token_pool"],
        );
        let err = resolve_program_artifact(&workspace.0).unwrap_err();
        assert!(err.contains("Multiple program artifacts"));
    }

    #[test]
    fn anchor_build_failure_returns_error_and_skips_deploy() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let mut runner = ScriptedRunner::returning(vec![Ok(false)]);
        let err = execute(&workspace.0, "devnet", &mut runner).unwrap_err();
        assert_eq!(err, "anchor build failed");
        assert_eq!(runner.calls.len(), 1);
        assert_eq!(runner.calls[0].program, "anchor");
        assert_eq!(runner.calls[0].args, vec!["build".to_string()]);
        assert_eq!(
            runner.calls[0].current_dir.as_deref(),
            Some(workspace.0.as_path())
        );
    }

    #[test]
    fn missing_artifact_after_build_does_not_deploy() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &[],
        );
        let mut runner = ScriptedRunner::returning(vec![Ok(true)]);
        let err = execute(&workspace.0, "mainnet", &mut runner).unwrap_err();
        assert!(err.contains("No program .so found"));
        assert_eq!(runner.calls.len(), 1);
        assert_eq!(runner.calls[0].program, "anchor");
    }

    #[test]
    fn deploy_failure_returns_error() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let mut runner = ScriptedRunner::returning(vec![Ok(true), Ok(false)]);
        let err = execute(&workspace.0, "devnet", &mut runner).unwrap_err();
        assert_eq!(err, "solana program deploy failed");
        assert_eq!(runner.calls.len(), 2);
        assert_eq!(runner.calls[1].program, "solana");
    }

    #[test]
    fn deploy_passes_url_and_resolved_so_without_changing_solana_config() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let mut runner = ScriptedRunner::returning(vec![Ok(true), Ok(true)]);
        execute(&workspace.0, "mainnet", &mut runner).unwrap();

        assert_eq!(runner.calls.len(), 2);
        assert_eq!(runner.calls[0].program, "anchor");
        assert!(runner.calls.iter().all(|call| call.program != "solana"
            || !call.args.iter().any(|arg| arg == "config" || arg == "set")));

        let deploy = &runner.calls[1];
        assert_eq!(deploy.program, "solana");
        assert_eq!(deploy.current_dir, None);
        assert_eq!(deploy.args[0], "program");
        assert_eq!(deploy.args[1], "deploy");
        assert!(deploy.args[2].ends_with("/escrow.so"));
        let workspace_name = workspace.0.file_name().unwrap().to_string_lossy();
        assert!(!deploy.args[2].ends_with(&format!("/{workspace_name}.so")));
        assert_eq!(
            deploy.args[3..],
            [
                "--url".to_string(),
                "https://api.mainnet-beta.solana.com".to_string()
            ]
        );
    }

    #[test]
    fn command_spawn_errors_propagate() {
        let workspace = write_workspace(
            "[programs.devnet]\nescrow = \"11111111111111111111111111111111\"\n",
            &["escrow"],
        );
        let mut runner =
            ScriptedRunner::returning(vec![Err("Failed to run anchor: not found".to_string())]);
        let err = execute(&workspace.0, "devnet", &mut runner).unwrap_err();
        assert!(err.contains("Failed to run anchor"));
        assert_eq!(runner.calls.len(), 1);
    }
}
