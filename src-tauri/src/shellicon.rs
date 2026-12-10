//! Yeni sürümün ilk açılışında Windows'a Kuzgun'un dosyasının değiştiğini bildirir: Görev Yöneticisi, görev
//! çubuğu ve kısayollar simgeyi dosya yoluna göre önbelleğe aldığı için logo değişince eski simge kalabiliyordu.

use std::path::Path;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify};
use windows::core::HSTRING;

pub fn refresh_on_version_change(data_dir: &Path) {
    let marker = data_dir.join("last-version");
    let current = env!("CARGO_PKG_VERSION");
    if std::fs::read_to_string(&marker).is_ok_and(|v| v.trim() == current) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut paths = vec![exe];
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let a = Path::new(&appdata);
            paths.push(a.join(r"Microsoft\Windows\Start Menu\Programs\Kuzgun.lnk"));
            paths.push(a.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Kuzgun.lnk"));
        }
        for p in paths.iter().filter(|p| p.exists()) {
            let w = HSTRING::from(p.as_os_str());
            unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(w.as_ptr() as *const _), None) };
        }
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
    let _ = std::fs::write(marker, current);
}
