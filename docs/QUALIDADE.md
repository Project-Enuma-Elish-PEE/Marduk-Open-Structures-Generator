# Qualidade arquitetonica do Marduk

Plano pedido por Mateus em 2026-12-30: parede com grossura, porta e
janela procedurais todas diferentes, piso e escada no interior de
casa e construcao, meio-fio nas estradas internas, tenda maior e
detalhada, telhado proprio em cada casa e torre adaptativa e
conectiva.

## Fase 1, implementada nesta rodada

Orcamento antes de codar, cidade local semente 7: 478 objetos, 361
casas unicas, transposicao 0, 478 de 478 conectados, 175837
triangulos no LOD0 e 121109 no LOD1, tempo de geracao de 132 ms no
manifesto desta VM. A fase so entra se mantiver transposicao 0,
conectividade total, casa unica igual ao total e crescimento de
triangulo concentrado no LOD0. LOD1 simplifica a geometria e mantem
a contagem logica das instancias, como ameia ja fazia.

Medido depois, mesma cidade local: 478 objetos, 361 casas unicas,
3729 vaos unicos, 452 telhados unicos, 166 tendas unicas,
transposicao 0, 478 de 478 conectados, 624327 vertices soldados,
537362 triangulos no LOD0, 192662 no LOD1, cerca de 0,55 s no
manifesto desta VM, 0 degeneradas e 0 faces duplicadas. No mundo
fixture de 4096 m: 6 assentamentos, 1069 objetos, 790 casas unicas,
8180 vaos unicos, 1013 telhados unicos, 412 tendas unicas,
transposicao 0, 1069 de 1069 conectados, 1353386 vertices soldados,
1125440 triangulos no LOD0, 381454 no LOD1, cerca de 1,0 s no
manifesto. Orcamento cobrado no `validar.sh`: capital local ate
560000 e 210000, fixture ate 1200000 e 410000. Crescimento e real e
fica declarado: detalhe arquitetonico custa triangulo, LOD1 segura
a silhueta em cerca de um terco do LOD0 e vertice igual e soldado
antes de gravar. Capital sozinha passa do teto de triangulos do
perfil minimo, como ja passava em objetos planejados: capital nunca
e cortada e o estouro vai em `limites_excedidos`, sem fingir que
EeePC 701 desenha a capital cheia igual a ThinkPad P.

### Parede com grossura e abertura de verdade

Casa, mercado, palacio, santuario do zigurate e torre nascem com
casca externa e interna separadas por espessura sorteada por objeto,
revelo ligando as duas faces em cada vao e arremate no topo da
parede. No LOD0 a parede da frente e as laterais sao tesselladas em
faixas ao redor de porta e janela: o vao e abertura na malha, nao
plano escuro colado. No LOD1 fica a casca externa com arremate de topo mostrando a
grossura, e porta e janela viram quadro e folha simplificados.

### Porta e janela procedurais

Cada porta sorteia largura, altura, uma ou duas folhas, numero de
tabuas, arco ou verga reta, batente, soleira, dobradica, macaneta,
travessa e estado fechada, entreaberta ou aberta para dentro. Cada
janela sorteia largura, altura, peitoril, arco ou verga, caixilho,
montantes, travessa, folha de madeira aberta ou fechada, vidro
recuado e floreira eventual. Os parametros quantizados entram no hash da casa e em registro
proprio de vao: lote aceito so registra vao, telhado e tenda depois
de passar sem transposicao, e candidato que repete registro ou a si
mesmo redesenha com sal. Manifesto publica total e unico de vao,
telhado e tenda, e o `validar.sh` cobra igualdade.

### Interior: piso, divisoria e escada

Casa de um andar ganha piso terreo, divisoria com vao de porta,
mezanino e escada interior com degraus, espelho, longarina e
corrimao. Casa de dois andares ganha piso terreo, laje do segundo
piso com abertura da escada, vigas sob a laje, divisoria nos dois
pavimentos e escada ligando os pisos. Mercado ganha piso, mezanino
e escada. Palacio ganha dois pisos, escada larga e divisoria.
Torre ganha pisos internos e escada em caracol ao redor de um
montante central. LOD1 troca degrau por rampa e mantem piso e
contagem logica.

Interior e geometria visual nesta fase. Colisao do jogador, porta
que abre com interacao e navegacao interna sao do EET e ficam para
a fase seguinte, sem fingir que a malha sozinha resolve.

### Meio-fio nas estradas internas

Rua interna da grade ganha meio-fio de pedra dos dois lados, com
altura e largura proprias, segmentado seguindo o terreno. O
meio-fio abre vao em cruzamento, em entrada de lote sorteada e onde
a rua encontra canal, ponte ou praca. Avenida de margem e estrada
da rede em raiz mantem o acabamento que ja tinham.

### Tenda maior e detalhada

Banca de mercado vira tenda de verdade dentro da pegada declarada:
cobertura de tecido em duas aguas com caimento e costura, cumeeira,
mastros, cortina lateral parcial, cordas ate estacas, balcao,
caixas, barris, lamparina e bandeira. Duas tendas por mercado,
sorteadas por objeto, sem invadir rua nem lote vizinho.

### Telhado proprio em cada casa

Telhado deixa de ser so plano, duas aguas ou quatro aguas. Cada
casa sorteia beiral, altura, deslocamento da cumeeira, comprimento
da cumeeira nas quatro aguas, caibros aparentes, ripas ou fiadas,
rufo, chamine eventual, janela de empena e, no telhado plano,
parapeito espesso, bica e casa de escada. A pegada declarada inclui
o beiral sorteado, para a garantia de transposicao zero continuar
valendo com o telhado maior.

### Torre adaptativa e conectiva

Torre sorteia papel pelo lugar: canto e mais alta e larga, meio de
muralha e mais baixa, torre do lado do canal pode ganhar farol.
Raio, altura, contraforte, galeria, seteira, janela, porta, piso,
escada em caracol e cobertura plana ameada ou conica saem do papel
e do RNG do objeto. Cada torre monumental liga uma passarela com
tabuleiro, apoios e guarda-corpo ate a muralha, seguindo o eixo da
rua para nao cruzar casa. A porta da torre continua no grafo de
conectividade e a passarela entra na contagem de instancias.

## Fases seguintes, sem promessa de data

1. Colisao e navegacao interior no EET, com porta interativa e
   escada caminhavel provada andando, nao so desenhada.
2. Mobiliario interior por comodo e prop de rua, com orcamento de
   triangulo por assentamento e LOD por distancia de verdade.
3. Instanciamento real no EET a partir das contagens logicas que o
   manifesto ja publica, para detalhe repetido nao custar vertice
   repetido.
4. Torre ligada tambem a palacio e zigurate por galeria alta onde o
   traçado nao cruzar lote, com grafo vertical proprio.
5. Material por elemento, telha, tabua e tecido com textura da
   Ishtar por nome, sem trocar o nome de material que ela mapeia.

## Prova cobrada nesta fase

`./validar.sh` confere determinismo, transposicao 0, conectividade,
casa, vao, telhado e tenda unicos, instancias novas presentes no
manifesto local, no mundo e no perfil minimo, torre adaptativa igual
a conectiva igual a passarela, orcamento de triangulos da fase,
Java renderizando e amostras olhadas. Quadro 3D andando, clique
real e andar dentro da casa seguem prova na maquina de Mateus,
porque esta VM nao tem GPU nem display.

## Disposicao depois da qualidade

Auditoria de disposicao de 2026-12-30, depois da fase de qualidade,
corrigiu colisao que ignorava muro e ponte, rio natural com canal
artificial por cima, grade so onde o canal cruzava, construcao
encostada na margem, avenida sobre a muralha, rua sobre o rio sem
ponte, conectividade que atravessava muralha fora do portao e
limpeza de arvore que nao cobria canto de praca nem avenida de
margem. Medido depois:

- Capital local da semente 7: 455 objetos, 340 casas, 3533 vaos
  unicos, 511780 triangulos no LOD0 e 184284 no LOD1, maior
  transposicao 0 m2 entre 103264 pares e 455 de 455 conectados.
  Faixa de margem de 15 m com 0 construcoes dentro, menor distancia
  a margem de 17,84 m e menor margem de casa ate a borda de
  35,07 m.
- Fixture de mundo da semente 7 com estilo costeiro e nucleos 1/2:
  1131 objetos, 836 casas, 8582 vaos unicos, 1193988 triangulos no
  LOD0 e 398416 no LOD1, maior transposicao 0 m2 entre 148862 pares
  e 1131 de 1131 conectados. Capital e cidade com rio natural
  dentro da muralha, sem canal nem corrego artificial, 5 grades
  inferiores, 743 barras e 18 pontes de rua; menor distancia a
  margem de 18,28 m.

