//! Explorateur et ouverture d'un fichier avec le programme associé.

use std::path::Path;

use anyhow::Context;

pub use imp::open_with_default;

/// Ouvre un dossier, ou l'Explorateur avec le fichier sélectionné.
pub fn reveal(path: &Path) -> anyhow::Result<()> {
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.raw_arg(explorer_argument(path, path.is_file()));
    }
    #[cfg(not(windows))]
    command.arg(path);
    command.spawn().context("impossible d'ouvrir l'Explorateur")?;
    Ok(())
}

/// Argument d'explorer.exe, chemin toujours entre guillemets (un nom de fichier Windows ne peut
/// pas en contenir) : Explorer découpe sa ligne de commande aux virgules, et un nom venu d'un
/// torrent (« a,b.exe ») ne doit pas pouvoir être lu comme autre chose qu'un chemin.
#[cfg_attr(not(windows), allow(dead_code))]
fn explorer_argument(path: &Path, select: bool) -> String {
    let quoted = format!("\"{}\"", path.display().to_string().replace('"', ""));
    if select { format!("/select,{quoted}") } else { quoted }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    /// Ouvre un fichier ou une adresse avec le programme associé : appel direct à
    /// `ShellExecuteW`, sans passer par `cmd.exe` (aucune ré-interprétation du chemin).
    pub fn open_with_default(path: &Path) -> anyhow::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;

        let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let wide_verb: Vec<u16> = "open\0".encode_utf16().collect();
        // SAFETY : chaînes terminées par un zéro ; SW_SHOWNORMAL = 1 ; pas de fenêtre parente.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                wide_verb.as_ptr(),
                wide_path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        } as isize;
        if result <= 32 {
            anyhow::bail!("impossible d'ouvrir le fichier (code {result})");
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn open_with_default(_path: &Path) -> anyhow::Result<()> {
        anyhow::bail!("disponible seulement sous Windows")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn explorer_always_gets_one_quoted_path() {
        assert_eq!(
            super::explorer_argument(Path::new(r"C:\Téléchargements\a,b ,c.exe"), true),
            r#"/select,"C:\Téléchargements\a,b ,c.exe""#
        );
        assert_eq!(super::explorer_argument(Path::new(r"C:\dl\x"), false), r#""C:\dl\x""#);
        // jamais de guillemet qui fermerait l'argument (impossible dans un vrai nom Windows)
        assert_eq!(super::explorer_argument(Path::new("a\" /x"), false), r#""a /x""#);
    }
}
