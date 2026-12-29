# Contrato de integracao com o EET

O que o Marduk entrega, em que formato, para o Enuma Elish Tests montar
mundo do Enki, shaders da Ishtar e estruturas do Marduk no mesmo quadro.
Este contrato e a fronteira: o EET nao le o codigo do Marduk, le estes
arquivos; o Marduk nao desenha, entrega geometria, material por nome e
manifesto.

## Arquivos de saida

Gerados em `saida/` a cada execucao:

| Arquivo | Conteudo |
| --- | --- |
| `cidade.obj`, `cidade.mtl` | LOD0 em Wavefront OBJ, normal por face |
| `cidade-lod1.obj`, `cidade-lod1.mtl` | LOD1 da mesma cidade |
| `cidade.bin`, `cidade-lod1.bin` | Binario MARDUK03, mesmo conteudo, leitura direta |
| `manifesto.json` | Semente, hashes, contagens e garantias da geracao |
| `validacao.csv` | Peso, custo e observados por arquetipo |

OBJ e o formato de conferencia, abre em qualquer ferramenta. O binario e
o formato de carga do EET. Os dois carregam a mesma malha, vertice a
vertice, e o manifesto diz se a geracao foi deterministica.

## Coordenadas, unidade e origem

- Unidade: metro, em tudo. Casa tem largura de lote, avenida tem 5,5 m,
  muralha tem 208 m de lado.
- Eixos: x para leste, z para o norte do canal, y para cima. Mao direita
  com y para cima, como o OBJ espera.
- Origem: centro do zigurate, no meio da praca. A cidade murada ocupa
  x e z entre -104 e 104 m, o terreno gerado vai de -128 a 128 m nos
  dois eixos e o canal cruza em z igual a 72 m.
- Cota: plataforma da cidade em y igual a 1 m dentro da muralha, agua do
  canal plana em y igual a 0,58 m. Quem posiciona a cidade no mundo do
  Enki soma o deslocamento na origem, sem escala e sem rotacao.
- Frente local de cada objeto e +z antes da rotacao de quartos de volta
  que vira a porta para a rua. Na malha final tudo ja vem no espaco da
  cidade, o EET nao aplica transformacao por objeto.

## OBJ e MTL

- `mtllib` na primeira linha, apontando o MTL do mesmo lod.
- Vertices `v` com 4 casas decimais, normais `vn` por face, faces
  `f a//n b//n c//n` com a mesma normal nos tres cantos: sombreamento
  facetado de proposito, a forma le pela face.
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
| 10 | `folha` | Verde plantado |
| 11 | `areia` | Rua e mancha de chao |
| 12 | `grama` | Chao e margem do canal |
| 13 | `agua` | Agua plana do canal, para a Ishtar animar |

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

- `semente`, `versao_dados`, `hash_dados`: com o que a cidade nasceu.
- `hash_malha`, `deterministico`: prova de que regerar da o mesmo.
- `objetos`, `casas`, `casas_unicas`: contagem e unicidade.
- `pares_colisao`, `maior_transposicao_m2`: garantia de transposicao
  zero, com o numero de pares conferidos.
- `conectados`, `total_conectividade`: BFS de portas alcancadas.
- `vertices`, `triangulos`, `triangulos_lod1`: tamanho de cada lod.
- `auditoria`: degeneradas, normais para baixo e faces duplicadas.
- `custo_raster_medio_fortran`: custo medio da grade do Fortran.
- `instancias`: contagem por tipo repetido, para instanciamento futuro.
- `tempo_ms`: tempo da geracao completa, com os dois lods e a prova de
  determinismo.

O EET pode recusar cidade com `deterministico` falso, transposicao
maior que zero ou conectados menor que o total. Sao as tres garantias
que o Marduk assina.

## LOD

LOD0 e LOD1 sao a mesma cidade: mesma semente, mesmos objetos, mesmas
portas, mesma conectividade. LOD1 reduz segmento de curva e aneis de
cupula e troca ameia por parapeito continuo. Trocar de lod nao muda
colisao nem grafo, so detalhe de silhueta. Distancia de troca e decisao
do EET, o Marduk so entrega os dois.

## O que ainda nao e contrato

- Entrada de altura e bioma do Enki: hoje o terreno e raster analitico
  local. Quando entrar, a origem e a unidade acima nao mudam.
- UV e textura: material por nome, sem UV.
- Interior de predio, porta que abre, streaming por chunk.
- Instanciamento de GPU: a contagem de instancias ja sai no manifesto,
  a geometria repetida ainda vai expandida.
- Transmissao pelo Temenanki: o binario e o manifesto sao o pacote
  natural para o servidor mandar ao cliente, mas o protocolo e do
  Temenanki, nao daqui.
