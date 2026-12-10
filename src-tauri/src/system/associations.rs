//! Liens magnet et fichiers .torrent ouverts par Pocket Torrent : association, retrait (avec
//! retour au programme d'avant) et réparation après une mise à jour.

pub(super) use imp::refresh;
pub use imp::{link_handler_enabled, set_link_handler};

/// Type de fichier (« ProgID ») des .torrent ouverts par Pocket Torrent.
#[cfg_attr(not(windows), allow(dead_code))]
const TORRENT_PROG_ID: &str = "PocketTorrent.Torrent";
/// Celui des versions « Torrent Cloud » (effacé depuis) : l'extension qui y pointe encore est libre.
const OLD_TORRENT_PROG_ID: &str = "TorrentCloud.Torrent";

/// Associations trouvées au démarrage, quand l'option « liens magnet et fichiers .torrent » est
/// active (commande magnet à nous).
#[cfg_attr(not(windows), allow(dead_code))]
struct RegistrationState {
    /// Commande magnet sur l'exe actuel (pas un ancien dossier d'installation).
    magnet_ok: bool,
    /// Nom, icône et déclaration dans « Applications par défaut ».
    caps_ok: bool,
    /// Commande d'ouverture du type de fichier sur l'exe actuel.
    prog_id_ok: bool,
    /// Programme choisi pour l'extension `.torrent`.
    torrent_ext: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Repairs {
    magnet: bool,
    capabilities: bool,
    prog_id: bool,
    torrent_ext: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Repairs {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
impl RegistrationState {
    /// Ce qu'il faut remettre. L'extension `.torrent` n'est reprise que libre ou laissée par
    /// l'ancien nom : si l'utilisateur a choisi un autre programme, il est respecté.
    fn repairs(&self) -> Repairs {
        let ext_free = match self.torrent_ext.as_deref() {
            None => true,
            Some(prog_id) => prog_id.eq_ignore_ascii_case(OLD_TORRENT_PROG_ID),
        };
        Repairs {
            magnet: !self.magnet_ok,
            capabilities: !self.caps_ok,
            prog_id: !self.prog_id_ok,
            torrent_ext: ext_free,
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use anyhow::Context;
    use winreg::enums::{KEY_READ, KEY_SET_VALUE};

    use super::super::current_exe;
    use super::super::registry::{hkcu, is_ours, our_command, our_icon};
    use super::RegistrationState;

    const MAGNET_KEY: &str = r"Software\Classes\magnet";
    const MAGNET_COMMAND_KEY: &str = r"Software\Classes\magnet\shell\open\command";
    const MAGNET_ICON_KEY: &str = r"Software\Classes\magnet\DefaultIcon";

    const TORRENT_EXT_KEY: &str = r"Software\Classes\.torrent";
    const TORRENT_OPENWITH_KEY: &str = r"Software\Classes\.torrent\OpenWithProgids";
    /// Identifiant de type de fichier (« ProgID ») pour les .torrent : Windows a besoin d'une
    /// clé séparée de l'extension elle-même pour y accrocher l'icône et la commande d'ouverture.
    const PROG_ID: &str = super::TORRENT_PROG_ID;
    const PROG_ID_KEY: &str = r"Software\Classes\PocketTorrent.Torrent";
    const PROG_ID_COMMAND_KEY: &str = r"Software\Classes\PocketTorrent.Torrent\shell\open\command";
    const PROG_ID_ICON_KEY: &str = r"Software\Classes\PocketTorrent.Torrent\DefaultIcon";

    /// « Capacités » façon Windows (nom, description, icône) : sans ça, Pocket Torrent apparaît
    /// sans nom ni icône dans les listes « Ouvrir avec » et « Applications par défaut ».
    const APP_KEY: &str = r"Software\PocketTorrent";
    const CAPABILITIES_KEY: &str = r"Software\PocketTorrent\Capabilities";
    const CAPABILITIES_FILE_ASSOC_KEY: &str = r"Software\PocketTorrent\Capabilities\FileAssociations";
    const CAPABILITIES_URL_ASSOC_KEY: &str = r"Software\PocketTorrent\Capabilities\URLAssociations";
    const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
    const REGISTERED_APPS_VALUE: &str = "Pocket Torrent";
    const APP_NAME: &str = "Pocket Torrent";

    /// Sans ça, l'Explorateur et les navigateurs gardent l'ancienne association en cache
    /// jusqu'à la prochaine ouverture de session.
    fn notify_associations_changed() {
        use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
        // SAFETY: pas de pointeur passé (SHCNF_IDLIST sans item) ; appel Win32 documenté sans effet de bord dangereux.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }

    fn magnet_command() -> Option<String> {
        hkcu()
            .open_subkey_with_flags(MAGNET_COMMAND_KEY, KEY_READ)
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
            .filter(|value| !value.is_empty())
    }

    fn torrent_ext_progid() -> Option<String> {
        hkcu()
            .open_subkey_with_flags(TORRENT_EXT_KEY, KEY_READ)
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
            .filter(|value| !value.is_empty())
    }

    /// Vrai si Pocket Torrent est déjà le programme choisi pour les liens magnet.
    pub fn link_handler_enabled() -> bool {
        let Ok(exe) = current_exe() else { return false };
        magnet_command().is_some_and(|command| command == our_command(&exe, "\"%1\""))
    }

    /// Enregistre Pocket Torrent comme application « capable » de Windows : nom, description et
    /// icône visibles dans « Ouvrir avec » et « Applications par défaut », comme le fait
    /// l'installeur de qBittorrent. Sans cette clé, Windows ne connaît que le chemin de l'exe.
    fn register_capabilities(exe: &Path) -> anyhow::Result<()> {
        let (caps, _) = hkcu().create_subkey(CAPABILITIES_KEY).context("clé des capacités inaccessible")?;
        caps.set_value("ApplicationName", &APP_NAME)?;
        caps.set_value("ApplicationDescription", &"Torrents et liens directs")?;
        caps.set_value("ApplicationIcon", &our_icon(exe))?;

        let (file_assoc, _) = hkcu().create_subkey(CAPABILITIES_FILE_ASSOC_KEY)?;
        file_assoc.set_value(".torrent", &PROG_ID)?;

        let (url_assoc, _) = hkcu().create_subkey(CAPABILITIES_URL_ASSOC_KEY)?;
        url_assoc.set_value("magnet", &"magnet")?;

        let (registered, _) =
            hkcu().create_subkey(REGISTERED_APPS_KEY).context("clé des applications enregistrées inaccessible")?;
        registered.set_value(REGISTERED_APPS_VALUE, &CAPABILITIES_KEY)?;
        Ok(())
    }

    fn unregister_capabilities() {
        if let Ok(registered) = hkcu().open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_SET_VALUE) {
            let _ = registered.delete_value(REGISTERED_APPS_VALUE);
        }
        let _ = hkcu().delete_subkey_all(APP_KEY);
    }

    /// Option « Ouvrir les liens magnet et fichiers .torrent » active (la commande magnet est à
    /// nous) : tout le reste est alors vérifié, pas seulement le magnet. Une ancienne version
    /// (« Torrent Cloud ») a pu laisser le magnet en place mais plus rien pour les .torrent.
    pub fn refresh() -> anyhow::Result<()> {
        let exe = current_exe()?;
        let ours = our_command(&exe, "\"%1\"");
        let Some(magnet) = magnet_command().filter(|c| is_ours(c, &exe)) else { return Ok(()) };
        let state = RegistrationState {
            magnet_ok: magnet == ours,
            caps_ok: hkcu().open_subkey_with_flags(CAPABILITIES_KEY, KEY_READ).is_ok_and(|caps| {
                caps.get_value::<String, _>("ApplicationName").ok().as_deref() == Some(APP_NAME)
                    && caps.get_value::<String, _>("ApplicationIcon").ok() == Some(our_icon(&exe))
            }) && hkcu()
                .open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_READ)
                .and_then(|k| k.get_value::<String, _>(REGISTERED_APPS_VALUE))
                .is_ok_and(|v| v == CAPABILITIES_KEY),
            prog_id_ok: hkcu()
                .open_subkey_with_flags(PROG_ID_COMMAND_KEY, KEY_READ)
                .and_then(|k| k.get_value::<String, _>(""))
                .is_ok_and(|c| c == ours),
            torrent_ext: torrent_ext_progid(),
        };
        let plan = state.repairs();
        if plan.is_empty() {
            return Ok(());
        }
        if plan.magnet {
            let (command, _) = hkcu().create_subkey(MAGNET_COMMAND_KEY)?;
            command.set_value("", &ours)?;
            let (icon, _) = hkcu().create_subkey(MAGNET_ICON_KEY)?;
            icon.set_value("", &our_icon(&exe))?;
        }
        if plan.capabilities {
            register_capabilities(&exe)?;
        }
        if plan.prog_id {
            write_prog_id(&exe)?;
        }
        if plan.torrent_ext {
            let (ext, _) = hkcu().create_subkey(TORRENT_EXT_KEY)?;
            ext.set_value("", &PROG_ID)?;
        }
        // toujours proposé dans « Ouvrir avec », même si un autre programme est choisi par défaut
        let (open_with, _) = hkcu().create_subkey(TORRENT_OPENWITH_KEY)?;
        open_with.set_value(PROG_ID, &"")?;
        notify_associations_changed();
        tracing::info!(?plan, "liens magnet et fichiers .torrent remis sur {}", exe.display());
        Ok(())
    }

    fn write_prog_id(exe: &Path) -> anyhow::Result<()> {
        let (prog, _) = hkcu().create_subkey(PROG_ID_KEY).context("clé du type de fichier torrent inaccessible")?;
        prog.set_value("", &"Fichier Torrent")?;
        let (icon, _) = hkcu().create_subkey(PROG_ID_ICON_KEY)?;
        icon.set_value("", &our_icon(exe))?;
        let (command, _) = hkcu().create_subkey(PROG_ID_COMMAND_KEY)?;
        command.set_value("", &our_command(exe, "\"%1\""))?;
        Ok(())
    }

    /// Associe (ou non) les liens magnet et les fichiers .torrent à Pocket Torrent pour l'utilisateur.
    /// `previous` : (ancienne commande magnet, ancien programme .torrent), à conserver pour
    /// restaurer l'un ou l'autre si on désactive. Renvoie la même paire mise à jour.
    pub fn set_link_handler(
        enabled: bool,
        previous: (Option<String>, Option<String>),
    ) -> anyhow::Result<(Option<String>, Option<String>)> {
        let exe = current_exe()?;
        let (previous_magnet, previous_torrent) = previous;
        let ours_command = our_command(&exe, "\"%1\"");

        let existing_magnet = magnet_command();
        let magnet_is_ours = existing_magnet.as_deref() == Some(ours_command.as_str());
        let existing_torrent = torrent_ext_progid();
        let torrent_is_ours = existing_torrent.as_deref() == Some(PROG_ID);

        if enabled {
            register_capabilities(&exe)?;
            write_prog_id(&exe)?;

            let next_magnet = if magnet_is_ours {
                previous_magnet
            } else {
                let (magnet, _) = hkcu().create_subkey(MAGNET_KEY).context("clé magnet inaccessible")?;
                magnet.set_value("", &"URL:Magnet Link")?;
                magnet.set_value("URL Protocol", &"")?;
                let (icon, _) = hkcu().create_subkey(MAGNET_ICON_KEY)?;
                icon.set_value("", &our_icon(&exe))?;
                let (command, _) = hkcu().create_subkey(MAGNET_COMMAND_KEY)?;
                command.set_value("", &ours_command).context("impossible d'associer les liens magnet")?;
                existing_magnet
            };

            let next_torrent = if torrent_is_ours {
                previous_torrent
            } else {
                let (ext, _) = hkcu().create_subkey(TORRENT_EXT_KEY).context("clé .torrent inaccessible")?;
                ext.set_value("", &PROG_ID).context("impossible d'associer les fichiers .torrent")?;
                // en plus du programme par défaut, Pocket Torrent reste proposé dans « Ouvrir avec »
                let (open_with, _) = hkcu().create_subkey(TORRENT_OPENWITH_KEY)?;
                open_with.set_value(PROG_ID, &"")?;
                existing_torrent
            };

            notify_associations_changed();
            return Ok((next_magnet, next_torrent));
        }

        // désactivation : on retire nos associations, en remettant ce qu'il y avait avant s'il y en avait un
        if magnet_is_ours {
            match &previous_magnet {
                Some(old) => {
                    let command = hkcu().open_subkey_with_flags(MAGNET_COMMAND_KEY, KEY_SET_VALUE)?;
                    command.set_value("", old).context("impossible de remettre l'ancien programme magnet")?;
                }
                None => {
                    hkcu().delete_subkey_all(MAGNET_KEY).context("impossible de retirer l'association magnet")?;
                }
            }
        }
        if torrent_is_ours {
            match &previous_torrent {
                Some(old) => {
                    let ext = hkcu().open_subkey_with_flags(TORRENT_EXT_KEY, KEY_SET_VALUE)?;
                    ext.set_value("", old).context("impossible de remettre l'ancien programme .torrent")?;
                }
                None => {
                    hkcu()
                        .delete_subkey_all(TORRENT_EXT_KEY)
                        .context("impossible de retirer l'association .torrent")?;
                }
            }
            if let Ok(open_with) = hkcu().open_subkey_with_flags(TORRENT_OPENWITH_KEY, KEY_SET_VALUE) {
                let _ = open_with.delete_value(PROG_ID);
            }
        }
        let _ = hkcu().delete_subkey_all(PROG_ID_KEY);
        unregister_capabilities();
        notify_associations_changed();
        Ok((None, None))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn link_handler_enabled() -> bool {
        false
    }

    pub fn set_link_handler(
        _enabled: bool,
        previous: (Option<String>, Option<String>),
    ) -> anyhow::Result<(Option<String>, Option<String>)> {
        Ok(previous)
    }

    pub fn refresh() -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{RegistrationState, Repairs};

    fn state(torrent_ext: Option<&str>) -> RegistrationState {
        RegistrationState { magnet_ok: true, caps_ok: true, prog_id_ok: true, torrent_ext: torrent_ext.map(Into::into) }
    }

    #[test]
    fn complete_registration_needs_nothing() {
        assert!(state(Some("PocketTorrent.Torrent")).repairs().is_empty());
    }

    /// Cas trouvé le 26/09 : magnet en place, plus rien pour les .torrent (ancien « Torrent Cloud »).
    #[test]
    fn magnet_alone_gets_the_torrent_files_back() {
        let broken = RegistrationState { caps_ok: false, prog_id_ok: false, ..state(None) };
        assert_eq!(broken.repairs(), Repairs { magnet: false, capabilities: true, prog_id: true, torrent_ext: true });
        assert!(state(Some("TorrentCloud.Torrent")).repairs().torrent_ext, "ancien nom : repris");
    }

    #[test]
    fn another_program_chosen_for_torrent_files_is_respected() {
        assert!(!state(Some("qBittorrent.File.Torrent")).repairs().torrent_ext);
    }

    /// Une commande posée par une version installée ailleurs reste reconnue comme la nôtre.
    #[cfg(windows)]
    #[test]
    fn commands_of_a_previous_install_are_recognised() {
        use super::super::registry::is_ours;
        let exe = std::path::Path::new(r"C:\Program Files\Pocket Torrent\pocket-torrent.exe");
        assert!(is_ours(r#""D:\Ancien\Pocket-Torrent.exe" "%1""#, exe));
        assert!(!is_ours(r#""C:\qBittorrent\qbittorrent.exe" "%1""#, exe));
    }
}
