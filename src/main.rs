use clap::Parser;
use std::fs;
use crate::sandbox::{Config, Sandbox, MappedFolder, LogonCommand};
use notify::{Watcher, RecursiveMode, RecommendedWatcher};
use tempfile::Builder;
use std::path::PathBuf;

mod sandbox;

#[cfg(windows)]
use wmi::{COMLibrary, Variant, WMIConnection, WMIError};
#[cfg(windows)]
use std::collections::HashMap;

#[cfg(windows)]
const FEATURE_WINDOWS_SANDBOX: &str = "Containers-DisposableClientVM";
#[cfg(windows)]
const FEATURE_QUERY: &str = "SELECT * FROM Win32_OptionalFeature";
#[cfg(windows)]
const ENABLED_STATE: u32 = 1;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser)]
enum Commands {
    /// Creates and starts a new sandbox
    Create {
        /// Path to a JSON configuration file.
        #[arg(short, long)]
        config: Option<String>,

        /// Set vGPU state. [possible values: Enable, Disable, Default]
        #[arg(long)]
        v_gpu: Option<String>,

        /// Set networking state. [possible values: Enable, Disable, Default]
        #[arg(long)]
        networking: Option<String>,

        /// Set memory size in MB.
        #[arg(long)]
        memory_mb: Option<u32>,

        /// Map a folder from host to sandbox. Format: <host_path>:<sandbox_path>:<ro|rw>
        #[arg(long, value_parser = parse_mapped_folder)]
        map_folder: Vec<MappedFolder>,

        /// Command to run on logon.
        #[arg(long)]
        logon_command: Option<String>,

        /// Command to execute in the sandbox.
        #[arg(long)]
        exec: Option<String>,
    },
}

fn parse_mapped_folder(s: &str) -> Result<MappedFolder, String> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return Err("Mapped folder must be in format <host_path>:<sandbox_path>[:<ro|rw>]".to_string());
    }
    let host_folder = parts[0].to_string();
    let sandbox_folder = Some(parts[1].to_string());
    let read_only = if parts.len() == 3 {
        match parts[2] {
            "ro" => Some(true),
            "rw" => Some(false),
            _ => return Err("Read-only flag must be 'ro' or 'rw'".to_string()),
        }
    } else {
        None
    };

    Ok(MappedFolder {
        host_folder,
        sandbox_folder,
        read_only,
    })
}

#[cfg(windows)]
fn check_feature_enabled() -> Result<bool, WMIError> {
    let com_con = COMLibrary::new()?;
    let wmi_con = WMIConnection::new(com_con)?;
    let results: Vec<HashMap<String, Variant>> = wmi_con.raw_query(FEATURE_QUERY)?;

    for os in results {
        if let (Some(Variant::String(name)), Some(Variant::UI4(install_state))) =
            (os.get("Name"), os.get("InstallState"))
        {
            if name == FEATURE_WINDOWS_SANDBOX {
                return Ok(*install_state == ENABLED_STATE);
            }
        }
    }
    Ok(false)
}

#[cfg(not(windows))]
#[allow(dead_code)]
fn check_feature_enabled() -> Result<bool, String> {
    Ok(true)
}

fn main() {
    #[cfg(windows)]
    if !check_feature_enabled().expect("Failed to query Windows Sandbox feature.") {
        println!("Windows Sandbox feature is not enabled. Please enable it in Windows Features.");
        return;
    }

    let cli = Cli::parse();

    match &cli.command {
        Commands::Create {
            config,
            v_gpu,
            networking,
            memory_mb,
            map_folder,
            logon_command,
            exec,
        } => {
            let mut sandbox_config = if let Some(config_path) = config {
                let config_str = fs::read_to_string(config_path).expect("Failed to read config file.");
                serde_json::from_str(&config_str).expect("Failed to parse config file.")
            } else {
                Config::default()
            };

            if let Some(state) = v_gpu {
                sandbox_config.v_gpu = Some(state.clone());
            }
            if let Some(state) = networking {
                sandbox_config.networking = Some(state.clone());
            }
            if let Some(mem) = memory_mb {
                sandbox_config.memory_in_mb = Some(*mem);
            }

            let mut folders_to_map = map_folder.clone();

            if let Some(exec_command) = exec {
                let comm_dir = Builder::new().prefix("rustboxes-").tempdir().expect("Failed to create temp dir");
                let mut agent_path = std::env::current_exe().expect("Failed to get current exe path");
                println!("Current exe path: {:?}", agent_path);
                agent_path.pop();
                println!("Parent dir: {:?}", agent_path);
                agent_path.push("agent");
                println!("Agent path: {:?}", agent_path);
                #[cfg(windows)]
                agent_path.set_extension("exe");

                let comm_dir_path_str = comm_dir.path().to_str().unwrap().to_string();

                folders_to_map.push(MappedFolder {
                    host_folder: comm_dir_path_str.clone(),
                    sandbox_folder: Some("C:\\Users\\WDAGUtilityAccount\\Desktop\\comm".to_string()),
                    read_only: Some(false),
                });
                folders_to_map.push(MappedFolder {
                    host_folder: agent_path.canonicalize().unwrap().to_str().unwrap().to_string(),
                    sandbox_folder: Some("C:\\agent\\agent.exe".to_string()),
                    read_only: Some(true),
                });

                sandbox_config.mapped_folders = Some(folders_to_map);
                sandbox_config.logon_command = Some(LogonCommand {
                    command: "C:\\agent\\agent.exe C:\\Users\\WDAGUtilityAccount\\Desktop\\comm".to_string(),
                });

                let command_file = comm_dir.path().join("command.txt");
                fs::write(command_file, exec_command).expect("Failed to write command");

                let sandbox = Sandbox { config: sandbox_config };
                sandbox.run();

                let result_file = comm_dir.path().join("result.txt");
                let (tx, rx) = std::sync::mpsc::channel();
                let mut watcher = RecommendedWatcher::new(tx, notify::Config::default()).unwrap();
                watcher.watch(&result_file, RecursiveMode::NonRecursive).unwrap();

                println!("Sandbox started, waiting for command result...");

                for res in rx {
                    match res {
                        Ok(event) => {
                            if event.kind.is_modify() || event.kind.is_create() {
                                let result = fs::read_to_string(&result_file).expect("Failed to read result file");
                                if !result.trim().is_empty() {
                                    println!("Result:\n{result}");
                                    break;
                                }
                            }
                        }
                        Err(e) => eprintln!("watch error: {e:?}"),
                    }
                }

            } else {
                 if !map_folder.is_empty() {
                    sandbox_config.mapped_folders = Some(map_folder.clone());
                }
                if let Some(command) = logon_command {
                    sandbox_config.logon_command = Some(LogonCommand { command: command.clone() });
                }
                let sandbox = Sandbox { config: sandbox_config };
                sandbox.run();
                println!("Sandbox started.");
            }
        }
    }
}
