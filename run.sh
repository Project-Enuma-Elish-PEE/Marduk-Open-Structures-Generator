#!/bin/sh
# Marduk Open Structures Generator: comando unico para rodar.
#
#   ./run.sh                 compila e abre a interface Java completa
#   ./run.sh gerar [args]    CLI direta, args do binario (--bin mundo.bin
#                            --semente 7 --estilo costeiro --nucleos 1/2
#                            --saida pasta; ./run.sh gerar --help lista)
#   ./run.sh smoke           compila e gera a cidade local, sem janela
#   ./run.sh amostras        gera e regenera as amostras em amostras/
#   ./run.sh preview         preview isometrico legado, sem a interface
#
# Detecta Rust, Java 8 ou maior e gfortran, como na Ishtar. Java
# vem de JAVA_HOME, ENUMA_JDK, PATH ou do JDK compartilhado em
# ~/.cache/enuma-elish/jdk-env. O codigo Java e fonte 8, para JDK
# antigo de SPARC e build 32 bits de netbook. Se faltar gfortran,
# baixa uma toolchain portatil para a pasta do usuario, sem sudo e
# sem tocar no sistema, e reusa nas proximas vezes. A mesma
# toolchain serve para Ishtar e EET. Para mudar o lugar, aponte
# ENUMA_TOOLCHAIN para outra pasta.
#
# Perfil de hardware CPU-only, do EeePC 701 ao ThinkPad P:
# MARDUK_PERFIL=auto|minimo|baixo|medio|alto. Auto le RAM, nucleos
# e arquitetura e exporta o perfil resolvido para Rust e Java
# concordarem. Minimo compila sem LTO com 1 job, nao baixa
# toolchain de Fortran e roda o Java com heap de 96 MiB. Sem
# gfortran utilizavel, como em SPARC Solaris, o raster cai para o
# fallback Rust identico, declarado no manifesto. Para forcar:
# MARDUK_FORTRAN=obrigatorio|nao.
set -eu

RAIZ=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$RAIZ"

MODO="${1:-interface}"
case "$MODO" in
    interface|gerar|preview|smoke|amostras) ;;
    -h|--help|help)
        echo "uso: ./run.sh [interface|gerar [args]|smoke|amostras|preview]"
        echo "  sem argumento abre a interface Java completa"
        echo "  gerar passa os args para o binario, ex:"
        echo "  ./run.sh gerar --bin mundo.bin --semente 7 --estilo costeiro --nucleos 1/2"
        exit 0 ;;
    *) echo "uso: ./run.sh [interface|gerar [args]|smoke|amostras|preview]" >&2; exit 1 ;;
esac
if [ "$#" -gt 0 ]; then shift; fi

erro() {
    echo "erro: $*" >&2
    exit 1
}

# Perfil de hardware: mesmos limiares do motor Rust e do Java.
detectar_perfil() {
    case "${MARDUK_PERFIL:-auto}" in
        minimo|eeepc|netbook|sparc-antigo) echo minimo; return ;;
        baixo) echo baixo; return ;;
        medio) echo medio; return ;;
        alto|workstation|thinkpad-p) echo alto; return ;;
        auto|"") ;;
        *) erro "MARDUK_PERFIL desconhecido: $MARDUK_PERFIL (auto, minimo, baixo, medio, alto)" ;;
    esac
    ram_mib="${MARDUK_RAM_MIB:-}"
    if [ -z "$ram_mib" ] && [ -r /proc/meminfo ]; then
        ram_mib=$(awk '/^MemTotal:/ { print int($2 / 1024); exit }' /proc/meminfo)
    fi
    case "$(uname -m)" in
        i386|i486|i586|i686|sparc|sparc64|sun4*) arch_fraca=1 ;;
        *) arch_fraca=0 ;;
    esac
    if [ -n "$ram_mib" ]; then
        if [ "$ram_mib" -le 768 ]; then echo minimo; return; fi
        if [ "$ram_mib" -le 2048 ]; then echo baixo; return; fi
        if [ "$ram_mib" -le 6144 ]; then echo medio; return; fi
        echo alto; return
    fi
    if [ "$arch_fraca" = "1" ]; then echo medio; else echo alto; fi
}
PERFIL=$(detectar_perfil)
MARDUK_PERFIL="$PERFIL"
export MARDUK_PERFIL
case "$PERFIL" in
    minimo) JAVA_HEAP=96;  CARGO_JOBS=1 ;;
    baixo)  JAVA_HEAP=160; CARGO_JOBS=2 ;;
    medio)  JAVA_HEAP=256; CARGO_JOBS="" ;;
    *)      JAVA_HEAP=512; CARGO_JOBS="" ;;
esac
if [ "$PERFIL" = "minimo" ] || [ "$PERFIL" = "baixo" ]; then
    JAVA_FLAGS="-Xms16m -Xmx${JAVA_HEAP}m -XX:+UseSerialGC"
else
    JAVA_FLAGS="-Xms32m -Xmx${JAVA_HEAP}m"
fi
echo "perfil de hardware: $PERFIL (Java heap ${JAVA_HEAP} MiB)"

# Rust: PATH ou instalacao padrao do rustup.
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
    export PATH
fi
command -v cargo >/dev/null 2>&1 || erro "cargo nao encontrado. Instale o Rust com rustup: https://rustup.rs"

# Java 8 ou maior, so para interface, amostras e preview. CLI e smoke
# nao precisam. Procura JAVA_HOME, ENUMA_JDK, PATH e o JDK
# compartilhado do cache enuma-elish, vizinho da toolchain do
# gfortran: sem isso a validacao pulava o Java mesmo com JDK na
# maquina, so porque ele nao estava no PATH.
java_ok() {
    JAVA_BIN=""
    JAVAC_BIN=""
    # Candidato vazio e o PATH. Versao conferida por candidato:
    # JDK velho num lugar nao esconde JDK novo no outro.
    for candidato in "${JAVA_HOME:-}" "${ENUMA_JDK:-}" "" \
            "${XDG_CACHE_HOME:-$HOME/.cache}/enuma-elish/jdk-env"; do
        if [ -n "$candidato" ]; then
            [ -x "$candidato/bin/java" ] && [ -x "$candidato/bin/javac" ] \
                || continue
            teste_java="$candidato/bin/java"
            teste_javac="$candidato/bin/javac"
        else
            command -v java >/dev/null 2>&1 \
                && command -v javac >/dev/null 2>&1 || continue
            teste_java=java
            teste_javac=javac
        fi
        bruto=$("$teste_java" -version 2>&1 | head -n 1 \
            | sed -E 's/.*version "([^"]+)".*/\1/')
        case "$bruto" in
            1.*) versao=$(echo "$bruto" | cut -d. -f2) ;;
            *) versao=$(echo "$bruto" | cut -d. -f1) ;;
        esac
        case "$versao" in
            ''|*[!0-9]*) continue ;;
        esac
        if [ "$versao" -ge 8 ]; then
            JAVA_VERSAO="$versao"
            JAVA_BIN="$teste_java"
            JAVAC_BIN="$teste_javac"
            return 0
        fi
    done
    return 1
}
JAVA_VERSAO=8
case "$MODO" in
    interface|amostras|preview)
        java_ok || erro "Java 8 ou maior nao encontrado (java e javac). Instale um JDK 8+ ou aponte JAVA_HOME. Para gerar sem Java: ./run.sh gerar ou ./run.sh smoke"
        ;;
esac
if [ "$JAVA_VERSAO" -ge 9 ]; then
    JAVAC_FLAGS="--release 8 -Xlint:-options"
else
    JAVAC_FLAGS=""
fi
# Interface sem display morre feio no Swing; avisa limpo no Linux.
if [ "$MODO" = "interface" ] || [ "$MODO" = "preview" ]; then
    if [ "$(uname -s)" = "Linux" ] && [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
        erro "sem display para abrir a janela. Use ./run.sh gerar --bin mundo.bin ou ./run.sh smoke"
    fi
fi

# gfortran de verdade: compila e roda um programa minimo.
gfortran_ok() {
    [ -n "$1" ] && [ -x "$1" ] || return 1
    tmp=$(mktemp -d)
    printf 'program t\n  print *, 1\nend program t\n' > "$tmp/t.f90"
    if "$1" "$tmp/t.f90" -o "$tmp/t" >/dev/null 2>&1 && "$tmp/t" >/dev/null 2>&1; then
        rm -rf "$tmp"
        return 0
    fi
    rm -rf "$tmp"
    return 1
}

TOOLCHAIN="${ENUMA_TOOLCHAIN:-${XDG_CACHE_HOME:-$HOME/.cache}/enuma-elish/toolchain}"
GFORTRAN_BIN=""

if [ "${MARDUK_FORTRAN:-auto}" = "nao" ] || [ "${MARDUK_SEM_FORTRAN:-}" = "1" ]; then
    echo "Fortran desligado por ambiente: raster em Rust"
    MARDUK_SEM_FORTRAN=1
    export MARDUK_SEM_FORTRAN
elif [ -n "${GFORTRAN:-}" ] && gfortran_ok "$GFORTRAN"; then
    GFORTRAN_BIN="$GFORTRAN"
elif command -v gfortran >/dev/null 2>&1 && gfortran_ok "$(command -v gfortran)"; then
    GFORTRAN_BIN=$(command -v gfortran)
elif gfortran_ok "$TOOLCHAIN/env/bin/gfortran"; then
    echo "gfortran portatil reaproveitado de $TOOLCHAIN/env"
    GFORTRAN_BIN="$TOOLCHAIN/env/bin/gfortran"
elif [ "$PERFIL" = "minimo" ] && [ "${MARDUK_FORTRAN:-auto}" != "obrigatorio" ]; then
    # Netbook de disco pequeno: baixar 200 MB de toolchain para um
    # raster de duas subrotinas nao cabe. Fallback Rust identico.
    echo "perfil minimo sem gfortran: raster em Rust, sem baixar toolchain"
    MARDUK_SEM_FORTRAN=1
    export MARDUK_SEM_FORTRAN
else
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64)  PLAT=linux-64 ;;
        Linux-aarch64) PLAT=linux-aarch64 ;;
        Darwin-x86_64) PLAT=osx-64 ;;
        Darwin-arm64)  PLAT=osx-arm64 ;;
        *)
            if [ "${MARDUK_FORTRAN:-auto}" = "obrigatorio" ]; then
                erro "sistema sem toolchain portatil automatica ($(uname -s) $(uname -m)) e MARDUK_FORTRAN=obrigatorio. Instale gfortran e rode de novo."
            fi
            echo "sem toolchain portatil para $(uname -s) $(uname -m): raster em Rust"
            MARDUK_SEM_FORTRAN=1
            export MARDUK_SEM_FORTRAN
            PLAT=""
            ;;
    esac
    if [ -n "$PLAT" ]; then
    echo "gfortran nao encontrado. Baixando toolchain portatil, sem sudo:"
    echo "  micromamba de https://micro.mamba.pm/api/micromamba/$PLAT/latest"
    echo "  gfortran do conda-forge, para $TOOLCHAIN"
    echo "  e um download grande, cerca de 200 MB no linux-64, uma vez so."
    mkdir -p "$TOOLCHAIN"
    if command -v curl >/dev/null 2>&1; then
        curl -Ls "https://micro.mamba.pm/api/micromamba/$PLAT/latest" | tar -xj -C "$TOOLCHAIN" bin/micromamba
    elif command -v wget >/dev/null 2>&1; then
        wget -qO- "https://micro.mamba.pm/api/micromamba/$PLAT/latest" | tar -xj -C "$TOOLCHAIN" bin/micromamba
    else
        erro "preciso de curl ou wget para baixar a toolchain portatil."
    fi
    MAMBA_ROOT_PREFIX="$TOOLCHAIN/mamba-root" "$TOOLCHAIN/bin/micromamba" create -y \
        -p "$TOOLCHAIN/env" -c conda-forge gfortran
    gfortran_ok "$TOOLCHAIN/env/bin/gfortran" || erro "gfortran portatil baixou mas nao passou no teste minimo."
    GFORTRAN_BIN="$TOOLCHAIN/env/bin/gfortran"
    fi
fi

# Se o gfortran e o portatil, o linker e o runtime precisam achar as
# bibliotecas dele, libgfortran incluida.
case "$GFORTRAN_BIN" in
    "$TOOLCHAIN"/*)
        LIBS="$TOOLCHAIN/env/lib"
        LIBRARY_PATH="$LIBS${LIBRARY_PATH:+:$LIBRARY_PATH}"
        export LIBRARY_PATH
        case "$(uname -s)" in
            Darwin)
                DYLD_LIBRARY_PATH="$LIBS${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"
                export DYLD_LIBRARY_PATH
                ;;
            *)
                LD_LIBRARY_PATH="$LIBS${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
                export LD_LIBRARY_PATH
                ;;
        esac
        if ! command -v ar >/dev/null 2>&1; then
            for candidato in "$TOOLCHAIN"/env/bin/*-ar; do
                if [ -x "$candidato" ]; then
                    AR="$candidato"
                    export AR
                    break
                fi
            done
        fi
        ;;
esac

if [ "$PERFIL" = "minimo" ]; then
    BIN_MARDUK="./target/minimo/marduk"
    echo "compilando o Marduk no perfil minimo, sem LTO, 1 job"
    CARGO_BUILD_JOBS=1 GFORTRAN="$GFORTRAN_BIN" cargo build --profile minimo
elif [ -n "$CARGO_JOBS" ]; then
    BIN_MARDUK="./target/release/marduk"
    echo "compilando o Marduk em release com $CARGO_JOBS jobs"
    CARGO_BUILD_JOBS="$CARGO_JOBS" GFORTRAN="$GFORTRAN_BIN" cargo build --release
else
    BIN_MARDUK="./target/release/marduk"
    echo "compilando o Marduk em release"
    GFORTRAN="$GFORTRAN_BIN" cargo build --release
fi

if [ "$MODO" = "gerar" ]; then
    if [ "$#" -eq 0 ]; then
        exec "$BIN_MARDUK" --semente 7 --dados dados/pesos.csv
    fi
    exec "$BIN_MARDUK" "$@"
fi

if [ "$MODO" = "interface" ]; then
    mkdir -p java/out
    "$JAVAC_BIN" $JAVAC_FLAGS -d java/out java/PreviewEditor.java java/Marduk.java
    exec "$JAVA_BIN" $JAVA_FLAGS -cp java/out Marduk
fi

"$BIN_MARDUK" --semente 7 --dados dados/pesos.csv

if [ "$MODO" = "smoke" ]; then
    echo "smoke ok: saida em saida/, manifesto em saida/manifesto.json"
    exit 0
fi

mkdir -p java/out
"$JAVAC_BIN" $JAVAC_FLAGS -d java/out java/PreviewEditor.java java/Marduk.java

# Preview abre direto: antes ele regenerava as amostras
# versionadas antes de abrir a janela, sem ninguem pedir.
if [ "$MODO" = "preview" ]; then
    exec "$JAVA_BIN" $JAVA_FLAGS -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl
fi

mkdir -p amostras
"$JAVA_BIN" $JAVA_FLAGS -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/cidade-rust.png
"$JAVA_BIN" $JAVA_FLAGS -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/centro-zigurate.png 2.6
"$JAVA_BIN" $JAVA_FLAGS -cp java/out PreviewEditor saida/cidade-lod1.obj saida/cidade-lod1.mtl --png amostras/cidade-lod1.png
"$JAVA_BIN" $JAVA_FLAGS -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/cidade-costas.png --costas
# Amostra com mundo: fixture no formato real do Enki, assentamentos
# espalhados, mapa com todos marcados e isometrico do mundo inteiro.
# Pasta temporaria propria, apagada no fim: a saida do mundo passa
# de 80 MB e nao fica largada no /tmp.
TMP_AMOSTRAS=$(mktemp -d "${TMPDIR:-/tmp}/marduk-amostras.XXXXXX")
trap 'rm -rf "$TMP_AMOSTRAS"' EXIT
FIXTURE="$TMP_AMOSTRAS/mundo-fixture.bin"
SAIDA_MUNDO="$TMP_AMOSTRAS/saida-mundo"
"$BIN_MARDUK" --fixture-enki "$FIXTURE"
"$BIN_MARDUK" --bin "$FIXTURE" --semente 7 --dados dados/pesos.csv \
    --saida "$SAIDA_MUNDO" >/dev/null
"$JAVA_BIN" $JAVA_FLAGS -cp java/out Marduk --mapa-png "$FIXTURE" \
    "$SAIDA_MUNDO/manifesto.json" amostras/mapa-mundo.png
"$JAVA_BIN" $JAVA_FLAGS -cp java/out Marduk --iso-png "$SAIDA_MUNDO/cidade.obj" \
    "$SAIDA_MUNDO/cidade.mtl" amostras/cidade-mundo.png
"$JAVA_BIN" $JAVA_FLAGS -Djava.awt.headless=true -cp java/out Marduk \
    --interface-png amostras/interface.png 1280 820
echo "amostras regeneradas em amostras/"
