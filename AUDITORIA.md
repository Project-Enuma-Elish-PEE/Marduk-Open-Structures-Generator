# Auditoria visual do gerador de estruturas

Registro historico de 2026-12-29, com os numeros daquela data. Em
2026-12-30 uma auditoria de codigo corrigiu lote invadindo a rua,
forma da capital na prova de determinismo e nas plataformas, pesos
fracionarios aceitos em silencio, instancias contadas so no LOD
principal, legenda do mapa cobrindo assentamento e escrita lenta do
OBJ, com amostras e numeros novos no README. O relato abaixo fica
como estava.

Pedido de Mateus em 2026-12-29: rasterizar a imagem toda cacando
inconsistencia, sem ele listar uma por uma. Metodo: preview Java ganhou
azimute, centro, zoom e modo costas, que pinta de magenta face com normal
virada para longe da camera. Cidade renderizada em 0, 90, 180 e 270 graus,
zooms de portao, ponte, palacio, rua e zigurate, sementes 1, 3, 7 e 42,
LOD0 e LOD1, antes e depois. As pastas de antes e depois ficaram locais e
nao entraram no repositorio; as amostras versionadas sao as do depois.

## Achados do antes e correcao

1. Enrolamento invertido em quase toda primitiva. Modo costas: 534511
   pixels magenta de 1470000, so abobada e tampa de cilindro certas. A luz
   do preview usava valor absoluto e escondia o defeito. Correcao:
   enrolamento de quad e poly invertido, abobada e intradorso compensados,
   luz com sinal no preview. Depois: 3108 pixels magenta, resto e fundo de
   toldo, beiral e intradorso legitimo. OBJ ganhou normal por face e o
   binario ganhou normal por face, hoje MARDUK03.
2. Porta, janela, coluna e banca na face de tras, viradas para o vizinho e
   nao para a rua. Santuario do zigurate so tinha duas portas. Correcao:
   transformacao com rotacao de quartos de volta, frente para a avenida
   mais proxima, janela lateral, porta do santuario nos quatro lados,
   janela seguindo a inclinacao da parede sem flutuar.
3. Portao ilha: vao de 49 m na muralha, portao azul solto no meio, arco
   escuro fechando a passagem, portao leste e oeste sem arco. Correcao:
   muralha continua ate o portao, pilares de tijolo, verga com faixa,
   moldura de arco dos dois lados, umbral, folhas de madeira abertas e
   passagem livre.
4. Ponte ao longo do canal, tabuleiro flutuando e arco solto. Correcao:
   tres pontes atravessando o canal nas avenidas com ponte, tabuleiro
   espesso com fascia, intradorso, parapeito, fechamento de ponta e
   encontros nas margens. Avenida sem ponte termina no cais.
5. Ameia flutuando fora do topo recuado da muralha e assimetrica na casa,
   bloqueando a chegada da escada no terraco. Correcao: distribuicao por
   igual, recuo da borda, vao no meio do lado para escada, LOD1 com
   parapeito continuo em vez de ameia sumindo no pop.
6. Faixa azul coplanar com o terraco do zigurate, cintilacao azul e branca
   no zoom. Anel da torre solto ao redor do fuste. Correcao: faixa como
   anel com lado, topo e fundo, abaixo do terraco; anel da torre no raio
   real daquela altura, cornija e fundo de beiral do cone.
7. Rua sem geometria, avenida dentro do canal, norte do canal vazio,
   estrada atravessando a muralha em toda avenida na segunda passada.
   Correcao: fita de rua com cota propria por tipo sem coplanar em
   cruzamento, passeio do cais, praca, adro, fora da muralha so estrada
   do portao, fileira norte com frente para o cais, grafo de
   conectividade seguindo rua e ponte de verdade.
8. Terreno ondulado dentro da cidade: fundacao no minimo enterrava um
   lado e flutuava o outro, junta de muralha em degrau, agua do canal
   inclinada. Correcao: plataforma da cidade em cota unica dentro da
   muralha, ondulacao fora, leito, agua plana e cais de pedra.
9. Mercado com abobada azul igual portao e cupula, coluna sem viga, banca
   bloqueando arco e, nas sementes 1, 3 e 42, banca atravessando a rua e
   transpondo a do vizinho. Correcao: abobada de tijolo assentada em
   cornija, viga sobre coluna, toldo, banca lateral menor, mercado menor.
10. Ruina era bloco cinza com pino dourado. Palacio com cupula sem tambor
    e portico sem viga na face de tras. Correcao: podio, parede quebrada,
    coluna com capitel so na inteira, coluna caida deitada, entulho;
    palacio no centro da quadra com tambor, viga e frente para a rua.
11. Amostra LOD1 despedaçada era imagem velha que o run.sh nao regenerava.
    Correcao: run.sh regenera LOD1 e modo costas junto das outras.
12. Telhado sem beiral, empena na borda flutuando, cupula com tampa
    interna em cada anel, anexo vermelho vazando na parede. Correcao:
    fundo de beiral, empena recuada, tampa so no anel final, anexo
    deslocado com telhado de telha.

## Medido depois, semente 7, 1 nucleo

- 198 objetos, 148 casas e 148 hashes unicos, transposicao maior 0 m2,
  conectados 198 de 198, deterministico.
- 63686 triangulos LOD0 e 41582 LOD1. Subiu dos 49178 e 26047 do antes
  porque rua, cais, portao, ponte e faixa viraram geometria de verdade.
- Auditoria da malha no manifesto: 0 degeneradas, 0 faces duplicadas,
  3150 normais para baixo, que sao beiral, fundo de faixa e toldo e
  intradorso.
- Geracao completa com LOD0, LOD1 e prova de determinismo: cerca de
  0,28 s nesta VM em 1 nucleo.
- Sementes 1 a 10 e 42: transposicao 0, conectados 198 de 198 e casas
  unicas em todas.

## Limites que restam, nomeados

- Grade de avenidas regular ainda, sem tensor field nem quarteirao formal.
- Sem interior, sem UV nem textura Ishtar, sem ler o bin do Enki neste
  motor, sem streaming.
- Escada do zigurate e massa solida com perfil de rampa lateral.
- Instancia contada e geometria repetida expandida no OBJ.
- Preview isometrico nao prova quadro 3D do EET. Prova visual seguinte e
  integrar pelo contrato em `docs/INTEGRACAO-EET.md` e olhar na maquina
  de Mateus, com autorizacao dele e da Haruna.

## Nota de 2026-12-30, disposicao

Auditoria de disposicao no mesmo dia corrigiu os pontos de
colisao, rio natural, grade de escoamento, faixa de protecao da
margem, casa longe da borda, limpeza de arvore e rede em raiz
com ponte. Numeros medidos e limites ficam no README e em
`docs/QUALIDADE.md`; o relato acima continua sendo o registro da
auditoria anterior.
