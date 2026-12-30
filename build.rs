use std::env;
use std::path::PathBuf;
use std::process::Command;

// Raster Fortran quando ha gfortran utilizavel para o alvo, fallback
// Rust identico quando nao ha: SPARC Solaris sem gfortran, cross
// compile sem compilador cruzado, netbook onde baixar toolchain
// portatil nao cabe no disco. MARDUK_FORTRAN controla:
//   auto        padrao, tenta Fortran e cai para o fallback
//   obrigatorio falha o build sem Fortran utilizavel
//   nao         forca o fallback Rust
// MARDUK_SEM_FORTRAN=1 e sinonimo antigo de nao. Se o gfortran
// existe mas o raster.f90 nao compila, o build falha: fallback nao
// mascara erro de codigo.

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

fn modo_fortran() -> String {
    if env::var("MARDUK_SEM_FORTRAN").map(|v| v == "1").unwrap_or(false) {
        return "nao".into();
    }
    env::var("MARDUK_FORTRAN")
        .unwrap_or_else(|_| "auto".into())
        .trim()
        .to_ascii_lowercase()
}

fn sem_fortran(motivo: &str) {
    println!("cargo:warning=Marduk sem Fortran ({motivo}); raster em Rust, mesma conta, fonte declarada no manifesto");
    println!("cargo:rustc-cfg=marduk_sem_fortran");
}

fn main() {
    println!("cargo:rerun-if-changed=fortran/raster.f90");
    println!("cargo:rerun-if-env-changed=GFORTRAN");
    println!("cargo:rerun-if-env-changed=ENUMA_TOOLCHAIN");
    println!("cargo:rerun-if-env-changed=MARDUK_FORTRAN");
    println!("cargo:rerun-if-env-changed=MARDUK_SEM_FORTRAN");
    println!("cargo:rerun-if-env-changed=MARDUK_PERFIL");
    println!("cargo::rustc-check-cfg=cfg(marduk_sem_fortran)");

    let modo = modo_fortran();
    if modo == "nao" {
        sem_fortran("MARDUK_FORTRAN=nao");
        return;
    }
    let obrigatorio = modo == "obrigatorio";

    let alvo = env::var("TARGET").unwrap_or_default();
    let hospedeiro = env::var("HOST").unwrap_or_default();
    let cruzado = !alvo.is_empty() && alvo != hospedeiro;
    let gfortran_env = env::var("GFORTRAN").ok()
        .filter(|v| !v.trim().is_empty());
    if cruzado && gfortran_env.is_none() {
        if obrigatorio {
            panic!("cross compile para {alvo} sem GFORTRAN cruzado; aponte GFORTRAN para o compilador do alvo ou tire MARDUK_FORTRAN=obrigatorio");
        }
        sem_fortran("cross compile sem GFORTRAN cruzado");
        return;
    }

    let local = toolchain().join("env/bin/gfortran");
    let gfortran = match &gfortran_env {
        Some(v) => v.clone(),
        None if local.exists() => local.to_string_lossy().into_owned(),
        None => "gfortran".into(),
    };

    // Sonda: gfortran que nem roda nao e erro de codigo, e ausencia.
    let sonda = Command::new(&gfortran).arg("--version").output();
    match sonda {
        Ok(saida) if saida.status.success() => {}
        _ => {
            if obrigatorio {
                panic!("gfortran nao rodou ({gfortran}) e MARDUK_FORTRAN=obrigatorio");
            }
            sem_fortran("gfortran nao encontrado ou nao roda");
            return;
        }
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out.join("raster.o");
    let lib = out.join("libraster_marduk.a");

    // Perfil minimo compila com pouca RAM: otimizacao leve. Sem
    // -march=native em nenhum perfil, binario generico roda do
    // Celeron M ao ThinkPad P e no UltraSPARC. Sem fast-math:
    // determinismo entre arquiteturas vale mais que o ultimo por
    // cento, e o fallback Rust faz a mesma conta.
    let perfil_minimo = env::var("MARDUK_PERFIL")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(),
                          "minimo" | "eeepc" | "netbook"))
        .unwrap_or(false);
    let otimizacao = if perfil_minimo { "-O1" } else { "-O2" };

    // Alvo 32 bits a partir de hospedeiro 64: pede -m32 ao gfortran
    // nativo. Com GFORTRAN cruzado explicito, quem chama manda nas
    // flags pelo proprio compilador.
    let mut flags: Vec<&str> = vec![otimizacao, "-fno-fast-math",
                                    "-ffp-contract=off"];
    let alvo_32 = alvo.starts_with("i586") || alvo.starts_with("i686")
        || alvo.starts_with("armv7") || alvo.starts_with("sparc-")
        || alvo.starts_with("powerpc-");
    if alvo_32 && gfortran_env.is_none() {
        flags.push("-m32");
    }

    // OpenMP so no raster_custo, celula independente, resultado
    // identico com qualquer numero de threads. Se o gfortran do
    // alvo nao tem OpenMP, compila sem e o OMP_NUM_THREADS vira
    // enfeite inofensivo.
    let compilar = |openmp: bool| -> std::io::Result<std::process::ExitStatus> {
        let mut cmd = Command::new(&gfortran);
        cmd.args(&flags);
        if openmp {
            cmd.arg("-fopenmp");
        }
        cmd.args(["-c", "fortran/raster.f90", "-J"])
            .arg(&out)
            .arg("-o")
            .arg(&obj)
            .status()
    };
    let mut com_openmp = !perfil_minimo;
    let mut status = compilar(com_openmp);
    if com_openmp && !matches!(&status, Ok(s) if s.success()) {
        println!("cargo:warning=gfortran sem OpenMP utilizavel; raster Fortran serial");
        com_openmp = false;
        status = compilar(false);
    }
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => panic!("compilacao Fortran falhou com {gfortran} (codigo {s}); corrija o raster ou use MARDUK_FORTRAN=nao"),
        Err(e) => panic!("gfortran nao rodou ({gfortran}: {e})"),
    }

    let ar = env::var("AR").unwrap_or_else(|_| "ar".into());
    let st = Command::new(&ar)
        .arg("crus")
        .arg(&lib)
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("ar nao rodou ({ar}: {e})"));
    assert!(st.success(), "ar falhou");
    println!("cargo:rustc-link-search=native={}", out.display());
    let gccbase = toolchain().join("env/lib/gcc");
    if let Ok(alvos) = std::fs::read_dir(&gccbase) {
        for alvo_dir in alvos.flatten() {
            if let Ok(versoes) = std::fs::read_dir(alvo_dir.path()) {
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
    if com_openmp {
        println!("cargo:rustc-link-lib=gomp");
    }
}
