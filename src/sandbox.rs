use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use tempfile::NamedTempFile;
use xml::writer::{EmitterConfig, XmlEvent};

const WINDOWS_SANDBOX_CONFIG_FILE_SUFFIX: &str = ".wsb";
const CMD: &str = "cmd";
const FLAG_CMD: &str = "/C";
const START_CMD: &str = "start";

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
pub struct MappedFolder {
    #[serde(rename = "HostFolder")]
    pub host_folder: String,
    #[serde(rename = "SandboxFolder")]
    pub sandbox_folder: Option<String>,
    #[serde(rename = "ReadOnly")]
    pub read_only: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
pub struct LogonCommand {
    #[serde(rename = "Command")]
    pub command: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Config {
    #[serde(rename = "VGpu")]
    pub v_gpu: Option<String>,
    pub networking: Option<String>,
    pub mapped_folders: Option<Vec<MappedFolder>>,
    pub logon_command: Option<LogonCommand>,
    pub audio_input: Option<String>,
    pub video_input: Option<String>,
    pub protected_client: Option<String>,
    pub printer_redirection: Option<String>,
    pub clipboard_redirection: Option<String>,
    pub memory_in_mb: Option<u32>,
}

pub struct Sandbox {
    pub config: Config,
}

impl Sandbox {
    #[allow(clippy::zombie_processes)]
    pub fn run(&self) {
        let config_file_content = generate_config_file(&self.config);

        let temp_file = NamedTempFile::new().expect("Failed to create temporary file.");

        let mut config_file_path = PathBuf::from(temp_file.path());
        config_file_path.set_extension(WINDOWS_SANDBOX_CONFIG_FILE_SUFFIX);

        let final_path_str = config_file_path.to_str().unwrap().to_string();

        File::create(&final_path_str)
            .and_then(|mut file| file.write_all(config_file_content.as_bytes()))
            .expect("Failed to write to config file");

        Command::new(CMD)
            .args([FLAG_CMD, START_CMD, &final_path_str])
            .spawn()
            .expect("Failed to start sandbox");
    }
}

fn generate_config_file(config: &Config) -> String {
    let mut buffer = Vec::new();
    let mut writer = EmitterConfig::new().perform_indent(true).create_writer(&mut buffer);

    writer.write(XmlEvent::start_element("Configuration")).unwrap();

    if let Some(v_gpu) = &config.v_gpu {
        writer.write(XmlEvent::start_element("VGpu")).unwrap();
        writer.write(XmlEvent::characters(v_gpu)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(networking) = &config.networking {
        writer.write(XmlEvent::start_element("Networking")).unwrap();
        writer.write(XmlEvent::characters(networking)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(audio_input) = &config.audio_input {
        writer.write(XmlEvent::start_element("AudioInput")).unwrap();
        writer.write(XmlEvent::characters(audio_input)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(video_input) = &config.video_input {
        writer.write(XmlEvent::start_element("VideoInput")).unwrap();
        writer.write(XmlEvent::characters(video_input)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(protected_client) = &config.protected_client {
        writer.write(XmlEvent::start_element("ProtectedClient")).unwrap();
        writer.write(XmlEvent::characters(protected_client)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(printer_redirection) = &config.printer_redirection {
        writer.write(XmlEvent::start_element("PrinterRedirection")).unwrap();
        writer.write(XmlEvent::characters(printer_redirection)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(clipboard_redirection) = &config.clipboard_redirection {
        writer.write(XmlEvent::start_element("ClipboardRedirection")).unwrap();
        writer.write(XmlEvent::characters(clipboard_redirection)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(memory_in_mb) = &config.memory_in_mb {
        writer.write(XmlEvent::start_element("MemoryInMB")).unwrap();
        writer.write(XmlEvent::characters(&memory_in_mb.to_string())).unwrap();
        writer.write(XmlEvent::end_element()).unwrap();
    }

    if let Some(mapped_folders) = &config.mapped_folders {
        writer.write(XmlEvent::start_element("MappedFolders")).unwrap();
        for folder in mapped_folders {
            writer.write(XmlEvent::start_element("MappedFolder")).unwrap();

            writer.write(XmlEvent::start_element("HostFolder")).unwrap();
            writer.write(XmlEvent::characters(&folder.host_folder)).unwrap();
            writer.write(XmlEvent::end_element()).unwrap();

            if let Some(sandbox_folder) = &folder.sandbox_folder {
                writer.write(XmlEvent::start_element("SandboxFolder")).unwrap();
                writer.write(XmlEvent::characters(sandbox_folder)).unwrap();
                writer.write(XmlEvent::end_element()).unwrap();
            }

            if let Some(read_only) = folder.read_only {
                writer.write(XmlEvent::start_element("ReadOnly")).unwrap();
                writer.write(XmlEvent::characters(&read_only.to_string())).unwrap();
                writer.write(XmlEvent::end_element()).unwrap();
            }

            writer.write(XmlEvent::end_element()).unwrap(); // MappedFolder
        }
        writer.write(XmlEvent::end_element()).unwrap(); // MappedFolders
    }

    if let Some(logon_command) = &config.logon_command {
        writer.write(XmlEvent::start_element("LogonCommand")).unwrap();
        writer.write(XmlEvent::start_element("Command")).unwrap();
        writer.write(XmlEvent::characters(&logon_command.command)).unwrap();
        writer.write(XmlEvent::end_element()).unwrap(); // Command
        writer.write(XmlEvent::end_element()).unwrap(); // LogonCommand
    }

    writer.write(XmlEvent::end_element()).unwrap(); // Configuration

    String::from_utf8(buffer).unwrap()
}
