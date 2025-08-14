use notify::{Watcher, RecursiveMode, Result, RecommendedWatcher};
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: agent <comm_dir>");
        return Ok(());
    }
    let comm_dir = &args[1];
    let command_file = Path::new(comm_dir).join("command.txt");
    let result_file = Path::new(comm_dir).join("result.txt");

    // Create the files if they don't exist
    if !command_file.exists() {
        fs::write(&command_file, "").expect("Failed to create command.txt");
    }
    if !result_file.exists() {
        fs::write(&result_file, "").expect("Failed to create result.txt");
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = RecommendedWatcher::new(tx, notify::Config::default())?;

    watcher.watch(command_file.as_ref(), RecursiveMode::NonRecursive)?;

    println!("Agent started, watching for commands in {}", command_file.display());

    for res in rx {
        match res {
            Ok(event) => {
                if event.kind.is_modify() || event.kind.is_create() {
                    println!("Command file changed, executing command.");
                    let command_str = fs::read_to_string(&command_file)
                        .expect("Failed to read command.txt");
                    if !command_str.trim().is_empty() {
                        let output = Command::new("cmd")
                            .args(["/C", &command_str])
                            .output()
                            .expect("Failed to execute command");

                        let result = if output.status.success() {
                            String::from_utf8_lossy(&output.stdout).to_string()
                        } else {
                            String::from_utf8_lossy(&output.stderr).to_string()
                        };

                        fs::write(&result_file, result)
                            .expect("Failed to write to result.txt");

                        // Clear the command file to avoid re-execution
                        fs::write(&command_file, "").expect("Failed to clear command.txt");
                    }
                }
            }
            Err(e) => eprintln!("watch error: {e:?}"),
        }
    }

    Ok(())
}
