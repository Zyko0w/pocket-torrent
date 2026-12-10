//! Alimentation : arrêt programmé du PC, mise en veille empêchée pendant un transfert, fin de
//! session Windows.

use anyhow::Context;

use super::{hidden_command, system32};

pub use imp::{on_session_end, prevent_sleep};

fn run_shutdown(args: &[&str]) -> anyhow::Result<()> {
    let status = hidden_command(system32("shutdown.exe")).args(args).status().context("shutdown.exe introuvable")?;
    anyhow::ensure!(status.success(), "shutdown.exe a échoué ({status})");
    Ok(())
}

/// Programme l'arrêt de Windows dans `delay_secs` secondes (Windows affiche son avertissement).
pub fn schedule_shutdown(delay_secs: u64) -> anyhow::Result<()> {
    run_shutdown(&["/s", "/t", &delay_secs.to_string(), "/c", "Pocket Torrent : téléchargements terminés."])
}

/// Annule un arrêt programmé.
pub fn cancel_shutdown() -> anyhow::Result<()> {
    run_shutdown(&["/a"]).context("aucun arrêt programmé à annuler")
}

#[cfg(windows)]
mod imp {
    /// Empêche (ou autorise de nouveau) la mise en veille pendant un transfert actif.
    /// `ES_CONTINUOUS` fait tenir ce réglage jusqu'au prochain appel : pas besoin de le
    /// répéter en boucle, seulement à chaque changement d'état (voir `Manager::update_sleep_prevention`).
    pub fn prevent_sleep(active: bool) {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        let flags = if active { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        // SAFETY : appel Win32 documenté, sans pointeur.
        unsafe {
            SetThreadExecutionState(flags);
        }
    }

    /// Windows s'arrête, redémarre ou ferme la session (arrêt programmé par « éteindre à la fin »
    /// compris) : `on_end` est appelé avant que Windows ne tue le processus. Passe par la fenêtre
    /// principale (même cachée, elle reçoit `WM_ENDSESSION` comme toute fenêtre de premier niveau).
    /// Windows n'attend qu'environ 5 s : `on_end` doit rester en dessous.
    pub fn on_session_end(hwnd: *mut std::ffi::c_void, on_end: Box<dyn Fn() + Send + Sync>) -> anyhow::Result<()> {
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_ENDSESSION;

        type Callback = Box<dyn Fn() + Send + Sync>;

        unsafe extern "system" fn subclass(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            _id: usize,
            data: usize,
        ) -> LRESULT {
            // wparam = 0 : l'arrêt a été annulé (par un autre programme ou l'utilisateur)
            if msg == WM_ENDSESSION && wparam != 0 {
                // SAFETY : `data` est le `Box<Callback>` fuité ci-dessous, jamais libéré.
                let on_end = unsafe { &*(data as *const Callback) };
                on_end();
            }
            // SAFETY : transmet le message à la procédure d'origine (celle de Tauri).
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }

        // vit aussi longtemps que la fenêtre, c'est-à-dire tout le programme
        let data = Box::into_raw(Box::new(on_end)) as usize;
        // SAFETY : fenêtre valide, créée par ce thread (appelé depuis `setup`, thread principal).
        let ok = unsafe { SetWindowSubclass(hwnd as HWND, Some(subclass), 1, data) };
        anyhow::ensure!(ok != 0, "SetWindowSubclass a échoué");
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn prevent_sleep(_active: bool) {}

    pub fn on_session_end(_hwnd: *mut std::ffi::c_void, _on_end: Box<dyn Fn() + Send + Sync>) -> anyhow::Result<()> {
        Ok(())
    }
}
