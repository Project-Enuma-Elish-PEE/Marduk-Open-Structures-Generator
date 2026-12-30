# Desenho do Marduk

Como a cidade nasce, e por que as garantias do manifesto sao provaveis e
nao promessa.

## Arquetipos e peso inteiro

O registro de arquetipos e um array ordenado e fechado no codigo:
`casa`, `mercado`, `palacio`, `templo`, `torre`, `muro`, `ponte`,
`ruina`. A ordem do registro e parte do formato: ela fixa o indice de
cada familia na selecao e nos dados.

Os pesos vivem em `dados/pesos.csv`, fora do codigo, com versao na
primeira linha:

```csv
versao,1
arquetipo,peso_base,peso_centro,peso_margem,custo
casa,620,70,110,10
mercado,90,260,150,45
```

Peso e inteiro, nunca ponto flutuante. A leitura e estrita nos dois
lados, motor e editor Java: peso fracionario, negativo, acima de
1000000, arquetipo desconhecido ou duplicado e versao ou cabecalho
duplicado sao erro limpo com numero da linha, nunca zero silencioso.
Tabela parcial vale, arquetipo ausente pesa zero. Selecao ponderada com inteiro e
exata em qualquer maquina: soma os pesos da zona, sorteia um inteiro no
intervalo e anda no array ordenado. Nada de erro de arredondamento
mudando a cidade entre o servidor e o cliente, e nada de ordem de
iteracao de mapa entrando no sorteio.

A zona depende da distancia ao centro: centro, residencial e margem tem
pesos proprios. Mercado e palacio pesam no centro, muro e ponte pesam na
margem. O custo por arquetipo sai no `saida/validacao.csv` ao lado dos
observados, para conferencia estatistica fora do motor.

Editar peso pelo editor Java sobe a versao dos dados. O manifesto guarda
versao e hash dos dados, entao uma cidade sempre diz com qual tabela
nasceu.

## RNG por objeto e entropia

Nao existe um RNG global andando pela cidade. Cada objeto tem o seu,
counter-based: a semente do objeto e o splitmix da semente da cidade
misturada com o id do objeto. Consequencias diretas:

- O objeto nao depende da ordem em que os vizinhos foram gerados.
- Regerar um lote so, ou gerar em paralelo, da o mesmo resultado.
- Mudar um lote nao embaralha a cidade inteira.
- A gramatica da familia consome o RNG do proprio objeto: dimensoes,
  altura, tipo de telhado, faixa, anexo, coluna, vaos. E dai que vem a
  entropia da casa.

Unicidade e conferida, nao esperada: cada casa emite um hash da sua
forma e o manifesto conta casas e casas unicas. Na semente 7 sao 361 e
361. Se uma gramatica nova comecar a repetir casa, o numero cai e a
validacao acusa.

Determinismo e provado a cada execucao: o motor gera a cidade duas vezes
e compara o hash da malha, que entra no manifesto como `deterministico`.
`./validar.sh` ainda roda o binario duas vezes e compara o manifesto
entre execucoes.

## Geometria: formas geometricas, nao bloquinhos

Cada familia e uma gramatica sobre primitivas com poucos triangulos:
tronco quadrilatero inclinado para parede que recua, prisma para
telhado de duas aguas, telhado de quatro aguas, cilindro afunilado para
torre e fuste, cone, cupula por aneis, abobada de meio cilindro, arco
segmentado para ponte e vao, coluna com base, fuste e capitel,
escadaria degrau a degrau e ameia distribuida por igual.

Regras que a auditoria visual cobrou e o codigo mantem:

- Enrolamento anti-horario visto de fora, normal por face no OBJ e no
  binario. O modo costas do preview pinta face invertida de magenta e
  caiu de 534511 para 3108 pixels, resto legitimo de beiral e
  intradorso.
- Frente local e +z, com rotacao de quartos de volta. Porta, janela e
  portico nascem virados para a rua mais proxima, nunca para o
  vizinho. O centro do lote fica na metade util da quadra de 30 m e
  casa, mercado e ruina cabem nela sem invadir a rua de 7 m.
- Nada coplanar: faixa e anel com lado, topo e fundo; rua tem cota
  propria por tipo; praca e adro ficam um palmo acima do chao.
- Repeticao e contada como instancia logica no manifesto, ameia,
  coluna, coluna com capitel, vao em arco, abobada, escadaria, cupula,
  ponte, barra de grade de agua, travessa e montante de guarda-corpo,
  igual nos dois LODs mesmo quando o LOD1 simplifica a geometria, e
  mesmo com a geometria ainda expandida na saida. A contagem e o
  contrato para o instanciamento futuro no EET.

## O zigurate

O templo e um zigurate: piramide quadrilatera de andares recuados, cada
andar um tronco inclinado com faixa azul em anel e ameias no terraco,
escadaria centralizada nos quatro lados com vao na ameia para a chegada,
e santuario no topo com porta nos quatro lados e cupula dourada. Ele
fica na origem, no meio da praca, e a cidade se organiza ao redor: lote
perto demais do centro nao nasce, e a zona de peso muda com a distancia
a ele.

O palacio segue a mesma lingua com cupula azul sobre tambor, portico com
viga sobre colunas e adro proprio. Mercado e abobada de tijolo assentada
em cornija, com viga sobre colunas, toldo e banca lateral que nao invade
a rua. Ruina e podio, parede quebrada, coluna inteira com capitel,
coluna caida deitada e entulho, sem pino dourado.

## Colisao: transposicao zero

Cada objeto registra caixa no plano, centro, largura e profundidade ja
rotacionadas. O motor confere os pares entre objetos e mede a maior
area de transposicao, fora par com muro ou ponte, que nasce encostado
na estrutura de proposito. A garantia e zero, e o manifesto publica pares conferidos
e maior transposicao. Lote que invadiria praca, adro, torre, corredor de
ponte ou canal nem nasce: a exclusao e geometrica, antes da gramatica.

## Conectividade: ninguem ilhado

A cidade e um grafo: quadras de 30 m com rua de 7 m, passeio do cais
dos dois lados do canal, pontes so onde a rua tem ponte e porta de
cada objeto. BFS a partir da praca tem que alcancar a porta de todos
os objetos. O manifesto publica conectados e total; na semente 7, 478
de 478, e o mesmo nas sementes 1 a 10 e 42, com transposicao 0 e casa
unica igual ao total de casas em todas elas.

Conectado no BFS nao basta: cada rota da porta ate a praca e
amostrada segmento a segmento contra as pegadas, com raio de
0,32 m, o mesmo da capsula do player no EET. Porta so liga em no
de rua com o trecho de saida livre, aresta de avenida que
atravessa construcao sai do grafo, inicio fica fora de pegada e
torre liga pela passarela ate a ronda. O manifesto publica
`rotas_pedestre_testadas`, `segmentos_pedestre_testados` e
`cruzamentos_pedestre_construcao`, e o validar cobra cruzamento
zero. Ideia reimplementada do teste de caminhos de pedestre da
cidade do Space3d (Apache-2.0), sem codigo dele. O lote
recursivo, a altura por gaussiana de centro e a parede
compartilhada escondida de la nao entraram: quadra de 30 m com
quatro sublotes, escala humana mesopotamica e parede espessa com
interior ja resolvem melhor aqui, e trocar quebraria margem de
rio, borda e unicidade por objeto.

O canal segue curva de nivel com rua de margem, porto, cais e
comporta nas pontas, declive suave para fora e lote fora da varzea. So
atravessa onde tem ponte. Rua sem ponte termina no cais. O grafo segue
a rua de verdade, nao uma grade idealizada por cima dela. Avenida
interna nao nasce sobre a muralha nem fora dela; so a estrada do
eixo sai pelo portao. Onde a agua atravessa a muralha, canal ou rio
natural em qualquer lado, a passagem abre na largura medida e ganha
grade inferior de escoamento com barras, travessas baixas e soleira
submersa. Rua cruzando rio natural com margem seca dos dois lados
vira ponte estrutural; rua correndo dentro do rio nao e desenhada
sobre a agua.

## Fortran no raster

Declive, curvatura e custo de estrada sao conta de grade, e grade e
Fortran: `fortran/raster.f90` recebe arrays lineares contiguos por
`bind(C)`, sem alocacao, e devolve declive, curvatura e custo por
celula, mais cota e profundidade de fundacao por objeto. O Rust chama,
o Fortran calcula, ninguem copia grade a toa.

Dentro da muralha o terreno assenta em plataforma de cota unica, para
fundacao nao enterrar um lado e flutuar o outro. Fora, a ondulacao volta
e a estrada do portao segue o terreno.

## Assentamentos no mundo do Enki

Com `--bin`, o mundo entra amostrado pelo perfil de hardware, de
256 por lado no minimo a 1024 no alto, lido
por seek de linha dos cinco campos planares e da mascara, sem carregar
o arquivo inteiro. O `raster_custo` do Fortran roda na grade amostrada
inteira e o custo medio da janela entra na nota de cada candidato, ao
lado de fracao seca, variancia de altura, rio medio, temperatura,
umidade, altura sobre o mar e agua por perto em janela maior. A
distancia ate a agua sai de transformada chamfer de oito vizinhos em
duas passadas, simetrica: margem a nordeste pesa igual a margem a
noroeste, sem diagonal castigada na nota. Candidato
com centro molhado ou rio forte nem entra. O terreno de cada candidato
sai das mesmas estatisticas: montanha alta ou acidentada, rio com campo
de rio na janela, costa com agua de verdade perto e cota baixa, vale
com desvio moderado, planicie no resto. Mesmo mundo e mesma semente,
mesmos assentamentos.

Nao e uma cidade so. A quantidade escala com o lado do mundo com teto
de 24 por desempenho, 6 na fixture de 4096 m e 19 num mundo de
12000 m pelo alvo do plano. Mundo menor que 812 m de lado e recusado
com erro limpo, porque a pegada da capital tem raio de 400 m; para
cidade sem mundo, a cidade local dispensa o bin. A
capital fica com o melhor sitio, com limiares de fracao seca descendo
em degraus de 0,98 a 0,75 e desempate da semente minusculo para nao
trocar sitio bom por sitio ruim. Os demais se espalham por grade sobre
o mundo inteiro: uma celula por vez, sempre a que fica mais longe do
que ja foi escolhido, entre os melhores da celula, com bonus para
terreno ainda nao representado e espacamento minimo sem transposicao
entre pegadas. Tipo maior vai para sitio de nota maior, com penalidade
para sitio colado na capital. Conflito de margem ou espacamento com o
raio de verdade rebaixa o tipo ate caber, ou descarta o assentamento.
`--centro x,z` forca o centro da capital e os demais seguem pelo mundo.

Perfil por tipo, raio de pegada em metros: capital 400, cidade 330,
vila 230, aldeia 170 e povoado 130. Capital e cidade tem muralha, canal,
zigurate, palacio e torres, cidade com densidade de lote menor. Vila
guarda o zigurate sem muralha nem canal. Aldeia e povoado sao recorte
circular menor, pracinha no centro, sem monumental, casa tamanho real
e densidade propria. Forma segue o terreno: costa, rio e vale alongam
ao longo da curva de nivel, perpendicular ao gradiente da altura;
montanha e compacta e mais alta; planicie e redonda com rotacao da
semente em assentamento menor, e capital e cidade muradas em
planicie ou montanha ficam alinhadas, para o canto da muralha
quadrada nao girar para dentro do rio que o sitio evitou. A forma
vale para a capital tambem, e a prova de
determinismo interna regenera a capital com a forma dela, nao com
identidade. A plataforma no manifesto declara escala e rotacao da
forma para o amostrador aplicar a mesma elipse girada. Entropia e
por assentamento, semente derivada da semente do mundo e do indice, e
os hashes de casa sao compartilhados entre assentamentos: nenhuma casa
igual no mundo inteiro.

Escolhido cada centro, um retalho fino ao redor dele e lido por seek
de segmento de linha, com janela cobrindo a pegada inteira do
assentamento e passo de pelo menos 1,5 m. A cota
base e a mediana do terreno seco dentro do raio, nunca abaixo do mar
mais 1,2 m. A plataforma fica na cota e transiciona suave para o
terreno real na borda da pegada, quad sob a agua do Enki vira agua. A
fundacao continua vindo do raster do Fortran sobre a grade local ja
assentada. Lote sobre agua, rio acima de 0,30, mascara fora, altura no
mar ou declive acima de 0,55 nao nasce e e contado em
`lotes_rejeitados_terreno`, somado de todos os assentamentos, lido na
coordenada do mundo depois da forma, para casa girada ou alongada
nao nascer no rio com lote aprovado em outro lugar. Construcao comum
tambem nao nasce dentro da faixa de protecao de 15 m de margem,
medida da borda da pegada ja sorteada ate agua natural, canal ou
corrego, e lote barrado pela faixa e contado em
`lotes_rejeitados_margem`; monumento que furaria a faixa nao nasce,
em vez de nascer dentro do rio. Espacamento entre assentamentos e
margem contra a borda do mundo usam o raio efetivo depois da forma,
com alongamento de costa, rio e vale contando.

Qualidade manda no desenho: todo assentamento gera LOD0 e LOD1 de
verdade, tambem vila, aldeia e povoado, porque parede espessa, vao
real e interior nao podem sumir no assentamento pequeno. A prova de
determinismo interna regenera so a capital e compara o hash; o
`validar.sh` ainda compara o hash da malha inteira entre execucoes.
Na fixture de 4096 m, semente 7 e estilo costeiro, sao 6
assentamentos, 1131 objetos, 836 casas unicas, 8582 vaos unicos, 1057
telhados unicos, 416 tendas unicas, transposicao 0 contando
construcao contra muro e ponte, conectados 1131 de 1131, 1421074
vertices soldados, 1193988 triangulos no LOD0 e 398416 no LOD1,
cerca de 1,1 s no manifesto desta VM, com faixa de margem livre,
menor distancia a margem de 18,28 m e capital e cidade com rio
natural dentro da muralha sem canal artificial. Orcamento da fase
no `validar.sh`: ate 1200000 no LOD0 e 410000 no LOD1 na fixture.

## Estilo e nucleos

Estilo e preset fechado no codigo: mesopotamico, vila, deserto e
costeiro. Ele muda a paleta do MTL e a gramatica da casa, peso de
telhado plano, duas aguas e quatro aguas, chance de faixa azul e de
parede quente. Deserto e quase todo telhado plano ameado, costeiro
puxa quatro aguas e faixa, vila puxa duas aguas. Nome de material nao
muda, a Ishtar mapeia igual. O mesopotamico mantem o sorteio historico,
entao a cidade local da semente 7 nao mudou com a chegada dos estilos.

`--nucleos` aceita fracao do total, todos ou numero direto. Com a opcao
dada, o processo prova o `taskset` antes e so se reexecuta sob ele se
a prova passar, com guarda no ambiente para nao reexecutar em loop;
se a afinidade da maquina nao deixar, ou se nao houver `taskset`
como no Solaris, avisa e segue so com `OMP_NUM_THREADS`, que
acompanha para o Fortran. Os numeros originais viajam no ambiente,
porque depois do corte de afinidade a maquina parece menor. O
manifesto registra aplicados e total. A geracao em si continua
deterministica com qualquer numero de nucleos: RNG por objeto nao
depende de ordem nem de paralelismo.

## Hardware adaptativo

Perfil `minimo`, `baixo`, `medio` e `alto`, com deteccao automatica
e precedencia de CLI sobre ambiente, corta amostra do mundo, passo
do retalho, grade da rede, assentamentos planejados, orcamento de
objetos, threads, preview e heap do Java. Capital nunca e cortada e
estouro vai declarado no manifesto. Lote nasce em malha temporaria
e so entra se a pegada declarada nao transpoe objeto ja posto, para
a garantia de transposicao zero nao depender de rejeicao de terreno
nem de perfil. Tabela completa, fallbacks e endian em
`docs/HARDWARE.md`.

## LOD

LOD0 e o assentamento cheio: casca interna, abertura real, tabua,
montante, divisoria, degrau e detalhe fino. LOD1 e o mesmo
assentamento, mesma semente, mesmos objetos e mesma conectividade,
com casca externa e arremate de topo, quadro e folha simplificados,
rampa no lugar do degrau, menos segmentos nas curvas, cupula com
menos aneis e ameia trocada por parapeito continuo para nao sumir em
pop. Contagem logica de instancia e igual nos dois. Na cidade local
da semente 7: 511780 triangulos no LOD0, 184284 no LOD1 e 592981
vertices depois da solda de vertice exatamente igual. Com mundo, todo
assentamento tem os dois LODs de verdade. LOD nao e outro
assentamento, e a mesma forma com menos detalhe, gerada pela mesma
gramatica com o parametro de lod.

## Rede em raiz, corrego e limpeza de arvores

Entre assentamentos, a rede e em raiz: capital em depth 0, todo o
resto comeca em depth -1 e so quem esta em depth -1 pode ser alvo da
proxima ligacao. Cada rodada roda Dijkstra multissource a partir da
rede pronta sobre grade pre-amostrada do mundo, com custo de agua,
declive e pegada alheia, entao o ramal novo nasce do tronco mais
barato e compartilha raiz. Quem ja esta sobre o tronco liga direto.
Ponte de caminho sobre agua e procedural e dimensionada pelo vao:
nenhum vao parcial passa de 18 m, pilastra, viga, largura e
guarda-corpo de 1,1 m saem de formula declarada no manifesto, nao de
norma de engenharia. A fita e recortada dentro da pegada real do
assentamento, quadrado da muralha com escala e rotacao da forma, e
ponte de caminho, simples ou estrada, nasce tambem dentro da pegada,
com encontro na margem, sem avancar sobre a faixa de protecao.

Capital e cidade ligam o canal interno a agua por corrego achado com
Dijkstra na grade amostrada, sem atravessar a propria pegada; rio
natural dentro da muralha suprime canal, porto, cais, comporta e
corrego artificial, e agua so perto, fora da muralha, nao suprime
nada. Casa nao nasce colada na borda: centro do lote a pelo menos
40 m da muralha ou do raio de recorte, margem medida declarada por
assentamento no manifesto. Colisao conta construcao contra muro e
contra ponte, e conectividade respeita muralha, portao, canal, agua
natural, ponte pelas duas margens e caminho de ronda quebrado nas
travessias; porta sem rua perto nao conta como conectada.

Rua, estrutura ate o canto da pegada, praca e adro inteiros, canal
cobrindo avenida de margem, corrego cobrindo a areia, muralha e
trecho de caminho desenhado geram zonas em `limpeza-arvores.csv`,
circulos e segmentos com largura em coordenadas do mundo, no mesmo
formato de sempre, para quem mostra apagar arvore do scatter dentro
delas.
