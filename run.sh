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
# Detecta Rust, Java 17 ou maior e gfortran, como na Ishtar. Java
# vem de JAVA_HOME, ENUMA_JDK, PATH ou do JDK compartilhado em
# ~/.cache/enuma-elish/jdk-env. Se faltar gfortran, baixa uma
# toolchain portatil para a pasta do usuario, sem sudo e sem tocar
# no sistema, e reusa nas proximas vezes. A mesma toolchain serve
# para Ishtar e EET. Para mudar o lugar, aponte ENUMA_TOOLCHAIN
# para outra pasta.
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

# Rust: PATH ou instalacao padrao do rustup.
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
    export PATH
fi
command -v cargo >/dev/null 2>&1 || erro "cargo nao encontrado. Instale o Rust com rustup: https://rustup.rs"

# Java 17 ou maior, so para interface, amostras e preview. CLI e smoke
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
        versao=$("$teste_java" -version 2>&1 | head -n 1 \
            | sed -E 's/.*version "([0-9]+).*/\1/')
        case "$versao" in
            ''|*[!0-9]*) continue ;;
        esac
        if [ "$versao" -ge 17 ]; then
            JAVA_BIN="$teste_java"
            JAVAC_BIN="$teste_javac"
            return 0
        fi
    done
    return 1
}
case "$MODO" in
    interface|amostras|preview)
        java_ok || erro "Java 17 ou maior nao encontrado (java e javac). Instale um JDK 17+ ou aponte JAVA_HOME. Para gerar sem Java: ./run.sh gerar ou ./run.sh smoke"
        ;;
esac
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

if [ -n "${GFORTRAN:-}" ] && gfortran_ok "$GFORTRAN"; then
    GFORTRAN_BIN="$GFORTRAN"
elif command -v gfortran >/dev/null 2>&1 && gfortran_ok "$(command -v gfortran)"; then
    GFORTRAN_BIN=$(command -v gfortran)
elif gfortran_ok "$TOOLCHAIN/env/bin/gfortran"; then
    echo "gfortran portatil reaproveitado de $TOOLCHAIN/env"
    GFORTRAN_BIN="$TOOLCHAIN/env/bin/gfortran"
else
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64)  PLAT=linux-64 ;;
        Linux-aarch64) PLAT=linux-aarch64 ;;
        Darwin-x86_64) PLAT=osx-64 ;;
        Darwin-arm64)  PLAT=osx-arm64 ;;
        *) erro "sistema sem toolchain portatil automatica ($(uname -s) $(uname -m)). Instale gfortran e rode de novo, ou use WSL no Windows." ;;
    esac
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

echo "compilando o Marduk em release com $GFORTRAN_BIN"
GFORTRAN="$GFORTRAN_BIN" cargo build --release

if [ "$MODO" = "gerar" ]; then
    if [ "$#" -eq 0 ]; then
        exec ./target/release/marduk --semente 7 --dados dados/pesos.csv
    fi
    exec ./target/release/marduk "$@"
fi

if [ "$MODO" = "interface" ]; then
    mkdir -p java/out
    "$JAVAC_BIN" -d java/out java/PreviewEditor.java java/Marduk.java
    exec "$JAVA_BIN" -cp java/out Marduk
fi

./target/release/marduk --semente 7 --dados dados/pesos.csv

if [ "$MODO" = "smoke" ]; then
    echo "smoke ok: saida em saida/, manifesto em saida/manifesto.json"
    exit 0
fi

mkdir -p java/out
"$JAVAC_BIN" -d java/out java/PreviewEditor.java java/Marduk.java

# Preview abre direto: antes ele regenerava as amostras
# versionadas antes de abrir a janela, sem ninguem pedir.
if [ "$MODO" = "preview" ]; then
    exec "$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl
fi

mkdir -p amostras
"$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/cidade-rust.png
"$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/centro-zigurate.png 2.6
"$JAVA_BIN" -cp java/out PreviewEditor saida/cidade-lod1.obj saida/cidade-lod1.mtl --png amostras/cidade-lod1.png
"$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png amostras/cidade-costas.png --costas
# Amostra com mundo: fixture no formato real do Enki, assentamentos
# espalhados, mapa com todos marcados e isometrico do mundo inteiro.
# Pasta temporaria propria, apagada no fim: a saida do mundo passa
# de 80 MB e nao fica largada no /tmp.
TMP_AMOSTRAS=$(mktemp -d "${TMPDIR:-/tmp}/marduk-amostras.XXXXXX")
trap 'rm -rf "$TMP_AMOSTRAS"' EXIT
FIXTURE="$TMP_AMOSTRAS/mundo-fixture.bin"
SAIDA_MUNDO="$TMP_AMOSTRAS/saida-mundo"
./target/release/marduk --fixture-enki "$FIXTURE"
./target/release/marduk --bin "$FIXTURE" --semente 7 --dados dados/pesos.csv \
    --saida "$SAIDA_MUNDO" >/dev/null
"$JAVA_BIN" -cp java/out Marduk --mapa-png "$FIXTURE" \
    "$SAIDA_MUNDO/manifesto.json" amostras/mapa-mundo.png
"$JAVA_BIN" -cp java/out Marduk --iso-png "$SAIDA_MUNDO/cidade.obj" \
    "$SAIDA_MUNDO/cidade.mtl" amostras/cidade-mundo.png
"$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
    --interface-png amostras/interface.png 1280 820
echo "amostras regeneradas em amostras/"
