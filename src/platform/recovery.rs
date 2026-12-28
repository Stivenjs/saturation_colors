use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(windows)]
const STARTUP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const STARTUP_VALUE: &str = "SaturationColorsRecovery";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "backend", content = "state", rename_all = "snake_case")]
pub(super) enum DisplayFilterRecovery {
    Amd {
        displays: Vec<AmdDisplayRecovery>,
    },
    Nvidia {
        displays: Vec<NvidiaDisplayRecovery>,
    },
    Gamma {
        device_name: String,
        ramp: Vec<u16>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct AmdDisplayRecovery {
    pub adapter: i32,
    pub display: i32,
    pub saturation: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct NvidiaDisplayRecovery {
    pub index: usize,
    pub level: i32,
}

impl DisplayFilterRecovery {
    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::Amd { .. } => "AMD",
            Self::Nvidia { .. } => "NVIDIA",
            Self::Gamma { .. } => "Gamma",
        }
    }
}

fn recovery_path() -> Result<std::path::PathBuf, String> {
    let directories =
        directories::ProjectDirs::from("com", "Saturation Colors", "Saturation Colors")
            .ok_or_else(|| "no se pudo determinar la carpeta de configuración".to_string())?;
    Ok(directories
        .config_dir()
        .join("display_filter_recovery.json"))
}

pub(super) fn load() -> Result<Option<DisplayFilterRecovery>, String> {
    load_from(&recovery_path()?)
}

fn load_from(path: &Path) -> Result<Option<DisplayFilterRecovery>, String> {
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let recovery: DisplayFilterRecovery =
        serde_json::from_str(&contents).map_err(|error| format!("{}: {error}", path.display()))?;
    match &recovery {
        DisplayFilterRecovery::Amd { displays } if displays.is_empty() => {
            return Err(format!(
                "{}: el respaldo no contiene pantallas",
                path.display()
            ));
        }
        DisplayFilterRecovery::Nvidia { displays } if displays.is_empty() => {
            return Err(format!(
                "{}: el respaldo no contiene pantallas",
                path.display()
            ));
        }
        DisplayFilterRecovery::Gamma {
            device_name, ramp, ..
        } if device_name.is_empty() || ramp.len() != 768 => {
            return Err(format!(
                "{}: los datos gamma guardados son inválidos",
                path.display()
            ));
        }
        _ => {}
    }
    Ok(Some(recovery))
}

pub(super) fn save(recovery: &DisplayFilterRecovery) -> Result<(), String> {
    save_to(&recovery_path()?, recovery)
}

fn save_to(path: &Path, recovery: &DisplayFilterRecovery) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "la ruta de recuperación no tiene carpeta padre".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let temporary_path = path.with_extension(format!("{}.{}.tmp", std::process::id(), timestamp));
    let contents = serde_json::to_vec(recovery).map_err(|error| error.to_string())?;
    let mut temporary = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary_path)
        .map_err(|error| error.to_string())?;
    use std::io::Write;
    if let Err(error) = temporary
        .write_all(&contents)
        .and_then(|()| temporary.sync_all())
    {
        let _ = std::fs::remove_file(&temporary_path);
        return Err(error.to_string());
    }
    drop(temporary);
    if let Err(error) = std::fs::hard_link(&temporary_path, &path) {
        let _ = std::fs::remove_file(&temporary_path);
        return Err(error.to_string());
    }
    std::fs::remove_file(&temporary_path).map_err(|error| error.to_string())?;
    Ok(())
}

pub(super) fn clear() -> Result<(), String> {
    clear_from(&recovery_path()?)?;
    if let Err(error) = remove_startup_recovery() {
        tracing::warn!(%error, "no se pudo quitar el inicio de recuperación");
    }
    Ok(())
}

fn clear_from(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) fn ensure_startup_recovery() -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};

        let executable = std::env::current_exe()
            .map_err(|error| format!("no se pudo obtener el ejecutable: {error}"))?;
        let command = format!("\"{}\" --restore-pending", executable.display());
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(STARTUP_KEY)
            .map_err(|error| format!("no se pudo crear el inicio de recuperación: {error}"))?;
        key.set_value(STARTUP_VALUE, &command)
            .map_err(|error| format!("no se pudo registrar la recuperación al iniciar: {error}"))?;
    }
    Ok(())
}

pub(super) fn remove_startup_recovery() -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::{
            RegKey,
            enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
        };

        let key = match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(STARTUP_KEY, KEY_SET_VALUE)
        {
            Ok(key) => key,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                return Err(format!(
                    "no se pudo abrir el inicio de recuperación: {error}"
                ));
            }
        };
        match key.delete_value(STARTUP_VALUE) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "no se pudo quitar el inicio de recuperación: {error}"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temporary_path() -> PathBuf {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!(
                "saturation-colors-recovery-{}-{timestamp}",
                std::process::id()
            ))
            .join("recovery.json")
    }

    #[test]
    fn recovery_is_persisted_until_cleared() {
        let path = temporary_path();
        let recovery = DisplayFilterRecovery::Nvidia {
            displays: vec![NvidiaDisplayRecovery {
                index: 1,
                level: 62,
            }],
        };

        save_to(&path, &recovery).unwrap();
        assert_eq!(load_from(&path).unwrap(), Some(recovery.clone()));
        assert!(save_to(&path, &recovery).is_err());
        clear_from(&path).unwrap();
        assert_eq!(load_from(&path).unwrap(), None);
        std::fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn invalid_gamma_ramp_is_not_accepted_for_recovery() {
        let path = temporary_path();
        save_to(
            &path,
            &DisplayFilterRecovery::Gamma {
                device_name: "DISPLAY1".to_string(),
                ramp: vec![0; 767],
            },
        )
        .unwrap();

        assert!(load_from(&path).is_err());
        clear_from(&path).unwrap();
        std::fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
