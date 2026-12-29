use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=fortran/raster.f90");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("raster.o");
    let lib = out.join("libraster_marduk.a");
    let gfortran = env::var("GFORTRAN").unwrap_or_else(|_| {
        let local = PathBuf::from(env::var("HOME").unwrap())
            .join(".cache/enuma-elish/toolchain/env/bin/gfortran");
        if local.exists() { local.to_string_lossy().into_owned() } else { "gfortran".into() }
    });
    let st = Command::new(&gfortran)
        .args(["-O3", "-c", "fortran/raster.f90", "-J"]).arg(&out).arg("-o")
        .arg(&obj)
        .status()
        .expect("gfortran");
    assert!(st.success(), "compilacao Fortran falhou");
    let st = Command::new("ar").arg("crus").arg(&lib).arg(&obj).status().expect("ar");
    assert!(st.success(), "ar falhou");
    println!("cargo:rustc-link-search=native={}", out.display());
    // Toolchain portatil compartilhada com Ishtar e EET: acha o diretorio
    // de bibliotecas do gcc sem fixar versao nem alvo.
    let gccbase = PathBuf::from(env::var("HOME").unwrap())
        .join(".cache/enuma-elish/toolchain/env/lib/gcc");
    if let Ok(alvos) = std::fs::read_dir(&gccbase) {
        for alvo in alvos.flatten() {
            if let Ok(versoes) = std::fs::read_dir(alvo.path()) {
                for versao in versoes.flatten() {
                    println!("cargo:rustc-link-search=native={}", versao.path().display());
                }
            }
        }
    }
    println!("cargo:rustc-link-lib=static=raster_marduk");
    println!("cargo:rustc-link-lib=gfortran");
}
