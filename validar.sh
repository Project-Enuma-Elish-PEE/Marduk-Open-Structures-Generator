#!/bin/sh
# Smoke do Marduk com determinismo e garantias do manifesto conferidas.
# Uso: ./validar.sh
# Roda o binario duas vezes na mesma semente e compara hash de malha e
# de dados entre execucoes, alem das garantias que o EET pode cobrar:
# deterministico, transposicao zero, todo mundo conectado, casa unica
# e malha sem degenerada nem face duplicada. Java compila e renderiza
# uma amostra se houver JDK 17 ou maior; sem Java, avisa e segue.
set -eu
cd "$(dirname "$0")"

./run.sh smoke >/dev/null
cp saida/manifesto.json /tmp/marduk-manifesto-1.json
./target/release/marduk --semente 7 --dados dados/pesos.csv >/dev/null
cp saida/manifesto.json /tmp/marduk-manifesto-2.json

campo() {
    sed -n "s/.*\"$1\":\\(true\\|false\\|\"[^\"]*\"\\|[0-9][0-9]*\\).*/\\1/p" "$2" | head -n 1
}
falha() {
    echo "FALHA: $*" >&2
    exit 1
}

for c in hash_malha hash_dados objetos casas casas_unicas triangulos triangulos_lod1; do
    a=$(campo "$c" /tmp/marduk-manifesto-1.json)
    b=$(campo "$c" /tmp/marduk-manifesto-2.json)
    [ -n "$a" ] && [ "$a" = "$b" ] || falha "campo $c difere entre execucoes: $a contra $b"
done
echo "determinismo entre execucoes ok: hash_malha $(campo hash_malha saida/manifesto.json)"

[ "$(campo deterministico saida/manifesto.json)" = "true" ] || falha "manifesto diz nao deterministico"
[ "$(campo maior_transposicao_m2 saida/manifesto.json)" = "0" ] || falha "transposicao maior que zero"
[ "$(campo conectados saida/manifesto.json)" = "$(campo total_conectividade saida/manifesto.json)" ] \
    || falha "objeto desconectado no grafo"
[ "$(campo casas saida/manifesto.json)" = "$(campo casas_unicas saida/manifesto.json)" ] \
    || falha "casa repetida"
[ "$(campo degeneradas saida/manifesto.json)" = "0" ] || falha "face degenerada na malha"
[ "$(campo faces_duplicadas saida/manifesto.json)" = "0" ] || falha "face duplicada na malha"
echo "garantias ok: transposicao 0, conectados $(campo conectados saida/manifesto.json) de $(campo total_conectividade saida/manifesto.json), casas unicas $(campo casas_unicas saida/manifesto.json)"

for f in saida/cidade.obj saida/cidade.mtl saida/cidade.bin \
         saida/cidade-lod1.obj saida/cidade-lod1.mtl saida/cidade-lod1.bin \
         saida/manifesto.json saida/validacao.csv; do
    [ -s "$f" ] || falha "saida faltando ou vazia: $f"
done
magia=$(head -c 8 saida/cidade.bin)
[ "$magia" = "MARDUK03" ] || falha "magia do binario errada: $magia"
echo "saida ok: OBJ, MTL, binario MARDUK03, manifesto e validacao"

JAVA_BIN=java
JAVAC_BIN=javac
if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ]; then
    JAVA_BIN="$JAVA_HOME/bin/java"
    JAVAC_BIN="$JAVA_HOME/bin/javac"
fi
if command -v "$JAVAC_BIN" >/dev/null 2>&1 && command -v "$JAVA_BIN" >/dev/null 2>&1; then
    mkdir -p java/out
    "$JAVAC_BIN" -d java/out java/PreviewEditor.java
    "$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png /tmp/marduk-validacao.png
    [ -s /tmp/marduk-validacao.png ] || falha "preview Java nao renderizou"
    echo "java ok: PreviewEditor compila e renderiza"
else
    echo "java nao encontrado, preview nao conferido nesta maquina"
fi

echo "validacao do Marduk ok"
cat saida/manifesto.json
