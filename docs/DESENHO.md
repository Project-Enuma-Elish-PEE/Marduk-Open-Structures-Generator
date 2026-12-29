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

O canal corta a cidade em z igual a 72 m e so atravessa onde tem ponte,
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
e a estrada do portao segue o terreno. Quando a entrada de altura do
Enki entrar, ela substitui o raster analitico local sem mudar o resto:
a interface ja e grade de altura mais celula.

## LOD

LOD0 e a cidade cheia. LOD1 e a mesma cidade, mesma semente, mesmos
objetos e mesma conectividade, com menos segmentos nas curvas, cupula
com menos aneis e ameia trocada por parapeito continuo para nao sumir
em pop. Na semente 7: 63686 triangulos no LOD0, 41582 no LOD1. LOD nao
e outra cidade, e a mesma forma com menos detalhe, gerada pela mesma
gramatica com o parametro de lod.
