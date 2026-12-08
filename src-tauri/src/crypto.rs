//! Windows DPAPI ile yerel veri şifreleme. Anahtar Windows kullanıcı hesabına bağlıdır:
//! başka bir kullanıcı ya da diski başka bir bilgisayara takan biri dosyaları çözemez.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// Uygulamaya özgü ek entropi: aynı kullanıcının başka programları bu verileri DPAPI ile doğrudan çözemesin.
const ENTROPY: &[u8] = b"kuzgun-browser/v1";

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
    }
    v
}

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

    #[test]
    fn tamper_is_detected() {
        let mut enc = protect(b"veri").unwrap();
        let last = enc.len() - 1;
        enc[last] ^= 0xFF;
        assert!(unprotect(&enc).is_err());
    }
}
