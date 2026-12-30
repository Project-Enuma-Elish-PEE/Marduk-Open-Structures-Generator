#!/bin/sh
# Smoke do Marduk com determinismo e garantias do manifesto conferidas.
# Uso: ./validar.sh
# Roda o binario duas vezes na mesma semente e compara hash de malha e
# de dados entre execucoes, alem das garantias que o EET pode cobrar:
# deterministico, transposicao zero, todo mundo conectado, casa, vao,
# telhado e tenda unicos, instancias de qualidade presentes, orcamento
# de triangulos da fase e malha sem degenerada nem face duplicada. Depois gera um mundo
# fixture pequeno no formato real do Enki pelo proprio binario, assenta
# os assentamentos nele duas vezes e confere coordenadas mundo_enki,
# quantidade e tipos variados, grupos OBJ nos dois LODs, soma dos
# assentamentos igual ao total, centro da capital dentro do mundo,
# bbox do OBJ, nucleos, centro manual da capital com lote rejeitado
# pelo rio, erro limpo em bin invalido e em pesos fracionarios, e
# cargo test do motor, perfil minimo na fixture, precedencia de
# perfil, fallback sem Fortran com hash igual. Java compila a
# interface e renderiza mapa e
# isometrico se houver JDK 17 ou maior no JAVA_HOME, no PATH ou no
# cache compartilhado enuma-elish; sem Java, avisa e segue. Saidas
# numa pasta temporaria propria, apagada no sucesso.
set -eu
cd "$(dirname "$0")"

# Saidas da validacao numa pasta temporaria propria, apagada no
# sucesso: quatro geracoes de mundo somam centenas de MB e o /tmp
# fixo enchia em maquina com tmpfs pequeno. Na falha a pasta fica,
# para olhar o que quebrou.
TMP_VALIDAR=$(mktemp -d "${TMPDIR:-/tmp}/marduk-validar.XXXXXX")
LIMPAR_TMP=1
trap 'if [ "$LIMPAR_TMP" = "1" ]; then rm -rf "$TMP_VALIDAR"; fi' EXIT

./run.sh smoke >/dev/null
cp saida/manifesto.json "$TMP_VALIDAR/manifesto-1.json"
./target/release/marduk --semente 7 --dados dados/pesos.csv >/dev/null
cp saida/manifesto.json "$TMP_VALIDAR/manifesto-2.json"

# Primeira ocorrencia do campo: o array de assentamentos repete nomes
# como objetos e casas, e o total do manifesto vem antes dele.
campo() {
    grep -o "\"$1\":\(true\|false\|\"[^\"]*\"\|[0-9][0-9]*\)" "$2" \
        | head -n 1 | sed 's/^"[^"]*"://'
}
falha() {
    LIMPAR_TMP=0
    echo "FALHA: $*" >&2
    echo "saidas da validacao guardadas em $TMP_VALIDAR" >&2
    exit 1
}

for c in hash_malha hash_dados objetos casas casas_unicas vaos vaos_unicos \
        telhados telhados_unicos tendas tendas_unicas triangulos triangulos_lod1; do
    a=$(campo "$c" "$TMP_VALIDAR/manifesto-1.json")
    b=$(campo "$c" "$TMP_VALIDAR/manifesto-2.json")
    [ -n "$a" ] && [ "$a" = "$b" ] || falha "campo $c difere entre execucoes: $a contra $b"
done
echo "determinismo entre execucoes ok: hash_malha $(campo hash_malha saida/manifesto.json)"

# Fase de qualidade arquitetonica: vao, telhado e tenda sao unicos
# por registro quantizado, nao por esperanca de sorteio continuo.
# Instancia logica tem que existir no manifesto e torre adaptativa,
# conectiva e passarela tem que fechar uma a uma. Orcamento e teto
# medido com folga curta: qualidade nova nao entra estourando a fase.
conferir_qualidade() {
    manifesto=$1; rotulo=$2; teto_lod0=$3; teto_lod1=$4
    for par in "vaos vaos_unicos" "telhados telhados_unicos" "tendas tendas_unicas"; do
        set -- $par
        [ "$(campo "$1" "$manifesto")" = "$(campo "$2" "$manifesto")" ] \
            || falha "$rotulo com $1 repetido: $(campo "$1" "$manifesto") contra $(campo "$2" "$manifesto") unicos"
        [ "$(campo "$1" "$manifesto")" -gt 0 ] || falha "$rotulo sem $1"
    done
    for instancia in parede_espessa porta_procedural folha_porta \
            janela_procedural piso_interior divisoria_interior \
            escada_interior telhado_proprio tenda_detalhada meio_fio_rua \
            torre_adaptativa torre_conectiva passarela_torre caminho_ronda; do
        valor=$(campo "$instancia" "$manifesto")
        [ -n "$valor" ] && [ "$valor" -gt 0 ] \
            || falha "$rotulo sem instancia $instancia"
    done
    [ "$(campo torre_adaptativa "$manifesto")" = "$(campo torre_conectiva "$manifesto")" ] \
        || falha "$rotulo com torre adaptativa sem ligacao"
    [ "$(campo torre_conectiva "$manifesto")" = "$(campo passarela_torre "$manifesto")" ] \
        || falha "$rotulo com torre conectiva sem passarela"
    [ "$(campo triangulos "$manifesto")" -le "$teto_lod0" ] \
        || falha "$rotulo estourou orcamento LOD0: $(campo triangulos "$manifesto") acima de $teto_lod0"
    [ "$(campo triangulos_lod1 "$manifesto")" -le "$teto_lod1" ] \
        || falha "$rotulo estourou orcamento LOD1: $(campo triangulos_lod1 "$manifesto") acima de $teto_lod1"
    echo "qualidade $rotulo ok: vaos $(campo vaos "$manifesto") unicos, telhados $(campo telhados "$manifesto") unicos, tendas $(campo tendas "$manifesto") unicas, triangulos $(campo triangulos "$manifesto") e LOD1 $(campo triangulos_lod1 "$manifesto")"
}

# Disposicao: nenhuma construcao dentro da faixa de protecao da
# margem, menor distancia medida da pegada a margem de pelo menos
# 15 m e casa longe da borda com margem medida, nao so declarada.
conferir_disposicao() {
    manifesto=$1; rotulo=$2
    if grep -Eq '"construcoes_na_faixa_margem":[1-9]' "$manifesto"; then
        falha "$rotulo com construcao dentro da faixa de protecao da margem"
    fi
    grep -q '"faixa_protecao_margem_m":15.0' "$manifesto" \
        || falha "$rotulo sem faixa de protecao de 15 m declarada"
    grep -Eo '"menor_distancia_margem_m":[0-9]+(\.[0-9]+)?' "$manifesto" \
        | cut -d: -f2 | awk '$1 < 15 { ruim=1 } END { exit ruim }' \
        || falha "$rotulo com construcao a menos de 15 m da margem"
    grep -Eo '"menor_margem_casa_borda_m":[0-9]+(\.[0-9]+)?' "$manifesto" \
        | cut -d: -f2 | awk '$1 < 20 { ruim=1 } END { exit ruim }' \
        || falha "$rotulo com casa colada na borda"
    echo "disposicao $rotulo ok: faixa de 15 m livre, casa longe da borda"
}

[ "$(campo deterministico saida/manifesto.json)" = "true" ] || falha "manifesto diz nao deterministico"
[ "$(campo maior_transposicao_m2 saida/manifesto.json)" = "0" ] || falha "transposicao maior que zero"
[ "$(campo conectados saida/manifesto.json)" = "$(campo total_conectividade saida/manifesto.json)" ] \
    || falha "objeto desconectado no grafo"
[ "$(campo casas saida/manifesto.json)" = "$(campo casas_unicas saida/manifesto.json)" ] \
    || falha "casa repetida"
[ "$(campo rotas_pedestre_testadas saida/manifesto.json)" = "$(campo conectados saida/manifesto.json)" ] \
    || falha "rota de pedestre nao testada para todo conectado"
[ "$(campo cruzamentos_pedestre_construcao saida/manifesto.json)" = "0" ] \
    || falha "rota de pedestre atravessando construcao"
[ "$(campo degeneradas saida/manifesto.json)" = "0" ] || falha "face degenerada na malha"
[ "$(campo faces_duplicadas saida/manifesto.json)" = "0" ] || falha "face duplicada na malha"
echo "garantias ok: transposicao 0, conectados $(campo conectados saida/manifesto.json) de $(campo total_conectividade saida/manifesto.json), casas unicas $(campo casas_unicas saida/manifesto.json)"
conferir_qualidade saida/manifesto.json local 560000 210000
conferir_disposicao saida/manifesto.json local
grep -q '"canal_ativo":true' saida/manifesto.json     || falha "capital local sem canal ativo"
[ "$(campo grades_agua_muralha saida/manifesto.json)" -eq 2 ]     || falha "capital local sem as duas grades do canal na muralha"
grep -q ',40.000,' saida/limpeza-arvores.csv     || falha "limpeza do canal sem largura cobrindo avenida de margem"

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
FIXTURE="$TMP_VALIDAR/mundo-fixture.bin"
MUNDO1="$TMP_VALIDAR/saida-mundo1"
MUNDO2="$TMP_VALIDAR/saida-mundo2"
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
[ "$(campo rotas_pedestre_testadas "$MANIFESTO_MUNDO")" = "$(campo conectados "$MANIFESTO_MUNDO")" ] \
    || falha "rota de pedestre do mundo nao testada para todo conectado"
[ "$(campo cruzamentos_pedestre_construcao "$MANIFESTO_MUNDO")" = "0" ] \
    || falha "rota de pedestre do mundo atravessando construcao"
conferir_qualidade "$MANIFESTO_MUNDO" mundo 1200000 410000
conferir_disposicao "$MANIFESTO_MUNDO" mundo
# Capital da fixture tem rio natural dentro da muralha: canal e
# corrego artificiais somem, grade inferior abre onde o rio
# atravessa e rua cruza o rio com ponte.
grep -q '"rio_natural":true,"canal_ativo":false' "$MANIFESTO_MUNDO"     || falha "rio natural dentro da muralha nao suprimiu o canal"
grep -q '"natural":true' "$MANIFESTO_MUNDO"     || falha "sem travessia natural de agua na muralha"
[ "$(campo grades_agua_muralha "$MANIFESTO_MUNDO")" -ge 2 ]     || falha "capital com rio sem grades inferiores na muralha"
[ "$(campo pontes_rua "$MANIFESTO_MUNDO")" -ge 1 ]     || falha "capital com rio sem ponte de rua sobre o rio"
# Segunda geracao so provava determinismo. Com interior e vao real,
# dois mundos inteiros no tmpfs pequeno enchem antes do centro manual.
rm -rf "$MUNDO2"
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
grep '^o assentamento_' "$MUNDO1/cidade.obj" > "$TMP_VALIDAR/grupos-lod0.txt"
grep '^o assentamento_' "$MUNDO1/cidade-lod1.obj" > "$TMP_VALIDAR/grupos-lod1.txt"
[ "$(wc -l < "$TMP_VALIDAR/grupos-lod0.txt")" -eq "$QUANTIDADE" ] \
    || falha "grupos OBJ do LOD0 nao batem com a quantidade de assentamentos"
cmp -s "$TMP_VALIDAR/grupos-lod0.txt" "$TMP_VALIDAR/grupos-lod1.txt" \
    || falha "grupos OBJ diferem entre LOD0 e LOD1"
grep '^o caminho_' "$MUNDO1/cidade.obj" > "$TMP_VALIDAR/caminhos-lod0.txt"
grep '^o caminho_' "$MUNDO1/cidade-lod1.obj" > "$TMP_VALIDAR/caminhos-lod1.txt"
cmp -s "$TMP_VALIDAR/caminhos-lod0.txt" "$TMP_VALIDAR/caminhos-lod1.txt" \
    || falha "grupos de caminho diferem entre LOD0 e LOD1"
[ "$(wc -l < "$TMP_VALIDAR/caminhos-lod0.txt")" -ge $((QUANTIDADE - 1)) ] \
    || falha "rede de caminhos nao liga todos os assentamentos"
head -n 1 "$TMP_VALIDAR/grupos-lod0.txt" | grep -q '^o assentamento_0_capital$' \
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
grep -q '"margem_casa_borda_m":40.0' "$MANIFESTO_MUNDO" \
    || falha "casa sem margem declarada da borda"
for campo_plataforma in raio_transicao_inicio_m raio_transicao_fim_m \
        escala_x escala_z rotacao_rad escala_altura; do
    grep -q "\"$campo_plataforma\":" "$MANIFESTO_MUNDO" \
        || falha "plataforma sem forma $campo_plataforma no manifesto"
done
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
echo "escala e agua ok: capital a $DIST_AGUA m da agua, rio natural sem corrego artificial, sem disco de grama"

# Centro manual da capital em cima do rio da fixture: lote rejeitado
# pelo terreno tem que aparecer contado, o centro tem que ser o pedido
# e os demais assentamentos seguem espalhados pelo mundo.
./target/release/marduk --bin "$FIXTURE" --centro 2500,2048 \
    --saida "$TMP_VALIDAR/saida-rio" >/dev/null 2>&1
[ "$(campo centro_mundo_x "$TMP_VALIDAR/saida-rio/manifesto.json")" = "2500" ] \
    || falha "centro manual da capital nao foi respeitado"
grep -q '"tipo":"capital","terreno":"[^"]*","centro_mundo_x":2500' \
    "$TMP_VALIDAR/saida-rio/manifesto.json" \
    || falha "capital do manifesto nao esta no centro manual"
[ "$(campo quantidade_assentamentos "$TMP_VALIDAR/saida-rio/manifesto.json")" -ge 6 ] \
    || falha "centro manual devia manter os demais assentamentos"
REJEITADOS_RIO=$(campo lotes_rejeitados_terreno "$TMP_VALIDAR/saida-rio/manifesto.json")
[ "$REJEITADOS_RIO" -gt 0 ] \
    || falha "centro no rio devia rejeitar lote pelo terreno"
conferir_disposicao "$TMP_VALIDAR/saida-rio/manifesto.json" rio
grep -q '"rio_natural":true,"canal_ativo":false' "$TMP_VALIDAR/saida-rio/manifesto.json"     || falha "centro no rio nao suprimiu canal artificial"
[ "$(campo conectados "$TMP_VALIDAR/saida-rio/manifesto.json")" = "$(campo total_conectividade "$TMP_VALIDAR/saida-rio/manifesto.json")" ]     || falha "centro no rio com objeto desconectado"
[ "$(campo pontes_rua "$TMP_VALIDAR/saida-rio/manifesto.json")" -ge 1 ]     || falha "centro no rio sem ponte de rua"
echo "centro manual ok: capital em 2500,2048 com $REJEITADOS_RIO lotes rejeitados pelo terreno"
rm -rf "$TMP_VALIDAR/saida-rio"
# Capital longe do rio natural: corrego artificial volta e liga na fonte.
./target/release/marduk --bin "$FIXTURE" --centro 1200,3200 \
    --saida "$TMP_VALIDAR/saida-corrego" >/dev/null 2>&1
grep -q '"corrego_ligado":true' "$TMP_VALIDAR/saida-corrego/manifesto.json" \
    || falha "capital longe do rio devia ter corrego ligado a fonte"
grep -q '"canal_ativo":true' "$TMP_VALIDAR/saida-corrego/manifesto.json"     || falha "capital longe do rio sem canal ativo"
conferir_disposicao "$TMP_VALIDAR/saida-corrego/manifesto.json" corrego
echo "corrego ok: longe do rio natural o corrego artificial liga na fonte"
rm -rf "$TMP_VALIDAR/saida-corrego"

# Bin invalido: erro limpo, codigo nonzero, sem panic.
printf 'lixo' > "$TMP_VALIDAR/lixo.bin"
if ./target/release/marduk --bin "$TMP_VALIDAR/lixo.bin" \
        --saida "$TMP_VALIDAR/saida-lixo" >"$TMP_VALIDAR/lixo.log" 2>&1; then
    falha "bin invalido devia falhar"
fi
grep -q "panicked" "$TMP_VALIDAR/lixo.log" && falha "bin invalido deu panic"
echo "bin invalido ok: erro limpo sem panic"

# Pesos fracionarios: peso e inteiro por contrato, erro limpo com
# linha, nunca zero silencioso.
printf 'versao,1\narquetipo,peso_base,peso_centro,peso_margem,custo\ncasa,1.5,2,3,4\n' \
    > "$TMP_VALIDAR/pesos-ruins.csv"
if ./target/release/marduk --dados "$TMP_VALIDAR/pesos-ruins.csv" \
        --saida "$TMP_VALIDAR/saida-pesos" >"$TMP_VALIDAR/pesos.log" 2>&1; then
    falha "pesos fracionarios deviam falhar"
fi
grep -q "linha 3" "$TMP_VALIDAR/pesos.log" \
    || falha "erro de pesos sem numero da linha"
grep -q "panicked" "$TMP_VALIDAR/pesos.log" && falha "pesos ruins deram panic"
echo "pesos ok: fracionario e erro limpo com linha"

# Perfil minimo na fixture: tetos de hardware valem, garantias
# ficam de pe. Saida apagada depois, tmpfs pequeno agradece.
./target/release/marduk --bin "$FIXTURE" --perfil minimo \
    --saida "$TMP_VALIDAR/saida-minimo" >/dev/null 2>&1
MANIFESTO_MINIMO="$TMP_VALIDAR/saida-minimo/manifesto.json"
[ "$(campo perfil "$MANIFESTO_MINIMO")" = '"minimo"' ] \
    || falha "perfil minimo nao foi aplicado"
[ "$(campo quantidade_assentamentos "$MANIFESTO_MINIMO")" -le 4 ] \
    || falha "perfil minimo passou de 4 assentamentos"
[ "$(campo nucleos_aplicados "$MANIFESTO_MINIMO")" = "1" ] \
    || falha "perfil minimo devia usar 1 nucleo"
[ "$(campo amostra_mundo_lado "$MANIFESTO_MINIMO")" = "256" ] \
    || falha "perfil minimo devia amostrar o mundo em 256"
[ "$(campo preview_largura "$MANIFESTO_MINIMO")" = "640" ] \
    || falha "perfil minimo devia recomendar preview 640x400"
[ "$(campo maior_transposicao_m2 "$MANIFESTO_MINIMO")" = "0" ] \
    || falha "transposicao maior que zero no perfil minimo"
[ "$(campo conectados "$MANIFESTO_MINIMO")" = "$(campo total_conectividade "$MANIFESTO_MINIMO")" ] \
    || falha "objeto desconectado no perfil minimo"
[ "$(campo deterministico "$MANIFESTO_MINIMO")" = "true" ] \
    || falha "perfil minimo nao deterministico"
# Sem teto aqui: capital nunca e cortada e o estouro do perfil
# minimo vai declarado. Unicidade e instancia valem igual.
conferir_qualidade "$MANIFESTO_MINIMO" minimo 999999999 999999999
conferir_disposicao "$MANIFESTO_MINIMO" minimo
echo "perfil minimo ok: $(campo quantidade_assentamentos "$MANIFESTO_MINIMO") assentamentos, 1 nucleo, garantias de pe"
rm -rf "$TMP_VALIDAR/saida-minimo"

# Precedencia: CLI vence ambiente, ambiente vence deteccao.
MARDUK_PERFIL=baixo ./target/release/marduk --perfil alto \
    --saida "$TMP_VALIDAR/saida-perfil" >/dev/null 2>&1
[ "$(campo perfil "$TMP_VALIDAR/saida-perfil/manifesto.json")" = '"alto"' ] \
    || falha "CLI de perfil devia vencer o ambiente"
[ "$(campo origem "$TMP_VALIDAR/saida-perfil/manifesto.json")" = '"cli"' ] \
    || falha "origem do perfil devia ser cli"
rm -rf "$TMP_VALIDAR/saida-perfil"
MARDUK_PERFIL=baixo ./target/release/marduk \
    --saida "$TMP_VALIDAR/saida-perfil" >/dev/null 2>&1
[ "$(campo perfil "$TMP_VALIDAR/saida-perfil/manifesto.json")" = '"baixo"' ] \
    || falha "ambiente de perfil nao foi aplicado"
rm -rf "$TMP_VALIDAR/saida-perfil"
echo "perfil ok: CLI vence ambiente, ambiente vence deteccao"

# Perfil invalido: erro limpo, sem panic.
if ./target/release/marduk --perfil turbo \
        --saida "$TMP_VALIDAR/saida-turbo" >"$TMP_VALIDAR/turbo.log" 2>&1; then
    falha "perfil invalido devia falhar"
fi
grep -q "panicked" "$TMP_VALIDAR/turbo.log" && falha "perfil invalido deu panic"
echo "perfil invalido ok: erro limpo sem panic"

# Testes unitarios do motor, se houver cargo. O gfortran da
# toolchain compartilhada entra pelo build.rs.
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
    export PATH
fi
if command -v cargo >/dev/null 2>&1; then
    cargo test --release >/dev/null 2>"$TMP_VALIDAR/cargo-test.log" \
        || falha "cargo test falhou, veja $TMP_VALIDAR/cargo-test.log"
    echo "testes ok: cargo test --release passou"
    # Fallback do raster em Rust, sem gfortran: mesma malha, mesmo
    # custo, fonte declarada. Target separado e apagado depois.
    MARDUK_SEM_FORTRAN=1 CARGO_TARGET_DIR="$TMP_VALIDAR/target-fallback" \
        cargo build --release >/dev/null 2>"$TMP_VALIDAR/fallback.log" \
        || falha "build sem Fortran falhou, veja $TMP_VALIDAR/fallback.log"
    "$TMP_VALIDAR/target-fallback/release/marduk" --semente 7 \
        --dados dados/pesos.csv --saida "$TMP_VALIDAR/saida-fallback" \
        >/dev/null 2>&1
    [ "$(campo hash_malha "$TMP_VALIDAR/saida-fallback/manifesto.json")" = "$(campo hash_malha saida/manifesto.json)" ] \
        || falha "fallback sem Fortran mudou a malha"
    [ "$(campo raster_fonte "$TMP_VALIDAR/saida-fallback/manifesto.json")" = '"rust_fallback"' ] \
        || falha "manifesto do fallback sem declarar a fonte"
    echo "fallback ok: sem gfortran, hash igual e fonte declarada"
    rm -rf "$TMP_VALIDAR/target-fallback" "$TMP_VALIDAR/saida-fallback"
fi

# Java: JAVA_HOME, PATH ou JDK compartilhado do cache enuma-elish,
# o mesmo lugar onde a toolchain do gfortran mora.
JAVA_BIN=java
JAVAC_BIN=javac
for candidato in "${JAVA_HOME:-}" "${ENUMA_JDK:-}" \
        "${XDG_CACHE_HOME:-$HOME/.cache}/enuma-elish/jdk-env"; do
    if [ -n "$candidato" ] && [ -x "$candidato/bin/java" ] \
            && [ -x "$candidato/bin/javac" ]; then
        JAVA_BIN="$candidato/bin/java"
        JAVAC_BIN="$candidato/bin/javac"
        break
    fi
done
if command -v "$JAVAC_BIN" >/dev/null 2>&1 && command -v "$JAVA_BIN" >/dev/null 2>&1; then
    mkdir -p java/out
    # Fonte Java 8 provada na compilacao: JDK novo compila com
    # --release 8, JDK 8 compila direto.
    case "$("$JAVAC_BIN" -version 2>&1)" in
        *1.8*) JAVAC_FLAGS="" ;;
        *) JAVAC_FLAGS="--release 8 -Xlint:-options" ;;
    esac
    "$JAVAC_BIN" $JAVAC_FLAGS -d java/out java/PreviewEditor.java java/Marduk.java
    "$JAVA_BIN" -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl --png "$TMP_VALIDAR/validacao.png"
    [ -s "$TMP_VALIDAR/validacao.png" ] || falha "preview Java nao renderizou"
    "$JAVA_BIN" -cp java/out Marduk --mapa-png "$FIXTURE" \
        "$MANIFESTO_MUNDO" "$TMP_VALIDAR/mapa-validacao.png"
    [ -s "$TMP_VALIDAR/mapa-validacao.png" ] || falha "mapa Java nao renderizou"
    "$JAVA_BIN" -cp java/out Marduk --iso-png "$MUNDO1/cidade.obj" \
        "$MUNDO1/cidade.mtl" "$TMP_VALIDAR/iso-validacao.png"
    [ -s "$TMP_VALIDAR/iso-validacao.png" ] || falha "isometrico Java nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png "$TMP_VALIDAR/interface-validacao.png" 1280 820
    [ -s "$TMP_VALIDAR/interface-validacao.png" ] || falha "interface Java nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png "$TMP_VALIDAR/interface-minima.png" 1020 680
    [ -s "$TMP_VALIDAR/interface-minima.png" ] || falha "interface minima nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png "$TMP_VALIDAR/interface-estreita.png" 800 600
    [ -s "$TMP_VALIDAR/interface-estreita.png" ] || falha "interface estreita nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out Marduk --teste-interface \
        || falha "autoteste da interface falhou"
    MARDUK_PERFIL=minimo "$JAVA_BIN" -Xmx96m -XX:+UseSerialGC \
        -Djava.awt.headless=true -cp java/out Marduk \
        --interface-png "$TMP_VALIDAR/interface-eeepc.png" 800 480
    [ -s "$TMP_VALIDAR/interface-eeepc.png" ] \
        || falha "interface 800x480 do perfil minimo nao renderizou"
    MARDUK_PERFIL=minimo "$JAVA_BIN" -Xmx96m -XX:+UseSerialGC \
        -cp java/out PreviewEditor saida/cidade.obj saida/cidade.mtl \
        --png "$TMP_VALIDAR/preview-minimo.png" >/dev/null
    [ -s "$TMP_VALIDAR/preview-minimo.png" ] \
        || falha "preview do perfil minimo nao renderizou"
    "$JAVA_BIN" -Djava.awt.headless=true -cp java/out PreviewEditor \
        saida/cidade.obj saida/cidade.mtl \
        --janela-png "$TMP_VALIDAR/preview-janela.png" 920 620
    [ -s "$TMP_VALIDAR/preview-janela.png" ] || falha "janela do preview nao renderizou"
    echo "java ok: fonte 8 compila, interface renderiza em tres tamanhos e em 800x480 com heap de 96 MiB, autoteste, mapa, isometrico e preview renderizam"
else
    echo "java nao encontrado, preview nao conferido nesta maquina"
fi

echo "validacao do Marduk ok"
cat saida/manifesto.json
