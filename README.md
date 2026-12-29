# Marduk Open Structures Generator

Gerador procedural de estruturas do Project Enuma Elish: cidade murada com
zigurate, palacio, mercado abobadado, casas entropicas, torres, portoes,
pontes em arco sobre canal e ruinas, gerada de forma deterministica a
partir de uma semente e de uma tabela de pesos inteiros.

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
- Java, `java/PreviewEditor.java`: preview isometrico com z-buffer e
  editor Swing de pesos. Salvar peso sobe a versao dos dados. Java nao
  gera geometria, so mostra e edita.
- Dados, `dados/pesos.csv`: peso base, peso de centro, peso de margem e
  custo por arquetipo, com versao e hash no manifesto.
- Validacao estatistica separada: `saida/validacao.csv` com peso, custo
  e observados por arquetipo, pronto para conferencia externa.

## Formas, nao bloquinhos

Primitivas geometricas especificas emitidas com poucos triangulos:
tronco quadrilatero inclinado, prisma de telhado de duas aguas, telhado
de quatro aguas, cilindro afunilado, cone, cupula por aneis, abobada de
meio cilindro, arco de ponte segmentado, vao de porta e janela com topo
em arco, coluna com base, fuste afunilado e capitel, escadaria degrau a
degrau e ameia. Repeticao contada como instancia no manifesto: coluna,
ameia, vao em arco, abobada, escadaria, cupula e ponte. LOD1 reduz
segmento de curva e troca ameia por parapeito continuo, sem pop.

Familias: casa entropica com telhado plano ameado, duas aguas ou quatro
aguas, faixa azul, anexo abobadado e coluna eventual; mercado abobadado
com colunas; palacio com cupula; zigurate como piramide quadrilatera de
andares recuados com escadaria centralizada nos quatro lados e santuario
com cupula; torre cilindrica com cone; muralha com portao em arco e
torres cilindricas; ponte em arco sobre canal; ruina com colunas
quebradas.

![Centro e zigurate](amostras/centro-zigurate.png)

## Garantias medidas

Semente 7, 1 nucleo, depois da auditoria visual completa em
`AUDITORIA.md`:

- 198 objetos, 148 casas e 148 hashes de casa unicos: nenhuma casa
  repetida, a entropia e por objeto.
- 18721 pares de colisao conferidos, maior transposicao 0 m2. Sementes
  1 a 10 e 42 tambem com transposicao 0.
- Conectividade por BFS no grafo de avenidas, passeio do cais, pontes e
  portas: 198 de 198 conectados. Canal so atravessa onde tem ponte.
- 121761 vertices, 63686 triangulos no LOD0 e 41582 no LOD1.
- Geracao completa com LOD0, LOD1 e prova de determinismo: cerca de
  0,28 s em 1 nucleo. Hash de malha igual nas duas geracoes.
- Auditoria da malha no manifesto: 0 degeneradas, 0 faces duplicadas.
- Instancias contadas: 2352 ameias, 1106 vaos em arco, 224 colunas com
  capitel, 30 abobadas, 4 escadarias, 2 cupulas e 3 pontes em arco.
- Custo raster medio do Fortran: 1,563800.

![LOD1 da mesma cidade](amostras/cidade-lod1.png)

## Uso

Um comando, com deteccao de toolchain como na Ishtar:

```bash
./run.sh            # compila, gera a cidade e as amostras
./run.sh preview    # o mesmo e abre o preview Java
./run.sh smoke      # compila e gera, sem Java e sem janela
./validar.sh        # smoke com determinismo e garantias conferidas
```

`run.sh` procura cargo no PATH ou no rustup, Java 17 ou maior para o
preview e gfortran no ambiente, no PATH ou na toolchain portatil
compartilhada com Ishtar e EET em `~/.cache/enuma-elish/toolchain`. Se
faltar gfortran, baixa a toolchain portatil para a pasta do usuario, sem
sudo, uma vez so.

Direto pelo cargo tambem funciona, com gfortran instalado:

```bash
cargo run --release -- --semente 7 --dados dados/pesos.csv
```

## Saida

Gerada em `saida/`, fora do versionamento:

- `cidade.obj` e `cidade.mtl`: LOD0, normal por face, material por nome.
- `cidade-lod1.obj` e `cidade-lod1.mtl`: LOD1 da mesma cidade.
- `cidade.bin` e `cidade-lod1.bin`: binario MARDUK03 para o EET.
- `manifesto.json`: semente, versao e hash dos dados, hash da malha,
  determinismo, contagens, transposicao, conectividade, auditoria e
  instancias.
- `validacao.csv`: peso, custo e observados por arquetipo.

Formato, coordenadas, materiais e LOD estao contratados em
`docs/INTEGRACAO-EET.md`. O desenho interno, arquetipos, peso inteiro,
RNG por objeto e conectividade, esta em `docs/DESENHO.md`.

## Limites honestos

- Terreno raster analitico local: o Marduk ainda nao le o mundo do Enki.
  A entrada de altura e bioma do Enki e o proximo contrato, nao fingido
  aqui.
- Grade de avenidas regular, sem tensor field, Voronoi ou subdivisao
  formal de quarteirao. Rua tem fita na malha e grafo seguindo ponte e
  cais.
- Sem interior, sem UV nem textura da Ishtar, sem streaming por chunk.
  Material sai por nome para a Ishtar mapear.
- Instancia e contada e a geometria repetida ainda vai expandida no OBJ
  e no binario. Instanciamento de GPU e contrato futuro com o EET.
- Preview isometrico nao prova o quadro 3D do EET. A prova visual e
  integrar pelo contrato e olhar no EET, na maquina de quem testa.

## Licenca

AGPL-3.0, igual a Ishtar e ao EET. Texto completo em `LICENSE`.
