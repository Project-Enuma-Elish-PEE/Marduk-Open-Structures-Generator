use std::env;
use std::path::PathBuf;
use std::process::Command;

// Toolchain portatil compartilhada com Ishtar e EET, no mesmo lugar
// que o run.sh procura: ENUMA_TOOLCHAIN, ou o cache do usuario.
fn toolchain() -> PathBuf {
    if let Ok(pasta) = env::var("ENUMA_TOOLCHAIN") {
        return PathBuf::from(pasta);
    }
    let cache = env::var("XDG_CACHE_HOME").unwrap_or_else(|_| {
        PathBuf::from(env::var("HOME").unwrap_or_default())
            .join(".cache")
            .to_string_lossy()
            .into_owned()
    });
    PathBuf::from(cache).join("enuma-elish/toolchain")
}

fn main() {
    println!("cargo:rerun-if-changed=fortran/raster.f90");
    println!("cargo:rerun-if-env-changed=GFORTRAN");
    println!("cargo:rerun-if-env-changed=ENUMA_TOOLCHAIN");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("raster.o");
    let lib = out.join("libraster_marduk.a");
    let local = toolchain().join("env/bin/gfortran");
    let gfortran = env::var("GFORTRAN").unwrap_or_else(|_| {
        if local.exists() {
            local.to_string_lossy().into_owned()
        } else {
            "gfortran".into()
        }
    });
    let st = Command::new(&gfortran)
        .args(["-O3", "-c", "fortran/raster.f90", "-J"])
        .arg(&out)
        .arg("-o")
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| {
            panic!("gfortran nao rodou ({gfortran}: {e}); instale gfortran ou rode ./run.sh smoke, que baixa a toolchain portatil")
        });
    assert!(st.success(), "compilacao Fortran falhou com {gfortran}");
    let ar = env::var("AR").unwrap_or_else(|_| "ar".into());
    let st = Command::new(&ar)
        .arg("crus")
        .arg(&lib)
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("ar nao rodou ({ar}: {e})"));
    assert!(st.success(), "ar falhou");
    println!("cargo:rustc-link-search=native={}", out.display());
    // Bibliotecas do gcc da toolchain portatil, sem fixar versao
    // nem alvo, para o linker achar o libgfortran dela.
    let gccbase = toolchain().join("env/lib/gcc");
    if let Ok(alvos) = std::fs::read_dir(&gccbase) {
        for alvo in alvos.flatten() {
            if let Ok(versoes) = std::fs::read_dir(alvo.path()) {
                for versao in versoes.flatten() {
                    println!(
                        "cargo:rustc-link-search=native={}",
                        versao.path().display()
                    );
                }
            }
        }
    }
    println!("cargo:rustc-link-lib=static=raster_marduk");
    println!("cargo:rustc-link-lib=gfortran");
}
