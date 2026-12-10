//! Presse-papiers Windows (texte).

/// Un seul accès au presse-papiers à la fois dans tout le programme. Les commandes `async` de
/// Tauri tournent sur n'importe quel thread tokio : deux lectures simultanées (retour sur la
/// fenêtre, copie d'un lien) faisaient libérer par un thread le bloc mémoire que l'autre était
/// en train de lire → corruption du tas (0xc0000374), plantage de l'application en 0.2.1.
/// Reproduit par `tests::concurrent_reads_do_not_corrupt_memory`.
static CLIPBOARD: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Copie du texte dans le presse-papiers Windows.
pub fn copy_text(text: &str) -> anyhow::Result<()> {
    let _guard = CLIPBOARD.lock();
    imp::copy_text(text)
}

/// Texte du presse-papiers Windows (au plus `max_chars` caractères), `None` s'il n'y a pas de texte.
pub fn read_clipboard_text(max_chars: usize) -> Option<String> {
    let _guard = CLIPBOARD.lock();
    imp::read_clipboard_text(max_chars)
}

#[cfg(windows)]
mod imp {
    pub fn copy_text(text: &str) -> anyhow::Result<()> {
        use windows_sys::Win32::Foundation::GlobalFree;
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

        const CF_UNICODETEXT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: séquence classique du presse-papiers Win32 ; la mémoire appartient au système
        // une fois SetClipboardData réussi, sinon elle est libérée ici.
        unsafe {
            let mut opened = false;
            for _ in 0..10 {
                if OpenClipboard(std::ptr::null_mut()) != 0 {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if !opened {
                anyhow::bail!("presse-papiers occupé, réessaie");
            }
            let result = (|| {
                EmptyClipboard();
                let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
                if memory.is_null() {
                    anyhow::bail!("mémoire insuffisante pour copier");
                }
                let target = GlobalLock(memory).cast::<u16>();
                if target.is_null() {
                    GlobalFree(memory);
                    anyhow::bail!("mémoire insuffisante pour copier");
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
                GlobalUnlock(memory);
                if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                    GlobalFree(memory);
                    anyhow::bail!("copie refusée par Windows");
                }
                Ok(())
            })();
            CloseClipboard();
            result
        }
    }

    pub fn read_clipboard_text(max_chars: usize) -> Option<String> {
        use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
        use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

        const CF_UNICODETEXT: u32 = 13;
        // SAFETY: presse-papiers ouvert puis refermé ; lecture bornée par la taille du bloc mémoire
        // (et par `max_chars`), jamais au-delà même sans zéro final.
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let text = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT);
                if handle.is_null() {
                    return None;
                }
                let data = GlobalLock(handle).cast::<u16>();
                if data.is_null() {
                    return None;
                }
                let units = (GlobalSize(handle) / 2).min(max_chars);
                let slice = std::slice::from_raw_parts(data, units);
                let len = slice.iter().position(|&c| c == 0).unwrap_or(units);
                let text = String::from_utf16_lossy(&slice[..len]);
                GlobalUnlock(handle);
                Some(text)
            })();
            CloseClipboard();
            text
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn copy_text(_text: &str) -> anyhow::Result<()> {
        anyhow::bail!("disponible seulement sous Windows")
    }

    pub fn read_clipboard_text(_max_chars: usize) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    /// Lecture seule du presse-papiers, répétée : jamais d'écriture (le contenu de l'utilisateur
    /// n'est pas touché). Sert à détecter une corruption mémoire dans `read_clipboard_text`.
    #[test]
    #[ignore = "lit le vrai presse-papiers : à lancer à la main"]
    fn repeated_reads_do_not_corrupt_memory() {
        for _ in 0..2000 {
            let text = super::read_clipboard_text(8192);
            std::hint::black_box(text);
            let big: Vec<String> = (0..50).map(|i| "x".repeat(i * 10)).collect();
            std::hint::black_box(big);
        }
    }

    /// Même chose depuis plusieurs threads à la fois, comme le font les commandes `async`
    /// de Tauri (un thread tokio différent à chaque retour sur la fenêtre).
    #[test]
    #[ignore = "lit le vrai presse-papiers : à lancer à la main"]
    fn concurrent_reads_do_not_corrupt_memory() {
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..3000 {
                        std::hint::black_box(super::read_clipboard_text(8192));
                        let big: Vec<String> = (0..50).map(|i| "x".repeat(i * 10)).collect();
                        std::hint::black_box(big);
                    }
                });
            }
        });
    }
}
