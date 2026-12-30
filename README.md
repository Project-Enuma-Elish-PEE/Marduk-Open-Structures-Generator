# Marduk Open Structures Generator

Gerador procedural de estruturas do Project Enuma Elish: capital murada
com zigurate, palacio, mercado abobadado, casas entropicas, torres,
portoes, pontes em arco sobre canal curvo com porto, cais, comporta e ruinas, gerada de forma
deterministica a partir de uma semente e de uma tabela de pesos
inteiros. Com um `enki.bin` selecionado, nao nasce uma cidade so:
assentamentos de todo tamanho se espalham pelos sitios viaveis do mundo
inteiro, capital no melhor sitio, cidades, vilas, aldeias e povoados
nos demais, cada um com forma do terreno dele, tudo em coordenadas do
mundo Enki, pronto para o EET montar com deslocamento zero. Sem mundo,
uma cidade local na origem, como sempre.

![Cidade gerada, semente 7](amostras/cidade-rust.png)

## O ecossistema

O Project Enuma Elish e dividido em geradores que se completam, cada um
com um dono de problema e um contrato de saida:

- [Enki Open WorldGenerator](https://github.com/Project-Enuma-Elish-PEE/Enki-Open-WorldGenerator):
  gera o mundo, terreno, biomas e espalhamento.
- [Ishtar Open Shaders-Processor](https://github.com/Project-Enuma-Elish-PEE/Ishtar-Open-Shaders-Processor):
  luz, textura, ceu e agua calculados no servidor.
- Marduk Open Structures Generator, este repositorio: as estruturas
  construidas, da casa ao zigurate, com grafo de conectividade e
  validacao de colisao.
- [Enuma Elish Tests, EET](https://github.com/Project-Enuma-Elish-PEE/Enuma-Elish-Tests):
  servidor e cliente juntos, onde mundo, shaders e estruturas sao
  testados no mesmo quadro. O contrato de entrada do Marduk no EET esta
  em `docs/INTEGRACAO-EET.md`.
- [Temenanki Online](https://github.com/Project-Enuma-Elish-PEE/Temenanki-Online):
  o servidor do jogo, destino futuro das estruturas geradas aqui, com
  transmissao do calculado para o cliente.

Responsabilidade nao se mistura: o Enki gera mundo e espalhamento, a
Ishtar mostra com luz, textura e agua, o Marduk constroi as estruturas e
o EET prova os tres juntos. Nenhum deles finge o trabalho do outro.

## Linguagem por funcao

- Rust, pacote `marduk`: registro de arquetipos em array ordenado,
  selecao ponderada com peso inteiro, RNG counter-based por objeto,
  gramatica por familia, geometria, grafo de conectividade, colisao e
  serializacao canonica.
- Fortran via FFI, `fortran/raster.f90`: raster numerico de declive,
  curvatura, custo de estrada e cota e profundidade de fundacao. Arrays
  lineares contiguos, sem alocacao, chamado do Rust por `bind(C)`.
- Java, `java/Marduk.java`: interface Swing completa em tres passos,
  mundo, geracao e saida com EET. Selecionar o `enki.bin` ou cidade
  local, semente, pesos com editor validado, estilo, nucleos, centro da
  capital automatico ou manual, gerar com progresso, cancelar e log ao
  vivo, KPIs do manifesto, mapa do mundo amostrado com assentamentos,
  legenda, norte e escala, preview isometrico com angulo, zoom e modo
  costas, salvar o pacote e abrir no EET. Tema escuro unico nas duas
  janelas, rotulo associado, mnemonico e tooltip em cada controle.
  `java/PreviewEditor.java` guarda o render isometrico com z-buffer,
  vertice projetado uma vez so e auto-centro pelo bbox, reusado pela
  interface, e a janela standalone de preview e pesos. Salvar peso
  valida a tabela e sobe a versao dos dados. Java nao gera geometria,
  so mostra e edita.
- Dados, `dados/pesos.csv`: peso base, peso de centro, peso de margem e
  custo por arquetipo, com versao e hash no manifesto.
- Validacao estatistica separada: `saida/validacao.csv` com peso, custo
  e observados por arquetipo, pronto para conferencia externa.

## Formas, nao bloquinhos

Primitivas geometricas especificas emitidas com poucos triangulos:
parede espessa com casca externa, casca interna e revelo, porta e
janela procedurais em abertura de verdade, piso, divisoria e escada
interior, telhado proprio plano, de duas aguas ou de quatro aguas,
meio-fio de rua interna, tenda detalhada, torre adaptativa ligada a
muralha por passarela, cilindro afunilado, cone, cupula por aneis,
abobada de meio cilindro, arco de ponte segmentado, coluna com base,
fuste afunilado e capitel, escadaria degrau a degrau e ameia.
Repeticao contada como instancia logica no manifesto, igual nos dois
LODs. LOD1 simplifica curva, vao, interior e ameia sem mudar objeto,
porta nem conectividade. Plano e prova da fase em `docs/QUALIDADE.md`.

Familias: casa entropica com parede grossa, interior e telhado proprio;
mercado abobadado com colunas, mezanino, escada e tendas detalhadas;
palacio com cupula, dois pisos e escada larga; zigurate como piramide
quadrilatera de andares recuados com escadaria centralizada nos quatro
lados e santuario com parede espessa e cupula; torre adaptativa por
papel, com piso, escada em caracol, galeria e passarela ate a muralha;
muralha com portao em arco, caminho de ronda e torres; ponte em arco
sobre canal; ruina com piso quebrado, resto de escada e colunas.

![Centro e zigurate](amostras/centro-zigurate.png)

## Garantias medidas

Semente 7, 1 nucleo, capital local em escala de cidade de verdade:
muralha de 520 m de lado, raio de pegada de 400 m, quadra de 30 m,
rua de 7 m em terra batida e casa em escala humana, porta de 2,4 m
para olho a 1,75 m e pe direito de 3,6 m por andar. Fator
proporcional unico de 1,25: pegada, quadra, rua, praca, casa,
mercado, templo, muralha e zigurate crescem juntos, sem estrutura
gigante solta nem cidade so para o lado.

- 455 objetos, 340 casas e 340 hashes de casa unicos: nenhuma casa
  repetida, a entropia e por objeto.
- 103264 pares de colisao conferidos, maior transposicao 0 m2,
  contando construcao contra muro e contra ponte; so junta de
  infraestrutura com infraestrutura, ponte encostando na grade da
  muralha, fica fora da conta.
- Conectividade por BFS no grafo de ruas, passeio do cais, pontes
  pelas duas margens, caminho de ronda e portas com rua perto:
  455 de 455 conectados. Canal e muralha so atravessam onde tem
  ponte ou portao. Rota de pedestre auditada na geometria, ideia
  reimplementada do teste de caminhos da cidade do Space3d
  (Apache-2.0), sem codigo dele: 455 rotas e 677 segmentos
  amostrados contra as pegadas, 0 cruzamentos com construcao.
  Aresta de avenida que atravessava palacio, torre ou zigurate
  saiu do grafo e a rota contorna pela quadra vizinha; torre
  conecta pela passarela ate a ronda.
- Faixa de protecao de 15 m das margens livre: 0 construcoes na
  faixa, menor distancia medida da pegada a margem de 17,84 m,
  menor margem de casa ate a borda de 35,07 m e 26 lotes
  rejeitados pela faixa.
- 3533 vaos e 3533 vaos unicos, 428 telhados e 428 telhados unicos,
  160 tendas e 160 tendas unicas. Unicidade e registro quantizado,
  conferido no manifesto, nao esperanca de sorteio continuo.
- 592981 vertices depois da solda de vertice exatamente igual,
  511780 triangulos no LOD0 e 184284 no LOD1. Orcamento da fase no
  `validar.sh`: ate 560000 no LOD0 e 210000 no LOD1 nesta capital.
- Geracao completa com LOD0, LOD1 e prova de determinismo: cerca de
  0,55 s no manifesto desta VM. Hash de malha igual nas duas geracoes.
- Auditoria da malha no manifesto: 0 degeneradas, 0 faces duplicadas.
- Instancias logicas contadas, iguais nos dois LODs: 5060 ameias,
  3533 vaos em arco, 598 colunas, 524 colunas com capitel, 80
  abobadas, 4 cupulas, 3 pontes em arco, 499 paredes espessas, 671
  portas procedurais, 901 folhas de porta, 2862 janelas procedurais,
  897 pisos interiores, 739 divisorias, 470 escadas interiores, 428
  telhados proprios, 160 tendas detalhadas, 2534 meios-fios, 6 torres
  adaptativas, 6 torres conectivas, 6 passarelas, 72 trechos de
  caminho de ronda, 2 grades de agua na muralha e 42 barras de grade.
- Custo raster medio do Fortran: 1,473911.

Pegada por tipo, raio em metros: capital 400, cidade 330, vila 230,
aldeia 170 e povoado 130. Casa de 9,0 a 10,7 m de largura e 8,6 a 10,4 m de
profundidade, mercado de 10,2 a 11,0 m, os dois cabendo na metade
util da quadra sem invadir a rua de 7 m, palacio de 25 a 29 m, zigurate de base 44 a 50 m,
muralha de 10,8 m de altura e torre de 18 a 26 m. A quantidade de assentamentos por mundo
caiu junto para o desempenho nao explodir: mundo de 12000 m tem 19
assentamentos maiores em vez de 25 pequenininhos, teto de 24.

Assentamentos no mundo fixture de `validar.sh`, grade 513, lado
4096 m, semente 7, estilo costeiro:

- 6 assentamentos espalhados pelo mundo: 1 capital, 1 cidade, 1 vila,
  2 aldeias e 1 povoado. Capital em 2480,3192, cota base 24,3 m,
  400 objetos e 301 casas so nela, com rio natural dentro da
  muralha e nenhum canal ou corrego artificial.
- Somados: 1131 objetos, 836 casas unicas, 8582 vaos unicos, 1057
  telhados unicos, 416 tendas unicas, transposicao 0, conectados 1131
  de 1131, 1421074 vertices soldados, 1193988 triangulos no LOD0 e
  398416 no LOD1, cerca de 1,1 s no manifesto desta VM, com 5
  ligacoes em raiz, 1 ponte estrutural, 1539 zonas de limpeza de
  arvores, 187 lotes rejeitados pelo terreno e 39 pela faixa de
  margem. Capital e cidade tem rio natural dentro da muralha sem
  canal artificial: 5 grades inferiores de escoamento, 743 barras
  de grade e 18 pontes de rua sobre o rio. Menor distancia de
  construcao a margem de 18,28 m e menor margem de casa ate a
  borda de 26,59 m. Todo assentamento gera LOD0 e LOD1 de verdade, tambem
  vila, aldeia e povoado, para interior nao sumir no lugar pequeno.
- OBJ em coordenadas do mundo, um grupo `o assentamento_<i>_<tipo>`
  por assentamento e um grupo `o caminho_<i>` por ligacao, nos dois
  LODs, capital primeiro.
- Centro manual da capital em cima do rio da fixture, 2500,2048: 242
  lotes rejeitados pelo terreno, contados no manifesto, rio natural
  sem canal nem corrego artificial, grade natural na muralha, ponte
  de rua sobre o rio, os outros assentamentos seguem espalhados e as
  garantias ficam de pe.
- Mundo de grade 8100 entra amostrado por seek de linha, sem carregar
  o arquivo de cerca de 1,5 GB inteiro.

![Mapa do mundo fixture com os assentamentos](amostras/mapa-mundo.png)

![Assentamentos espalhados no mundo, isometrico](amostras/cidade-mundo.png)

![LOD1 da mesma cidade](amostras/cidade-lod1.png)

## Uso

Um comando, com deteccao de toolchain como na Ishtar:

```bash
./run.sh            # compila e abre a interface Java completa
./run.sh gerar --bin mundo.bin --semente 7 --estilo costeiro --nucleos 1/2
./run.sh gerar --help
./run.sh smoke      # compila e gera a cidade local, sem janela
./run.sh amostras   # gera e regenera as amostras
./run.sh preview    # preview isometrico legado
./validar.sh        # determinismo, garantias e assentamentos no fixture
```

Na interface, o fluxo e numerado: 1 escolha o `enki.bin` ou fique na
cidade local, 2 confira semente, pesos, estilo, nucleos e centro da
capital automatico ou manual, 3 confira pasta de saida e do EET.
Aperte Gerar tudo e acompanhe progresso, KPIs e o log, que lista cada
assentamento com tipo, terreno e coordenadas. Campo invalido aponta o
proprio campo antes de chamar o binario, e Cancelar interrompe o
processo. As abas mostram o mapa do mundo com assentamentos pelo nome,
legenda, norte e escala, o isometrico com angulo, zoom e costas, e o
log. Salvar saida copia o pacote para a pasta escolhida, pedindo
confirmacao antes de sobrescrever. Abrir no EET roda o `run.sh` da
pasta do EET, detectada em `../Enuma-Elish-Tests`, com o comando
editavel `./run.sh {mundo} --marduk {cidade}` sem travar a interface.
Caminho com espaco continua um argumento so. O `--marduk` e obrigatorio
na forma padrao: sem ele o EET nao sabe que o caminho da cidade nao e
o binario dele.

Na CLI, `--bin` assenta capital, cidades, vilas, aldeias e povoados
pelos sitios viaveis do mundo, `--centro x,z` forca o centro da
capital em metros do mundo, `--estilo` aceita mesopotamico, vila, deserto
e costeiro mudando paleta e telhado, `--nucleos` aceita 1/8, 1/4, 1/2,
todos ou um numero e reexecuta sob `taskset` quando ha, com
`OMP_NUM_THREADS` acompanhando, `--saida` escolhe a pasta e `--dados`
a tabela de pesos.

Hardware e CPU-only, do Asus EeePC 701 ao ThinkPad P recente,
passando por UltraSPARC big-endian e 32 bits. `--perfil` aceita
`auto`, `minimo`, `baixo`, `medio` e `alto`, com `MARDUK_PERFIL` no
ambiente e deteccao por RAM, nucleos, ponteiro e arquitetura. O
perfil manda em amostra do mundo, assentamentos planejados,
orcamento de objetos, teto de threads, preview, mapa e heap do
Java, sem mudar gramatica nem garantias. Limites finos:
`--max-assentamentos`, `--max-objetos`, `--amostra-mundo` e
`--preview LxA`. Tabela, fallbacks de Rust, Java e Fortran, endian
e receitas de compilacao em `docs/HARDWARE.md`.

`run.sh` procura cargo no PATH ou no rustup, Java 8 ou maior para a
interface no JAVA_HOME, no ENUMA_JDK, no PATH ou no JDK compartilhado
em `~/.cache/enuma-elish/jdk-env`, e gfortran no ambiente, no PATH ou
na toolchain portatil compartilhada com Ishtar e EET em
`~/.cache/enuma-elish/toolchain`. O codigo Java e fonte 8, para JDK
antigo de SPARC e build 32 bits de netbook. Se faltar gfortran em
maquina comum, baixa a toolchain portatil para a pasta do usuario,
sem sudo, uma vez so. No perfil minimo e em plataforma sem toolchain
portatil, o raster cai para o fallback Rust identico, declarado no
manifesto, sem download.

Direto pelo cargo tambem funciona, com gfortran instalado:

```bash
cargo run --release -- --bin mundo.bin --semente 7 --dados dados/pesos.csv
```

## Saida

Gerada em `saida/` por padrao, ou na pasta de `--saida`, fora do
versionamento:

- `cidade.obj` e `cidade.mtl`: LOD0, normal por face, material por nome.
- `cidade-lod1.obj` e `cidade-lod1.mtl`: LOD1 dos mesmos assentamentos.
- `cidade.bin` e `cidade-lod1.bin`: binario MARDUK03 para o EET.
- `manifesto.json`: semente, versao e hash dos dados, hash da malha,
  determinismo, contagens somadas, transposicao, conectividade,
  auditoria, instancias, estilo, nucleos aplicados e total, objeto
  `hardware` com perfil, tetos e fonte do raster, `limites_excedidos`,
  lotes
  rejeitados pelo terreno, `quantidade_assentamentos` e a lista
  `assentamentos` com nome, tipo, terreno, centro, cota, raio, objetos
  e casas de cada um, capital primeiro. Com mundo, soma `coordenadas`
  igual a `mundo_enki`, `centro_mundo_x`, `centro_mundo_z` e
  `cota_base_m` da capital, `mundo_arquivo`, `mundo_chave` como texto
  hexadecimal de 16 digitos, seguro em JSON acima do i64,
  `mundo_grade`, `mundo_m` e `mar_m`. Sem mundo, `coordenadas` e
  `local` e a lista tem a cidade local so.
- `validacao.csv`: peso, custo e observados por arquetipo.
- `limpeza-arvores.csv`: circulos e segmentos onde rua, estrutura
  ate o canto da pegada, praca e adro inteiros, canal com avenida de
  margem, corrego com areia, muralha e caminho desenhado mandam
  apagar arvore do scatter.
- No manifesto tambem vao `escala_humana`, `plataformas` com centro,
  cota, raios de transicao, escala e rotacao da forma, `rede_caminhos`,
  `caminhos` com depth, pai e pontes dimensionadas, e por
  assentamento distancia da agua, corrego, `rio_natural`,
  `canal_ativo`, grade de agua, `travessias_agua_muralha`,
  `pontes_rua`, faixa de protecao e distancias medidas da margem e
  da borda, depth e pai, mais o resumo `auditoria_disposicao`.

Formato, coordenadas, materiais e LOD estao contratados em
`docs/INTEGRACAO-EET.md`. O desenho interno, arquetipos, peso inteiro,
RNG por objeto e conectividade, esta em `docs/DESENHO.md`.

## Limites honestos

- A escolha de sitio enxerga o mundo amostrado pelo perfil de
  hardware, de 256 por lado no minimo a 1024 no alto, e
  um retalho fino ao redor de cada centro. Detalhe menor que a celula
  amostrada nao entra na nota do sitio, entra na rejeicao de lote.
- Cada assentamento assenta numa plataforma na cota base dele, com
  transicao suave para o terreno real na borda da pegada, declarada no
  manifesto com escala e rotacao da forma. Nao e terraco acompanhando
  cada curva do terreno, e ainda nao recorta o leito do rio natural
  dentro dela: as travessias de agua vao declaradas no manifesto
  para o EET aplicar escoamento e recorte, e grade, faixa de margem
  e ponte estao provadas na malha e no manifesto do Marduk, nao no
  quadro do EET. O corrego liga o canal interno a agua quando nao ha
  rio natural dentro e a rede em raiz liga os assentamentos com
  caminho e ponte procedural, mas caminho e fita sobre o terreno
  amostrado, sem corte e aterro de estrada de verdade.
- A faixa de margem e medida sobre amostras do campo de agua do
  Enki com folga de amostragem; canal e corrego sao medidos pela
  curva. Fio de agua mais estreito que a amostra do campo ainda e
  limite teorico da auditoria.
- Grade de avenidas regular, sem tensor field, Voronoi ou subdivisao
  formal de quarteirao. Rua tem fita na malha e grafo seguindo ponte e
  cais.
- Sem interior, sem UV nem textura da Ishtar, sem streaming por chunk.
  Material sai por nome para a Ishtar mapear.
- Instancia e contada e a geometria repetida ainda vai expandida no OBJ
  e no binario. Instanciamento de GPU e contrato futuro com o EET.
- Preview isometrico nao prova o quadro 3D do EET, e a janela da
  interface so prova aberta na maquina de quem testa. A prova visual e
  integrar pelo contrato e olhar no EET.
- O comando de abrir no EET e um modelo editavel na interface, porque a
  forma exata de chamar o `run.sh` dele e contrato do EET. Se ele pedir
  outra forma, ajuste o campo sem recompilar nada.

## Licenca

AGPL-3.0, igual a Ishtar e ao EET. Texto completo em `LICENSE`.

## Escala humana, agua perto e sem disco

Casa segue a escala do player, olho a 1,75 m: porta de 2,4 m, pe
direito de 3,6 m por andar, um andar com 4,2 a 5,2 m de parede e
dois andares com 8,0 a 9,4 m, janela por andar e faixa na laje.
Tudo cresce pelo mesmo fator proporcional de 1,25: quadra de 30 m,
rua de 7 m, praca, mercado, palacio, torre, muralha, canal, ponte,
zigurate e raio dos assentamentos. Rua e terra batida em material
proprio, areia e pedra mais fundas, sem chao branco estourado.

Sitio nasce perto de agua: distancia ate rio, lago ou mar do Enki
entra na nota e na selecao, capital e cidade com corrego do canal
interno ligado a fonte por Dijkstra na grade amostrada, sem
atravessar a propria cidade. Manifesto traz `distancia_agua_m`,
`corrego_m` e `corrego_ligado` por assentamento e `escala_humana`.

Com mundo do Enki nao ha disco de chao proprio sobre o terreno:
rua, praca, cais e corrego assentam sobre o chao dela, sem disco
verde claro piscando de longe.

## Disposicao, rede em raiz e pontes

Casa nao nasce colada na borda: o centro do lote fica a pelo menos
40 m da muralha, ou do raio de recorte em assentamento sem muralha,
e a menor margem medida de casa ate a borda vai no manifesto. A
faixa da borda vira quintal, horta e caminho de ronda. Nenhuma
construcao comum nasce dentro da faixa de protecao de 15 m de
margem, medida da borda da pegada ate a agua natural, o canal ou o
corrego; casa, mercado, ruina, palacio, templo, torre, praca e adro
respeitam a faixa, e ponte, muralha com grade, cais, comporta e
porto sao infraestrutura da agua. Onde a agua atravessa a muralha,
canal ou rio natural em qualquer lado, a muralha abre na largura
medida da travessia e a base ganha grade inferior de escoamento com
soleira submersa, barras verticais a cada cerca de 1 m, tres
travessas baixas e marcos laterais.

Se o rio natural do Enki ja passa dentro da muralha, canal, porto,
cais, comporta e corrego artificial somem para aquele assentamento,
a grade abre onde o rio atravessa e rua cruzando o rio vira ponte
estrutural; rua correndo dentro do rio nao e desenhada sobre a
agua. Agua so perto, fora da muralha, nao suprime nada. Longe do
rio, o corrego continua ligando o canal a fonte.

Todos os assentamentos ligam por caminhos em estrutura de raiz. A
capital comeca em depth 0, todo o resto em depth -1, e so quem esta
em depth -1 pode ser alvo da proxima ligacao. Cada rodada roda
Dijkstra multissource a partir da rede pronta, entao o ramal novo
nasce do tronco mais barato e compartilha raiz em vez de abrir outra
reta desde a capital. Perto do centro a estrada e elaborada, com
meio-fio e postes; entre vilas e povoados o caminho e simples, e
vilas proximas podem ganhar uma trilha extra curta sem mudar depth.

Ponte sobre agua e procedural com dimensionamento declarado, nao
norma de engenharia: nenhum vao parcial passa de 18 m, pilastras
entram conforme o vao, altura da viga perto de vao dividido por 18,
largura da pilastra cresce com vao e largura carregada, tabuleiro
com flecha leve, longarinas, travessas, encontros nas margens e
guarda-corpo de 1,1 m com montantes. O manifesto guarda vao,
largura, altura de viga, pilastras, espacamento, largura de
pilastra e guarda-corpo de cada ponte.

Rua, estrutura ate o canto da pegada, praca e adro inteiros, canal
cobrindo avenida de margem, corrego cobrindo a areia, muralha e
trecho de caminho desenhado geram zonas em `limpeza-arvores.csv`,
circulos e segmentos com largura em coordenadas do mundo, no mesmo
formato de sempre. Quem mostra a cidade apaga arvore do scatter
dentro dessas zonas, sem tocar pedra, arbusto ou graminea.

Plataforma de assentamento e modificador do amostrador canonico e vai no manifesto, ideia reimplementada do Space3d (Apache-2.0), sem codigo dele.
