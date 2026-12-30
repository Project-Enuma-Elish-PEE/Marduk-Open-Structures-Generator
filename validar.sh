#!/bin/sh
# Smoke do Marduk com determinismo e garantias do manifesto conferidas.
# Uso: ./validar.sh
# Roda o binario duas vezes na mesma semente e compara hash de malha e
# de dados entre execucoes, alem das garantias que o EET pode cobrar:
# deterministico, transposicao zero, todo mundo conectado, casa unica
# e malha sem degenerada nem face duplicada. Depois gera um mundo
# fixture pequeno no formato real do Enki pelo proprio binario, assenta
# os assentamentos nele duas vezes e confere coordenadas mundo_enki,
# quantidade e tipos variados, grupos OBJ nos dois LODs, soma dos
# assentamentos igual ao total, centro da capital dentro do mundo,
# bbox do OBJ, nucleos, centro manual da capital com lote rejeitado
# pelo rio e erro limpo em bin invalido. Java compila a
# interface e renderiza mapa e isometrico se houver JDK 17 ou maior;
# sem Java, avisa e segue.
set -eu
cd "$(dirname "$0")"

./run.sh smoke >/dev/null
cp saida/manifesto.json /tmp/marduk-manifesto-1.json
./target/release/marduk --semente 7 --dados dados/pesos.csv >/dev/null
cp saida/manifesto.json /tmp/marduk-manifesto-2.json

# Primeira ocorrencia do campo: o array de assentamentos repete nomes
# como objetos e casas, e o total do manifesto vem antes dele.
campo() {
    grep -o "\"$1\":\(true\|false\|\"[^\"]*\"\|[0-9][0-9]*\)" "$2" \
        | head -n 1 | sed 's/^"[^"]*"://'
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
         saida/manifesto.json saida/validacao.csv saida/limpeza-arvores.csv; do
    [ -s "$f" ] || falha "saida faltando ou vazia: $f"
done
magia=$(head -c 8 saida/cidade.bin)
[ "$magia" = "MARDUK03" ] || falha "magia do binario errada: $magia"
echo "saida ok: OBJ, MTL, binario MARDUK03, manifesto e validacao"
[ "$(campo coordenadas saida/manifesto.json)" = '"local"' ] \
    || falha "sem bin, coordenadas deviam ser locais"
[ "$(campo quantidade_assentamentos saida/manifesto.json)" = "1" ] \
    || falha "sem bin, devia ser uma cidade local so"

# Assentamentos num mundo do Enki: fixture gerada pelo proprio
# binario no formato real, duas geracoes para determinismo.
FIXTURE=/tmp/marduk-mundo-fixture.bin
MUNDO1=/tmp/marduk-saida-mundo1
MUNDO2=/tmp/marduk-saida-mundo2
./target/release/marduk --fixture-enki "$FIXTURE" 2>/dev/null
./target/release/marduk --bin "$FIXTURE" --semente 7 --dados dados/pesos.csv \
    --estilo costeiro --nucleos 1/2 --saida "$MUNDO1" >/dev/null 2>&1
./target/release/marduk --bin "$FIXTURE" --semente 7 --dados dados/pesos.csv \
    --estilo costeiro --nucleos 1/2 --saida "$MUNDO2" >/dev/null 2>&1
MANIFESTO_MUNDO="$MUNDO1/manifesto.json"
[ "$(campo coordenadas "$MANIFESTO_MUNDO")" = '"mundo_enki"' ] \
    || falha "com bin, coordenadas deviam ser mundo_enki"
for c in centro_mundo_x centro_mundo_z cota_base_m mundo_arquivo mundo_chave \
         mundo_grade mundo_m mar_m estilo nucleos_aplicados nucleos_total \
         lotes_rejeitados_terreno; do
    [ -n "$(campo "$c" "$MANIFESTO_MUNDO")" ] || falha "manifesto do mundo sem campo $c"
done
[ "$(campo hash_malha "$MANIFESTO_MUNDO")" = "$(campo hash_malha "$MUNDO2/manifesto.json")" ] \
    || falha "cidade no mundo nao deterministica entre execucoes"
[ "$(campo deterministico "$MANIFESTO_MUNDO")" = "true" ] \
    || falha "manifesto do mundo diz nao deterministico"
[ "$(campo maior_transposicao_m2 "$MANIFESTO_MUNDO")" = "0" ] \
    || falha "transposicao maior que zero nos assentamentos do mundo"
[ "$(campo conectados "$MANIFESTO_MUNDO")" = "$(campo total_conectividade "$MANIFESTO_MUNDO")" ] \
    || falha "objeto desconectado nos assentamentos do mundo"
[ "$(campo casas "$MANIFESTO_MUNDO")" = "$(campo casas_unicas "$MANIFESTO_MUNDO")" ] \
    || falha "casa repetida nos assentamentos do mundo"
QUANTIDADE=$(campo quantidade_assentamentos "$MANIFESTO_MUNDO")
[ "$QUANTIDADE" -ge 6 ] \
    || falha "fixture de 4096 m devia ter 6 ou mais assentamentos, tem $QUANTIDADE"
for tipo in capital cidade vila aldeia povoado; do
    grep -q "\"tipo\":\"$tipo\"" "$MANIFESTO_MUNDO" \
        || falha "manifesto do mundo sem assentamento do tipo $tipo"
done
grep -q '"assentamentos":\[{"nome":"[^"]*","tipo":"capital"' "$MANIFESTO_MUNDO" \
    || falha "primeiro assentamento do manifesto nao e a capital"
# Soma de objetos e casas dos assentamentos igual ao total do manifesto.
for c in objetos casas; do
    soma=$(grep -o "\"$c\":[0-9]*" "$MANIFESTO_MUNDO" | cut -d: -f2 \
        | awk 'NR > 1 { s += $1 } END { print s + 0 }')
    [ "$soma" = "$(campo "$c" "$MANIFESTO_MUNDO")" ] \
        || falha "soma de $c dos assentamentos $soma difere do total $(campo "$c" "$MANIFESTO_MUNDO")"
done
# Um grupo OBJ por assentamento, mesma ordem nos dois LODs.
grep '^o assentamento_' "$MUNDO1/cidade.obj" > /tmp/marduk-grupos-lod0.txt
grep '^o assentamento_' "$MUNDO1/cidade-lod1.obj" > /tmp/marduk-grupos-lod1.txt
[ "$(wc -l < /tmp/marduk-grupos-lod0.txt)" -eq "$QUANTIDADE" ] \
    || falha "grupos OBJ do LOD0 nao batem com a quantidade de assentamentos"
cmp -s /tmp/marduk-grupos-lod0.txt /tmp/marduk-grupos-lod1.txt \
    || falha "grupos OBJ diferem entre LOD0 e LOD1"
grep '^o caminho_' "$MUNDO1/cidade.obj" > /tmp/marduk-caminhos-lod0.txt
grep '^o caminho_' "$MUNDO1/cidade-lod1.obj" > /tmp/marduk-caminhos-lod1.txt
cmp -s /tmp/marduk-caminhos-lod0.txt /tmp/marduk-caminhos-lod1.txt \
    || falha "grupos de caminho diferem entre LOD0 e LOD1"
[ "$(wc -l < /tmp/marduk-caminhos-lod0.txt)" -ge $((QUANTIDADE - 1)) ] \
    || falha "rede de caminhos nao liga todos os assentamentos"
head -n 1 /tmp/marduk-grupos-lod0.txt | grep -q '^o assentamento_0_capital$' \
    || falha "primeiro grupo OBJ nao e a capital"
CENTRO_X=$(campo centro_mundo_x "$MANIFESTO_MUNDO")
CENTRO_Z=$(campo centro_mundo_z "$MANIFESTO_MUNDO")
MUNDO_M=$(campo mundo_m "$MANIFESTO_MUNDO")
awk -v x="$CENTRO_X" -v z="$CENTRO_Z" -v m="$MUNDO_M" \
    'BEGIN { exit !(x > 160 && z > 160 && x < m - 160 && z < m - 160) }' \
    || falha "centro $CENTRO_X,$CENTRO_Z fora da faixa util do mundo de $MUNDO_M m"
awk -v m="$MUNDO_M" '$1 == "v" {
        if (minx == "" || $2 < minx) minx = $2; if ($2 > maxx) maxx = $2
        if (minz == "" || $4 < minz) minz = $4; if ($4 > maxz) maxz = $4
    } END { exit !(minx >= 0 && minz >= 0 && maxx <= m && maxz <= m) }' \
    "$MUNDO1/cidade.obj" \
    || falha "bbox do OBJ fora das coordenadas do mundo"
APLICADOS=$(campo nucleos_aplicados "$MANIFESTO_MUNDO")
TOTAL_NUCLEOS=$(campo nucleos_total "$MANIFESTO_MUNDO")
[ "$APLICADOS" -ge 1 ] && [ "$APLICADOS" -le "$TOTAL_NUCLEOS" ] \
    || falha "nucleos aplicados $APLICADOS fora de 1..$TOTAL_NUCLEOS"
if [ "$TOTAL_NUCLEOS" -ge 2 ]; then
    [ "$APLICADOS" -eq $((TOTAL_NUCLEOS / 2)) ] \
        || falha "nucleos 1/2 devia aplicar $((TOTAL_NUCLEOS / 2)) de $TOTAL_NUCLEOS, aplicou $APLICADOS"
fi
# Estilo muda a paleta de verdade: telhado costeiro nao e o local.
K_LOCAL=$(grep -A1 'newmtl telhado' saida/cidade.mtl | tail -n 1)
K_COSTEIRO=$(grep -A1 'newmtl telhado' "$MUNDO1/cidade.mtl" | tail -n 1)
[ "$K_LOCAL" != "$K_COSTEIRO" ] || falha "estilo costeiro nao mudou a paleta"
echo "mundo ok: $QUANTIDADE assentamentos, capital em $CENTRO_X,$CENTRO_Z de $MUNDO_M m, cota $(campo cota_base_m "$MANIFESTO_MUNDO") m, nucleos $APLICADOS de $TOTAL_NUCLEOS, rejeitados $(campo lotes_rejeitados_terreno "$MANIFESTO_MUNDO")"
# Escala humana, sitio perto de agua, corrego ligado e sem disco de
# grama sobre o terreno do Enki.
grep -q '"porta_m":2.4' "$MANIFESTO_MUNDO" || falha "manifesto sem porta humana de 2,4 m"
grep -q '"casa_dois_andares_m":\[8.0,9.4\]' "$MANIFESTO_MUNDO" \
    || falha "manifesto sem casa de dois andares em escala humana"
DIST_AGUA=$(grep -o '"distancia_agua_m":[0-9.]*' "$MANIFESTO_MUNDO" | head -n 1 | cut -d: -f2)
[ -n "$DIST_AGUA" ] || falha "capital sem distancia da agua"
awk -v d="$DIST_AGUA" 'BEGIN { exit !(d <= 900) }' \
    || falha "capital longe da agua: $DIST_AGUA m"
grep -q '"raio_m":400.000' "$MANIFESTO_MUNDO" || falha "capital sem raio proporcional de 400 m"
if ! grep -q '"corrego_ligado":true' "$MANIFESTO_MUNDO"; then
    grep -q '"rio_natural":true' "$MANIFESTO_MUNDO" \
        || falha "sem corrego ligado e sem rio natural suprimindo o corrego"
fi
grep -q '"todos_ligados":true' "$MANIFESTO_MUNDO" \
    || falha "rede de caminhos nao ligou todos os assentamentos"
grep -q '"depth":0' "$MANIFESTO_MUNDO" || falha "capital sem depth 0 na rede"
if grep -q '"depth":-1' "$MANIFESTO_MUNDO"; then
    falha "assentamento ficou em depth -1 fora da rede"
fi
LIGACOES=$(campo ligacoes "$MANIFESTO_MUNDO")
[ "$LIGACOES" -ge $((QUANTIDADE - 1)) ] \
    || falha "ligacoes $LIGACOES abaixo de assentamentos menos um"
PONTES=$(campo pontes_estruturais "$MANIFESTO_MUNDO")
[ "$PONTES" -ge 1 ] || falha "nenhuma ponte estrutural sobre agua na fixture"
for campo_ponte in vao_m largura_m altura_viga_m pilastras \
        espacamento_pilastra_m largura_pilastra_m guarda_corpo_m; do
    grep -q "\"$campo_ponte\":" "$MANIFESTO_MUNDO" \
        || falha "ponte sem dimensionamento $campo_ponte no manifesto"
done
grep -q '"grade_agua_muralha":true' "$MANIFESTO_MUNDO" \
    || falha "capital sem grade de agua na base da muralha"
grep -q '"margem_casa_borda_m":42.0' "$MANIFESTO_MUNDO" \
    || falha "casa sem margem declarada da borda"
[ -s "$MUNDO1/limpeza-arvores.csv" ] \
    || falha "limpeza-arvores.csv faltando no mundo"
ZONAS=$(campo zonas_limpeza_arvores "$MANIFESTO_MUNDO")
LINHAS_ZONAS=$(($(wc -l < "$MUNDO1/limpeza-arvores.csv") - 1))
[ "$ZONAS" -eq "$LINHAS_ZONAS" ] \
    || falha "zonas de limpeza $ZONAS contra $LINHAS_ZONAS linhas do CSV"
echo "rede ok: $LIGACOES ligacoes em raiz, $PONTES ponte estrutural, $ZONAS zonas de limpeza de arvore"
if grep -q '^usemtl grama$' "$MUNDO1/cidade.obj"; then
    falha "disco de grama sobre o terreno do Enki voltou"
fi
grep -q '"quadra_m":30.0' "$MANIFESTO_MUNDO" || falha "manifesto sem quadra proporcional de 30 m"
grep -q '"rua_m":7.0' "$MANIFESTO_MUNDO" || falha "manifesto sem rua de 7 m"
if grep -q '^usemtl areia$' saida/cidade.obj && grep -A1 'newmtl areia' saida/cidade.mtl | grep -q '0.941 0.824 0.549'; then falha "areia clara antiga estourou branco"; fi
echo "escala e agua ok: capital a $DIST_AGUA m da agua, corrego ligado, sem disco de grama"

# Centro manual da capital em cima do rio da fixture: lote rejeitado
# pelo terreno tem que aparecer contado, o centro tem que ser o pedido
# e os demais assentamentos seguem espalhados pelo mundo.
./target/release/marduk --bin "$FIXTURE" --centro 2500,2048 \
    --saida /tmp/marduk-saida-rio >/dev/null 2>&1
[ "$(campo centro_mundo_x /tmp/marduk-saida-rio/manifesto.json)" = "2500" ] \
    || falha "centro manual da capital nao foi respeitado"
grep -q '"tipo":"capital","terreno":"[^"]*","centro_mundo_x":2500' \
    /tmp/marduk-saida-rio/manifesto.json \
    || falha "capital do manifesto nao esta no centro manual"
[ "$(campo quantidade_assentamentos /tmp/marduk-saida-rio/manifesto.json)" -ge 6 ] \
    || falha "centro manual devia manter os demais assentamentos"
REJEITADOS_RIO=$(campo lotes_rejeitados_terreno /tmp/marduk-saida-rio/manifesto.json)
[ "$REJEITADOS_RIO" -gt 0 ] \
    || falha "centro no rio devia rejeitar lote pelo terreno"
echo "centro manual ok: capital em 2500,2048 com $REJEITADOS_RIO lotes rejeitados pelo terreno"
# Capital longe do rio natural: corrego artificial volta e liga na fonte.
./target/release/marduk --bin "$FIXTURE" --centro 1200,3200 \
    --saida /tmp/marduk-saida-corrego >/dev/null 2>&1
grep -q '"corrego_ligado":true' /tmp/marduk-saida-corrego/manifesto.json \
    || falha "capital longe do rio devia ter corrego ligado a fonte"
echo "corrego ok: longe do rio natural o corrego artificial liga na fonte"

# Bin invalido: erro limpo, codigo nonzero, sem panic.
printf 'lixo' > /tmp/marduk-lixo.bin
if ./target/release/marduk --bin /tmp/marduk-lixo.bin \
        --saida /tmp/marduk-saida-lixo >/tmp/marduk-lixo.log 2>&1; then
    falha "bin invalido devia falhar"
fi
grep -q "panicked" /tmp/marduk-lixo.log && falha "bin invalido deu panic"
echo "bin invalido ok: erro limpo sem panic"

JAVA_BIN=java
JAVAC_BIN=javac
if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ]; then
    JAVA_BIN="$JAVA_HOME/bin/java"
    JAVAC_BIN="$JAVA_HOME/bin/javac"
fi
if command -v "$JAVAC_BIN" >/dev/null 2>&1 && command -v "$JAVA_BIN" >/dev/null 2>&1; then
    mkdir -p java/out
    "$JAVAC_BIN" -d java/out java/PreviewEditor.java java/Marduk.java
    "$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png /tmp/marduk-validacao.png
    [ -s /tmp/marduk-validacao.png ] || falha "preview Java nao renderizou"
    "$JAVA_BIN" -cp java/out Marduk --mapa-png "$FIXTURE" \
        "$MANIFESTO_MUNDO" /tmp/marduk-mapa-validacao.png
    [ -s /tmp/marduk-mapa-validacao.png ] || falha "mapa Java nao renderizou"
    "$JAVA_BIN" -cp java/out Marduk --iso-png "$MUNDO1/cidade.obj" \
        "$MUNDO1/cidade.mtl" /tmp/marduk-iso-validacao.png
    [ -s /tmp/marduk-iso-validacao.png ] || falha "isometrico Java nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png /tmp/marduk-interface-validacao.png 1280 820
    [ -s /tmp/marduk-interface-validacao.png ] || falha "interface Java nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png /tmp/marduk-interface-minima.png 1020 680
    [ -s /tmp/marduk-interface-minima.png ] || falha "interface minima nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png /tmp/marduk-interface-estreita.png 800 600
    [ -s /tmp/marduk-interface-estreita.png ] || falha "interface estreita nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk --teste-interface \
        || falha "autoteste da interface falhou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out PreviewEditor \
        saida/cidade.obj saida/cidade.mtl \
        --janela-png /tmp/marduk-preview-janela.png 920 620
    [ -s /tmp/marduk-preview-janela.png ] || falha "janela do preview nao renderizou"
    echo "java ok: interface compila, renderiza em tres tamanhos e passa no autoteste, mapa, isometrico e preview renderizam"
else
    echo "java nao encontrado, preview nao conferido nesta maquina"
fi

echo "validacao do Marduk ok"
cat saida/manifesto.json
