fn main() {
    // Linux: başlık kurallarını uygulayan WebKitGTK web süreci eklentisi (linux/webext.c). Paylaşımlı kütüphane
    // olarak derlenir, Kuzgun'un içine gömülür (include_bytes) ve açılışta veri klasörüne yazılır: paketlere
    // (deb, rpm, AppImage) ayrı bir dosya eklemek gerekmez.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        build_webext();
    }
    tauri_build::build()
}

fn build_webext() {
    println!("cargo:rerun-if-changed=linux/webext.c");
    let lib = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("webkit2gtk-web-extension-4.1")
        .expect("webkit2gtk-web-extension-4.1 bulunamadı (libwebkit2gtk-4.1-dev kurulu olmalı)");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("libkuzgun-webext.so");
    let compiler = cc::Build::new().get_compiler();
    let mut cmd = compiler.to_command();
    cmd.args(["-shared", "-fPIC", "-O2", "-Wall", "-o"]).arg(&out).arg("linux/webext.c");
    for p in &lib.include_paths {
        cmd.arg("-I").arg(p);
    }
    for p in &lib.link_paths {
        cmd.arg("-L").arg(p);
    }
    for l in &lib.libs {
        cmd.arg(format!("-l{l}"));
    }
    let status = cmd.status().expect("C derleyicisi çalıştırılamadı");
    assert!(status.success(), "linux/webext.c derlenemedi");
}
