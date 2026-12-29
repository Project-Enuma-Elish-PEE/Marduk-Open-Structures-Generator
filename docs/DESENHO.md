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

Peso e inteiro, nunca ponto flutuante. Selecao ponderada com inteiro e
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
forma e o manifesto conta casas e casas unicas. Na semente 7 sao 148 e
148. Se uma gramatica nova comecar a repetir casa, o numero cai e a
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
  portico nascem virados para a avenida mais proxima, nunca para o
  vizinho.
- Nada coplanar: faixa e anel com lado, topo e fundo; rua tem cota
  propria por tipo; praca e adro ficam um palmo acima do chao.
- Repeticao e contada como instancia no manifesto, ameia, coluna, vao
  em arco, abobada, escadaria, cupula e ponte, mesmo com a geometria
  ainda expandida na saida. A contagem e o contrato para o
  instanciamento futuro no EET.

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
rotacionadas. O motor confere todos os pares e mede a maior area de
transposicao. A garantia e zero, e o manifesto publica pares conferidos
e maior transposicao. Lote que invadiria praca, adro, torre, corredor de
ponte ou canal nem nasce: a exclusao e geometrica, antes da gramatica.

## Conectividade: ninguem ilhado

A cidade e um grafo: avenidas a cada 24 m, passeio do cais dos dois
lados do canal, pontes so onde a avenida tem ponte e porta de cada
objeto. BFS a partir da praca tem que alcancar a porta de todos os
objetos. O manifesto publica conectados e total; na semente 7, 198 de
198, e o mesmo nas sementes 1 a 10 e 42.

O canal segue curva de nivel com avenida de margem, porto, cais e comporta nas pontas, declive suave para fora e lote fora da varzea. So atravessa onde tem ponte,
em x igual a -48, 0 e 48 m. Avenida sem ponte termina no cais. O grafo
segue a rua de verdade, nao uma grade idealizada por cima dela.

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

Com `--bin`, o mundo entra amostrado em no maximo 1024 por lado, lido
por seek de linha dos cinco campos planares e da mascara, sem carregar
o arquivo inteiro. O `raster_custo` do Fortran roda na grade amostrada
inteira e o custo medio da janela entra na nota de cada candidato, ao
lado de fracao seca, variancia de altura, rio medio, temperatura,
umidade, altura sobre o mar e agua por perto em janela maior. Candidato
com centro molhado ou rio forte nem entra. O terreno de cada candidato
sai das mesmas estatisticas: montanha alta ou acidentada, rio com campo
de rio na janela, costa com agua de verdade perto e cota baixa, vale
com desvio moderado, planicie no resto. Mesmo mundo e mesma semente,
mesmos assentamentos.

Nao e uma cidade so. A quantidade escala com o lado do mundo com teto
por desempenho, 9 na fixture de 4096 m e 25 num mundo de 12000 m. A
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

Perfil por tipo: capital com raio de 160 m, cidade 128 m, vila 80 m,
aldeia 56 m e povoado 40 m. Capital e cidade tem muralha, canal,
zigurate, palacio e torres, cidade com densidade de lote menor. Vila
guarda o zigurate sem muralha nem canal. Aldeia e povoado sao recorte
circular menor, pracinha no centro, sem monumental, casa tamanho real
e densidade propria. Forma segue o terreno: costa, rio e vale alongam
ao longo da curva de nivel, perpendicular ao gradiente da altura;
montanha e compacta e mais alta; planicie e redonda com rotacao da
semente. Capital fica redonda e sem rotacao, como sempre. Entropia e
por assentamento, semente derivada da semente do mundo e do indice, e
os hashes de casa sao compartilhados entre assentamentos: nenhuma casa
igual no mundo inteiro.

Escolhido cada centro, um retalho fino de 384 m ao redor dele e lido
por seek de segmento de linha, com passo de pelo menos 1,5 m. A cota
base e a mediana do terreno seco dentro do raio, nunca abaixo do mar
mais 1,2 m. A plataforma fica na cota e transiciona suave para o
terreno real na borda da pegada, quad sob a agua do Enki vira agua. A
fundacao continua vindo do raster do Fortran sobre a grade local ja
assentada. Lote sobre agua, rio acima de 0,30, mascara fora, altura no
mar ou declive acima de 0,55 nao nasce e e contado em
`lotes_rejeitados_terreno`, somado de todos os assentamentos.

Desempenho manda no desenho: capital e cidade geram LOD0 e LOD1, vila,
aldeia e povoado geram so a malha LOD1 e repetem nos dois arquivos. A
prova de determinismo interna regenera so a capital e compara o hash;
o `validar.sh` ainda compara o hash da malha inteira entre execucoes.
Na fixture de 4096 m sao 9 assentamentos, 478 objetos, 362 casas
unicas, 143495 triangulos no LOD0 e 105224 no LOD1, cerca de 0,64 s.
Num mundo sintetico de 12000 m sao 25 assentamentos e 298153
triangulos em cerca de 1,65 s.

## Estilo e nucleos

Estilo e preset fechado no codigo: mesopotamico, vila, deserto e
costeiro. Ele muda a paleta do MTL e a gramatica da casa, peso de
telhado plano, duas aguas e quatro aguas, chance de faixa azul e de
parede quente. Deserto e quase todo telhado plano ameado, costeiro
puxa quatro aguas e faixa, vila puxa duas aguas. Nome de material nao
muda, a Ishtar mapeia igual. O mesopotamico mantem o sorteio historico,
entao a cidade local da semente 7 nao mudou com a chegada dos estilos.

`--nucleos` aceita fracao do total, todos ou numero direto. Com a opcao
dada, o processo se reexecuta sob `taskset` com guarda no ambiente para
nao reexecutar em loop, `OMP_NUM_THREADS` acompanha para o Fortran e os
numeros originais viajam no ambiente, porque depois do corte de
afinidade a maquina parece menor. O manifesto registra aplicados e
total. A geracao em si continua deterministica com qualquer numero de
nucleos: RNG por objeto nao depende de ordem nem de paralelismo.

## LOD

LOD0 e o assentamento cheio. LOD1 e o mesmo assentamento, mesma
semente, mesmos objetos e mesma conectividade, com menos segmentos nas
curvas, cupula com menos aneis e ameia trocada por parapeito continuo
para nao sumir em pop. Na cidade local da semente 7: 63686 triangulos
no LOD0, 41582 no LOD1. Com mundo, capital e cidade tem os dois LODs
de verdade e os assentamentos menores repetem a malha LOD1 nos dois
arquivos. LOD nao e outro assentamento, e a mesma forma com menos
detalhe, gerada pela mesma gramatica com o parametro de lod.
