//! Espace disque libre.

use std::path::Path;

/// Octets libres pour l'utilisateur sur le disque qui contient `dir` (ou son premier parent existant).
pub fn free_space(dir: &Path) -> Option<u64> {
    let mut target = dir.to_path_buf();
    while !target.exists() {
        target = target.parent()?.to_path_buf();
    }
    imp::free_space(&target)
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    pub fn free_space(dir: &Path) -> Option<u64> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut available = 0u64;
        // SAFETY: chemin terminé par un zéro, pointeurs de sortie valides ou nuls.
        let ok =
            unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(available)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn free_space(_dir: &Path) -> Option<u64> {
        None
    }
}
