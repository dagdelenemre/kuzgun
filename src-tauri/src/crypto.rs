//! Yerel veri şifreleme.
//!
//! Windows: DPAPI. Anahtar Windows kullanıcı hesabına bağlıdır: başka bir kullanıcı ya da diski başka bir
//! bilgisayara takan biri dosyaları çözemez.
//!
//! Linux: XChaCha20-Poly1305; anahtar profil klasöründe yalnızca kullanıcının okuyabildiği (0600) bir dosyadadır.
//! Bu, başka kullanıcılara karşı korur. Disk şifrelemesinin yerini tutmaz: diski ele geçiren anahtarı da okur.

#[cfg(windows)]
use windows::Win32::Foundation::{HLOCAL, LocalFree};
#[cfg(windows)]
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// Uygulamaya özgü ek entropi: aynı kullanıcının başka programları bu verileri DPAPI ile doğrudan çözemesin.
#[cfg(windows)]
const ENTROPY: &[u8] = b"kuzgun-browser/v1";

#[cfg(not(windows))]
mod unix_key {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{XChaCha20Poly1305, XNonce};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    const MAGIC: &[u8] = b"KZ1";
    const AAD: &[u8] = b"kuzgun-browser/v1";
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    static KEY: OnceLock<[u8; 32]> = OnceLock::new();

    /// Anahtar dosyasının klasörü (profil veri klasörü). Şifreli depo açılmadan önce çağrılır.
    pub fn set_dir(dir: PathBuf) {
        let _ = DIR.set(dir);
    }

    fn random<const N: usize>() -> Result<[u8; N], String> {
        let mut b = [0u8; N];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
            .map_err(|e| format!("rastgele bayt alınamadı: {e}"))?;
        Ok(b)
    }

    /// Anahtar üretimi tek seferlik olmalı: ilk açılışta oturum (ana iş parçacığı) ve veri deposu (zamanlayıcı)
    /// aynı anda şifreleyebilir. İkisi ayrı anahtar üretip dosyaya yazarsa bellekteki ile dosyadaki farklı olur
    /// ve sonraki açılışta veriler çözülemez.
    static GEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn key() -> Result<&'static [u8; 32], String> {
        if let Some(k) = KEY.get() {
            return Ok(k);
        }
        let _guard = GEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = KEY.get() {
            return Ok(k);
        }
        let dir = DIR.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("kuzgun-test-key"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let k = load_or_create(&dir.join(".kuzgun-key"))?;
        Ok(KEY.get_or_init(|| k))
    }

    /// Dosyadaki anahtarı okur; yoksa üretir. Var olan dosyanın üzerine asla yazmaz: bozuk ya da eksikse hata
    /// verir (üzerine yazmak, o anahtarla şifrelenmiş verileri kalıcı olarak çözülemez yapardı).
    fn load_or_create(path: &std::path::Path) -> Result<[u8; 32], String> {
        match std::fs::read(path) {
            Ok(b) => return b.try_into().map_err(|_| format!("anahtar dosyası bozuk: {}", path.display())),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("anahtar okunamadı: {e}")),
            Err(_) => {}
        }
        // Atomik oluşturma: önce benzersiz bir geçici dosyaya yaz, sonra hard link ile yerine koy. Hedef varsa
        // bağlantı başarısız olur; yarım yazılmış bir anahtar dosyası hiçbir an görünmez.
        let k = random::<32>()?;
        let tmp = path.with_extension(format!("tmp-{}-{:x}", std::process::id(), u64::from_le_bytes(random::<8>()?)));
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("anahtar yazılamadı: {e}"))?;
        let written = f.write_all(&k).and_then(|_| f.sync_all());
        drop(f);
        let linked = written.and_then(|_| std::fs::hard_link(&tmp, path));
        let _ = std::fs::remove_file(&tmp);
        match linked {
            Ok(()) => Ok(k),
            // Başka biri az önce oluşturdu: onunkini kullan.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::fs::read(path)
                .map_err(|e| e.to_string())?
                .try_into()
                .map_err(|_| "anahtar dosyası bozuk".to_string()),
            Err(e) => Err(format!("anahtar yazılamadı: {e}")),
        }
    }

    #[cfg(test)]
    pub fn load_or_create_for_test(path: &std::path::Path) -> Result<[u8; 32], String> {
        load_or_create(path)
    }

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let cipher = XChaCha20Poly1305::new(key()?.into());
        let nonce = random::<24>()?;
        let ct = cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: data, aad: AAD })
            .map_err(|_| "şifreleme başarısız".to_string())?;
        Ok([MAGIC, &nonce, &ct].concat())
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        if data.len() < MAGIC.len() + 24 + 16 || !data.starts_with(MAGIC) {
            return Err("şifreli veri tanınmadı".into());
        }
        let (nonce, ct) = data[MAGIC.len()..].split_at(24);
        let cipher = XChaCha20Poly1305::new(key()?.into());
        cipher.decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: AAD }).map_err(|_| "çözme başarısız".into())
    }
}

#[cfg(not(windows))]
pub use unix_key::{protect, set_dir as set_key_dir, unprotect};

#[cfg(windows)]
fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

#[cfg(windows)]
fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
    }
    v
}

#[cfg(windows)]
pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
    let input = blob(data);
    let entropy = blob(ENTROPY);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            .map_err(|e| format!("DPAPI şifreleme: {e}"))?;
    }
    Ok(take(out))
}

#[cfg(windows)]
pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
    let input = blob(data);
    let entropy = blob(ENTROPY);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            .map_err(|e| format!("DPAPI çözme: {e}"))?;
    }
    Ok(take(out))
}

/// Önce geçici dosyaya yazıp sonra taşır: yarım yazılmış dosya kalmaz.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Düz metin bir dosyayı silmeden önce üzerine sıfır yazar (SSD'de garanti değildir, yine de iz azaltır).
pub fn shred(path: &std::path::Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::write(path, vec![0u8; meta.len() as usize]);
    }
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let secret = b"gizli gecmis verisi";
        let enc = protect(secret).unwrap();
        assert_ne!(enc.as_slice(), secret.as_slice());
        assert_eq!(unprotect(&enc).unwrap(), secret);
    }

    /// Aynı anda anahtar isteyen iş parçacıkları aynı anahtarı almalı ve dosyadaki de o olmalı.
    #[cfg(not(windows))]
    #[test]
    fn key_creation_is_race_free() {
        let dir = std::env::temp_dir().join(format!("kuzgun-keyrace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".kuzgun-key");
        let keys: Vec<[u8; 32]> = (0..8)
            .map(|_| {
                let p = path.clone();
                std::thread::spawn(move || super::unix_key::load_or_create_for_test(&p).unwrap())
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect();
        let on_disk = std::fs::read(&path).unwrap();
        assert!(
            keys.iter().all(|k| k.as_slice() == on_disk.as_slice()),
            "tüm iş parçacıkları dosyadaki anahtarı almalı"
        );
        // Bozuk dosyanın üzerine yazılmaz.
        std::fs::write(&path, b"kisa").unwrap();
        assert!(super::unix_key::load_or_create_for_test(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tamper_is_detected() {
        let mut enc = protect(b"veri").unwrap();
        let last = enc.len() - 1;
        enc[last] ^= 0xFF;
        assert!(unprotect(&enc).is_err());
    }
}
