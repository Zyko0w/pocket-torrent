//! Démarrage avec Windows (clé « Run » de l'utilisateur), caché dans la zone de notification.

pub(super) use imp::refresh;
pub use imp::{set_start_with_windows, start_with_windows_enabled};

#[cfg(windows)]
mod imp {
    use anyhow::Context;
    use winreg::enums::{KEY_READ, KEY_SET_VALUE};

    use super::super::registry::{hkcu, is_ours, our_command};
    use super::super::{HIDDEN_ARG, current_exe};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "Pocket Torrent";

    pub fn start_with_windows_enabled() -> bool {
        let Ok(exe) = current_exe() else { return false };
        hkcu()
            .open_subkey_with_flags(RUN_KEY, KEY_READ)
            .and_then(|key| key.get_value::<String, _>(RUN_VALUE))
            .is_ok_and(|value| value == our_command(&exe, HIDDEN_ARG))
    }

    pub fn set_start_with_windows(enabled: bool) -> anyhow::Result<()> {
        let (key, _) = hkcu().create_subkey(RUN_KEY).context("clé de démarrage inaccessible")?;
        if enabled {
            key.set_value(RUN_VALUE, &our_command(&current_exe()?, HIDDEN_ARG))
                .context("impossible d'activer le démarrage avec Windows")?;
        } else if key.get_value::<String, _>(RUN_VALUE).is_ok() {
            key.delete_value(RUN_VALUE).context("impossible de désactiver le démarrage avec Windows")?;
        }
        Ok(())
    }

    /// Démarrage activé par une version installée ailleurs : remis sur l'exe actuel.
    pub fn refresh() -> anyhow::Result<()> {
        let exe = current_exe()?;
        if let Ok(run) = hkcu().open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE) {
            let value = |name: &str| run.get_value::<String, _>(name).ok().filter(|c| is_ours(c, &exe));
            let enabled = value(RUN_VALUE).is_some();
            let wanted = our_command(&exe, HIDDEN_ARG);
            if enabled && value(RUN_VALUE).as_deref() != Some(wanted.as_str()) {
                run.set_value(RUN_VALUE, &wanted)?;
                tracing::info!("démarrage avec Windows remis sur {}", exe.display());
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn start_with_windows_enabled() -> bool {
        false
    }

    pub fn set_start_with_windows(_enabled: bool) -> anyhow::Result<()> {
        anyhow::bail!("disponible seulement sous Windows")
    }

    pub fn refresh() -> anyhow::Result<()> {
        Ok(())
    }
}
