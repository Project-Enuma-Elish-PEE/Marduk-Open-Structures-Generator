# Contrato de integracao com o EET

O que o Marduk entrega, em que formato, para o Enuma Elish Tests montar
mundo do Enki, shaders da Ishtar e estruturas do Marduk no mesmo quadro.
Este contrato e a fronteira: o EET nao le o codigo do Marduk, le estes
arquivos; o Marduk nao desenha, entrega geometria, material por nome e
manifesto.

## Arquivos de saida

Gerados em `saida/` por padrao, ou na pasta de `--saida`, a cada
execucao:

| Arquivo | Conteudo |
| --- | --- |
| `cidade.obj`, `cidade.mtl` | LOD0 em Wavefront OBJ, normal por face |
| `cidade-lod1.obj`, `cidade-lod1.mtl` | LOD1 dos mesmos assentamentos |
| `cidade.bin`, `cidade-lod1.bin` | Binario MARDUK03, mesmo conteudo, leitura direta |
| `manifesto.json` | Semente, hashes, contagens e garantias da geracao |
| `validacao.csv` | Peso, custo e observados por arquetipo |
| `limpeza-arvores.csv` | Zonas onde apagar arvore do scatter |

OBJ e o formato de conferencia, abre em qualquer ferramenta. O binario e
o formato de carga do EET. Os dois carregam a mesma malha, vertice a
vertice, e o manifesto diz se a geracao foi deterministica.

## Coordenadas, unidade e origem

- Unidade: metro, em tudo. Casa tem 9,0 a 10,7 m de largura, quadra
  tem 30 m, rua tem 7 m e a muralha da capital tem 520 m de lado.
  Porta de 2,4 m para olho a 1,75 m, escala declarada em
  `escala_humana` no manifesto.
- Eixos: x para leste, z para o norte do canal, y para cima. Mao direita
  com y para cima, como o OBJ espera.
- Sem mundo, `coordenadas` no manifesto e `local`: origem no centro do
  zigurate, muralha de 520 m de lado, pegada de raio 400 m e plataforma
  em y igual a 1 m. Quem posiciona soma o deslocamento na origem, sem
  escala e sem rotacao.
- Com `--bin mundo.bin`, `coordenadas` e `mundo_enki` e a malha ja sai
  em coordenadas do mundo Enki: x e z em metros de 0 ao lado do mundo,
  y altura absoluta. O EET detecta `mundo_enki` e usa deslocamento
  zero, sem escala e sem rotacao. Nao e uma cidade so: sao muitos
  assentamentos espalhados pelos sitios viaveis do mundo inteiro,
  capital no melhor sitio, cidades, vilas, aldeias e povoados nos
  demais, cada um com nome, tipo, terreno, centro, cota e raio no
  manifesto. `centro_mundo_x`, `centro_mundo_z` e `cota_base_m` do
  topo do manifesto sao os da capital, como sempre. A plataforma de
  cada assentamento assenta na cota dele, com transicao suave para o
  terreno real na borda da pegada, com escala e rotacao da forma
  declaradas em `plataformas`. Quantidade escala com o lado do mundo
  com teto de 24 por desempenho: 6 na fixture de 4096 m, 19 pelo alvo
  num mundo de 12000 m, menos em mundo pequeno. Mundo menor que 812 m
  de lado e recusado com erro limpo, porque a pegada da capital tem
  raio de 400 m.
- Frente local de cada objeto e +z antes da rotacao de quartos de volta
  que vira a porta para a rua. Na malha final tudo ja vem no espaco da
  cidade ou do mundo, o EET nao aplica transformacao por objeto.

## Entrada: mundo do Enki

O Marduk le o `enki.bin` no formato real do Enki, `TMNKWRLD` formato 2:
cabecalho de 36 bytes com magia, formato, chave, grade, lado do mundo e
nivel do mar, depois altura, agua, rio, temperatura e umidade em f32
planares, cor RGB e mascara. Assinatura, formato e tamanho contra a
grade sao validados com erro limpo, sem panic. Grade grande entra
amostrada pelo perfil de hardware, de 256 por lado no minimo a
1024 no alto, por seek de linha, mais um retalho
fino ao redor de cada sitio, entao o arquivo de grade 8100 nao carrega
inteiro. Sitio bom e plano, seco, de rio baixo, declive e variancia
baixos, temperatura e umidade adequadas e agua por perto, com o custo
de declive do Fortran na nota. A capital fica com o melhor sitio; os
demais assentamentos se espalham por grade sobre o mundo inteiro, um
por celula quando da, com espacamento minimo sem transposicao entre
pegadas. Tipo maior vai para sitio de nota maior. `--centro x,z` forca
o centro da capital e os demais seguem pelo mundo. Lote sobre agua,
rio, mascara fora ou declive forte nao nasce e entra contado em
`lotes_rejeitados_terreno`, somado de todos os assentamentos.

## OBJ e MTL

- `mtllib` na primeira linha, apontando o MTL do mesmo lod.
- Vertices `v` com 4 casas decimais, normais `vn` por face, faces
  `f a//n b//n c//n` com a mesma normal nos tres cantos: sombreamento
  facetado de proposito, a forma le pela face.
- Grupo `o assentamento_<i>_<tipo>` antes das faces de cada
  assentamento, nos dois LODs e na mesma ordem, capital primeiro:
  `o assentamento_0_capital`, `o assentamento_1_cidade` e assim por
  diante. Grupo `o caminho_<i>` antes das faces de cada ligacao da
  rede em raiz, tambem nos dois LODs. Quem quer recortar, transmitir
  ou ligar e desligar por assentamento usa o grupo, ou o raio e o
  centro do manifesto.
- `usemtl` troca de material por nome. O MTL traz `newmtl` e `Kd` com a
  cor base de conferencia. Cor de verdade, textura e luz sao da Ishtar:
  o nome do material e a chave, o Kd e so para abrir o OBJ sem a Ishtar
  e ainda enxergar a cidade.

## Materiais mapeaveis na Ishtar

Nomes fechados e estaveis, na ordem do registro. Material novo entra no
fim da lista, nunca no meio, porque o indice vai no binario.

| Indice | Nome | Uso |
| --- | --- | --- |
| 0 | `parede` | Parede clara de casa e santuario |
| 1 | `parede2` | Parede quente, muralha e torre |
| 2 | `tijolo` | Tijolo de abobada, ponte, ameia e pilar |
| 3 | `azul_lapis` | Faixa, portao e cupula do palacio |
| 4 | `ouro` | Cupula do santuario e remate |
| 5 | `madeira` | Porta, folha de portao e fundo de beiral |
| 6 | `pedra` | Cais, praca, adro e leito do canal |
| 7 | `vao_escuro` | Interior de porta e janela em arco |
| 8 | `telhado` | Telha de duas e quatro aguas |
| 9 | `tecido` | Toldo de mercado |
| 10 | `folha` | Reservado, sem emissao na geometria atual |
| 11 | `areia` | Mancha de chao |
| 12 | `grama` | Chao e margem do canal |
| 13 | `agua` | Agua plana do canal e do corrego, para a Ishtar animar |
| 14 | `rua` | Terra batida de rua e caminho |

A Ishtar mapeia nome para textura procedural e shader. O Marduk nao
emite UV nesta versao: quem precisar de UV gera por projecao no EET ou
espera o contrato de UV, que ainda nao existe e nao e fingido aqui.

## Binario MARDUK03

Little-endian, sem alinhamento, leitura sequencial:

```text
8 bytes   magia "MARDUK03"
u32       numero de vertices
u32       numero de triangulos
vertices  f32 x, y, z por vertice
triangulos, por triangulo:
  u32, u32, u32   indices de vertice, base zero
  u32             indice de material, tabela acima
  f32, f32, f32   normal da face, unitaria
```

Enrolamento anti-horario visto de fora. Face de beiral, fundo de faixa,
toldo e intradorso tem normal para baixo de proposito e sao contadas no
manifesto, nao sao erro de enrolamento.

## Manifesto JSON

Um objeto JSON por geracao, formato `marduk-estruturas-v1`:

- `semente`, `versao_dados`, `hash_dados`: com o que os assentamentos nasceram.
- `hash_malha`, `deterministico`: prova de que regerar da o mesmo.
- `objetos`, `casas`, `casas_unicas`: contagem e unicidade.
- `vaos`, `vaos_unicos`, `telhados`, `telhados_unicos`, `tendas`,
  `tendas_unicas`: porta, janela, telhado e tenda procedurais com
  unicidade conferida por registro quantizado. Total igual ao unico
  e garantia da fase de qualidade, ver `docs/QUALIDADE.md`.
- `pares_colisao`, `maior_transposicao_m2`: garantia de transposicao
  zero, com o numero de pares conferidos. Par com muro ou ponte nao
  entra na conta, porque os dois nascem encostados na estrutura.
- `conectados`, `total_conectividade`: BFS de portas alcancadas.
- `vertices`, `triangulos`, `triangulos_lod1`: tamanho de cada lod.
- `auditoria`: degeneradas, normais para baixo e faces duplicadas.
- `custo_raster_medio_fortran`: custo medio da grade do Fortran.
- `instancias`: contagem logica por tipo repetido, igual nos dois
  LODs, para instanciamento futuro. Inclui `coluna` e
  `coluna_com_capitel` separados, ameia, barra de grade de agua,
  travessa e montante de guarda-corpo, e a fase de qualidade:
  `parede_espessa`, `porta_procedural`, `folha_porta`,
  `janela_procedural`, `piso_interior`, `divisoria_interior`,
  `escada_interior`, `telhado_proprio`, `chamine`, `tenda_detalhada`,
  `meio_fio_rua`, `torre_adaptativa`, `torre_conectiva`,
  `passarela_torre`, `caminho_ronda` e `farol_torre`. Torre
  adaptativa, conectiva e passarela fecham uma a uma.
- `estilo`, `nucleos_aplicados`, `nucleos_total`: preset usado e
  nucleos da geracao, fracao aplicada sobre o total da maquina.
- `hardware`: perfil CPU-only aplicado, origem da escolha,
  arquitetura, sistema, endian, largura de ponteiro, RAM detectada,
  tetos de assentamentos, objetos, vertices, triangulos, amostra,
  retalho, grade de caminho, preview, mapa e heap, e `raster_fonte`
  como `fortran` ou `rust_fallback`. `limites_excedidos` declara
  estouro de objetos, vertices e triangulos contra o orcamento.
  Arquivo continua little-endian em qualquer hospedeiro, SPARC
  big-endian incluido. Detalhe em `docs/HARDWARE.md`.
- `rotas_pedestre_testadas`, `segmentos_pedestre_testados` e
  `cruzamentos_pedestre_construcao`: auditoria geometrica da rota
  de cada objeto conectado ate a praca, amostrada contra as
  pegadas com raio de 0,32 m. Cruzamento zero e garantia do
  gerador; colisao do player continua sendo do EET.
- `lotes_rejeitados_terreno`: lotes que nao nasceram por agua, rio,
  mascara ou declive do mundo, somados de todos os assentamentos.
  Zero sem mundo e zero em sitio bom.
- `quantidade_assentamentos` e `assentamentos`: lista ordenada com a
  capital primeiro, cada item com `nome`, `tipo` (capital, cidade,
  vila, aldeia ou povoado), `terreno` (planicie, costa, rio, vale ou
  montanha), `centro_mundo_x`, `centro_mundo_z`, `cota_base_m`,
  `raio_m`, `objetos`, `casas`, `distancia_agua_m`, `corrego_m`,
  `corrego_ligado`, `rio_natural`, `canal_ativo`,
  `grade_agua_muralha`, `grades_agua_muralha`,
  `travessias_agua_muralha` com lado, centro, largura e origem
  natural ou do canal de cada travessia, `pontes_rua`,
  `lotes_rejeitados_margem`, `faixa_protecao_margem_m`,
  `construcoes_na_faixa_margem`, `menor_distancia_margem_m`,
  `menor_margem_casa_borda_m`, `margem_casa_borda_m`, `depth` e
  `pai` da rede em raiz. `canal_ativo` falso com `rio_natural`
  verdadeiro quer dizer rio dentro da muralha sem canal nem corrego
  artificial, com grade inferior onde o rio atravessa; as
  travessias declaradas sao o que o EET precisa para aplicar
  escoamento e recorte de leito na plataforma. Construcao comum
  fica fora da faixa de 15 m da margem; ponte, muralha com grade,
  cais, comporta e porto sao infraestrutura da agua. O resumo
  global da disposicao fica em `auditoria_disposicao` e
  `lotes_rejeitados_margem` tambem vai no topo. Objetos e casas somados da lista
  batem com os totais do topo. Sem mundo a lista tem a cidade local
  so, no centro 0,0. Forma segue o terreno: costa, rio e vale alongam
  ao longo da curva de nivel, montanha e compacta e mais alta,
  planicie e redonda com rotacao da semente em assentamento menor, e
  capital e cidade muradas em planicie ou montanha ficam alinhadas.
  Aldeia e povoado nao tem
  muralha nem canal e a casa continua tamanho real.
- `coordenadas`: `local` sem mundo, `mundo_enki` com `--bin`. E o campo
  que decide o deslocamento no EET, zero em `mundo_enki`.
- Com mundo: `centro_mundo_x`, `centro_mundo_z` e `cota_base_m` da
  capital em metros, `mundo_arquivo` com o nome do arquivo, `mundo_chave` como
  texto hexadecimal de 16 digitos, sem passar por numero JSON para
  nao perder exatidao acima do i64, `mundo_grade`, `mundo_m` e
  `mar_m` do cabecalho. O EET le esse texto hex e tambem numero
  decimal de manifesto antigo.
- `escala_humana`: olho, porta, pe direito, casa de dois andares,
  quadra, rua e fator proporcional.
- `plataformas`: por assentamento, centro, cota, raio interno, raios
  de transicao, `escala_x`, `escala_z`, `rotacao_rad` e
  `escala_altura` da forma, para o amostrador aplicar a mesma elipse
  girada da malha.
- `rede_caminhos` e `caminhos`: ligacoes em raiz com depth e pai,
  extras de vila, pontes estruturais dimensionadas com vao, largura,
  altura de viga, pilastras, espacamento, largura de pilastra e
  guarda-corpo, zonas de limpeza de arvores e `todos_ligados`.
- `tempo_ms`: tempo da geracao completa, com os dois lods e a prova de
  determinismo.

O EET pode recusar geracao com `deterministico` falso, transposicao
maior que zero, conectados menor que o total ou
`construcoes_na_faixa_margem` maior que zero. Sao as garantias que o
Marduk assina, somadas de todos os assentamentos.

## LOD

LOD0 e LOD1 sao os mesmos assentamentos: mesma semente, mesmos
objetos, mesmas portas, mesma conectividade, mesmos grupos OBJ na
mesma ordem. Todo assentamento tem LOD0 e LOD1 de verdade, tambem
vila, aldeia e povoado, para parede espessa, vao real e interior nao
sumirem no lugar pequeno. LOD1 mantem casca externa com arremate de
topo, quadro e folha simplificados, piso e rampa, e reduz segmento
de curva, aneis de cupula e ameia. Trocar de lod nao muda colisao nem
grafo, so detalhe de silhueta. Distancia de troca e decisao do EET,
o Marduk so entrega os dois. Vertice exatamente igual e soldado antes
de gravar, nos dois arquivos, sem mudar face, grupo nem normal.

## O que ainda nao e contrato

- Corte e aterro de estrada: o corrego liga o canal interno a agua e
  a rede em raiz liga os assentamentos com caminho e ponte procedural
  dimensionada por formula declarada, mas caminho e fita sobre o
  terreno amostrado, sem terraplenagem nem norma de engenharia. Foz
  cavada no terreno do Enki tambem nao existe, o corrego assenta sobre
  a plataforma e a transicao dela.
- Recorte de leito na plataforma: a plataforma continua modificador
  eliptico do amostrador, sem recorte do rio natural dentro dela.
  Grade, faixa de margem e ponte estao na malha e no manifesto do
  Marduk, com as travessias declaradas para o EET; aplicar
  escoamento e recorte no amostrador depende da Haruna.
- Bioma por lote alem de temperatura e umidade na nota do sitio: estilo
  e escolha de quem gera, nao derivado automatico do bioma ainda.
- UV e textura: material por nome, sem UV.
- Colisao e navegacao interior, porta que abre com interacao e
  streaming por chunk. Interior visual, piso, divisoria e escada ja
  sao geometria entregue; andar dentro e prova do EET.
- Instanciamento de GPU: a contagem de instancias ja sai no manifesto,
  a geometria repetida ainda vai expandida.
- Transmissao pelo Temenanki: o binario e o manifesto sao o pacote
  natural para o servidor mandar ao cliente, mas o protocolo e do
  Temenanki, nao daqui.
