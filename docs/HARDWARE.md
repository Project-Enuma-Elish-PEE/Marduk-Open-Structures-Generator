# Hardware: do EeePC 701 ao ThinkPad P, passando por SPARC

O Marduk e CPU-only por desenho. Nenhuma etapa pede GPU: o motor
Rust gera geometria, o raster Fortran ou o fallback Rust calcula
declive e fundacao, e o preview Java rasteriza em CPU com z-buffer.
O que muda com a maquina e o perfil de hardware, que corta o
trabalho que escala com RAM e nucleos sem mudar gramatica, escala
humana nem garantias do manifesto.

## Perfis

| Perfil | Classe de maquina | Amostra do mundo | Assentamentos | Objetos estimados | Threads | Preview | Heap Java |
|---|---|---|---|---|---|---|---|
| `minimo` | Asus EeePC 701, 512 MiB, 1 nucleo, 800x480 | 256 | ate 4 | ate 1800 | 1 | 640x400 | 96 MiB |
| `baixo` | netbook e desktop antigo, ate 2 GiB | 384 | ate 8 | ate 3500 | ate 2 | 800x500 | 160 MiB |
| `medio` | notebook comum, ate 6 GiB, UltraSPARC sem leitura de RAM | 640 | ate 14 | ate 6500 | ate 4 | 1100x825 | 256 MiB |
| `alto` | ThinkPad P recente e workstation | 1024 | ate 24 | ate 12000 | ate 32 | 1400x1050 | 512 MiB |

O perfil tambem manda no passo minimo do retalho fino do sitio
(6 m, 4 m, 2,5 m e 1,5 m), no lado da grade da rede de caminhos
(192, 256, 320 e 384), no lado do mapa Java e no buffer de escrita.
Capital nunca e cortada: o limite e orcamento de planejamento para
os demais assentamentos, e estouro real de objetos, vertices ou
triangulos vai declarado em `limites_excedidos` no manifesto, com
aviso no log.

## Deteccao e precedencia

Precedencia: CLI, depois ambiente, depois deteccao automatica.

```bash
./run.sh gerar --bin mundo.bin --perfil minimo
MARDUK_PERFIL=baixo ./run.sh smoke
./target/release/marduk --perfil alto --max-assentamentos 8 \
    --max-objetos 3000 --amostra-mundo 512 --preview 800x500
```

Variaveis de ambiente: `MARDUK_PERFIL`, `MARDUK_MAX_ASSENTAMENTOS`,
`MARDUK_MAX_OBJETOS`, `MARDUK_AMOSTRA_MUNDO`, `MARDUK_PREVIEW` no
formato `LARGURAxALTURA` e `MARDUK_RAM_MIB` para declarar a RAM
quando a deteccao nao enxerga a maquina. Aliases aceitos: `eeepc`,
`netbook` e `sparc-antigo` viram `minimo`; `workstation` e
`thinkpad-p` viram `alto`.

A deteccao automatica le RAM total efetiva de `/proc/meminfo` com
teto de cgroup quando houver, nucleos disponiveis, largura de
ponteiro e arquitetura. RAM disponivel instantanea nao entra: ela
oscila com cache e com o processo vizinho, e perfil oscilante
mudaria o planejamento entre duas execucoes na mesma maquina. Sem
leitura de RAM, 32 bits cai para `baixo`, SPARC cai para `medio` e
maquina moderna de 64 bits fica em `alto`. O `run.sh` resolve o
perfil uma vez e exporta `MARDUK_PERFIL` para Rust e Java
concordarem em heap, preview e teto de threads.

Threads: o teto do perfil manda mesmo com `--nucleos` explicito.
Para usar mais threads, sobe o perfil. Com thread sobrando, LOD0 e
LOD1 de capital e cidade geram em paralelo, assentamento pequeno gera
os dois LODs em sequencia, a escrita dos dois LODs
roda em paralelo, o raster Fortran usa OpenMP na grade grande e o
preview Java pinta faixas horizontais exclusivas em paralelo. Tudo
deterministico: cada pixel e cada celula tem um dono so, e o RNG e
por objeto. Sem `taskset`, como no Solaris, a geracao segue so com
o teto de threads e `OMP_NUM_THREADS`.

## Memoria baixa

- Mundo do Enki entra amostrado por seek de linha, nunca inteiro:
  grade 8100 com arquivo de cerca de 1,5 GB vira amostra de 256 a
  1024 por lado conforme o perfil, mais um retalho fino por sitio.
- Imagens integrais da escolha de sitio sao o pico classico: no
  minimo, oito grades f64 de 257 por lado somam poucos MiB.
- Vetores grandes sao soltos assim que viram custo ou media.
- Auditoria de face duplicada ordena um vetor de chaves, sem no de
  arvore por triangulo.
- Vertice exatamente igual e soldado antes de gravar, na ordem da
  primeira ocorrencia: OBJ e binario nao carregam o mesmo canto
  milhoes de vezes e a saida continua deterministica.
- OBJ e binario MARDUK03 saem em fluxo, sem montar o arquivo
  inteiro na memoria, e normal de face e calculada na hora.
- Preview Java guarda malha em arrays primitivos empacotados,
  vertice como 3 floats e triangulo como 3 indices e 1 cor, com
  z-buffer float. Nada de objeto por vertice ou por face.
- Compilacao no minimo usa `cargo build --profile minimo`, sem
  LTO, 16 unidades de codigo e 1 job, com pico de RAM de compilacao
  muito menor que o release com LTO. O binario sai em
  `target/minimo/marduk` e a interface Java procura nos dois
  lugares.

## Portabilidade: Rust, Java e Fortran

Rust: sem dependencia externa, sem `-march=native`, sem fast-math.
O mesmo codigo compila para `i686-unknown-linux-gnu` de 32 bits e
para `sparc64-unknown-linux-gnu` big-endian. Alvos uteis:

```bash
cargo build --profile minimo                 # EeePC e afins
cargo check --release --target i686-unknown-linux-gnu
cargo check --release --target sparc64-unknown-linux-gnu
cargo build --release --target sparcv9-sun-solaris
```

Java: fonte Java 8 de proposito, sem record, sem `List.of`, sem
`Files.readString` e sem pattern matching de `instanceof`. JDK novo
compila com `--release 8` pelo `run.sh` e pelo `validar.sh`, JDK 8
de SPARC Solaris e build 32 bits de netbook compilam direto. A
janela se adapta a tela: no minimo ela cabe em 800x480, com a coluna
de controles rolavel.

Fortran: `fortran/raster.f90` usa `iso_c_binding` com `c_int` e
`c_double`, sem entrada e saida, sem alocacao. Quando nao ha
gfortran utilizavel para o alvo, o build cai para o fallback Rust
com a mesma conta e a mesma ordem de operacoes, e o manifesto
declara `raster_fonte` como `fortran` ou `rust_fallback`. Isso
cobre SPARC Solaris sem gfortran, cross-compile sem compilador
cruzado e netbook onde baixar a toolchain portatil nao cabe no
disco. Controle por ambiente:

```bash
MARDUK_FORTRAN=auto         # padrao, tenta Fortran e cai para o fallback
MARDUK_FORTRAN=obrigatorio  # falha o build sem Fortran utilizavel
MARDUK_FORTRAN=nao          # forca o fallback Rust
GFORTRAN=/caminho/do/gfortran-do-alvo cargo build --release
```

Se o gfortran existe mas o `raster.f90` nao compila, o build falha:
fallback nao mascara erro de codigo. Com gfortran cruzado apontado
em `GFORTRAN`, ele e usado mesmo em cross-compile. Alvo de 32 bits a
partir de hospedeiro de 64 recebe `-m32` quando o gfortran e o
nativo.

## Endian e 32 bits

Arquivo e little-endian por contrato, em qualquer hospedeiro:
mundo do Enki `TMNKWRLD` formato 2, binario `MARDUK03` e fixture
sao lidos e escritos com conversao little-endian explicita no Rust
e `ByteOrder.LITTLE_ENDIAN` no Java. Nada de transmute, nada de
leitura alinhada de struct, nada de depender do endian da maquina.
Em UltraSPARC big-endian o arquivo sai byte a byte igual.

Contagem de vertices e triangulos do `MARDUK03` e u32 por contrato:
estouro vira erro limpo, nunca truncamento silencioso. Grade do
mundo e conferida em u64 antes de virar `usize`, e os tetos de
perfil mantem amostra, grade de caminho e malha muito abaixo do que
um processo de 32 bits endereca.

## Manifesto

O manifesto traz o objeto `hardware` com perfil, origem da escolha
(`cli`, `ambiente`, `auto` ou `cli_auto`), arquitetura, sistema,
endian, largura de ponteiro, RAM detectada, nucleos, todos os tetos
aplicados e `raster_fonte`. Quem consome, como o EET, pode conferir
em que classe de maquina a cidade nasceu sem adivinhar pelo tamanho
da saida.

## Honestidade de medicao

Perfil minimo, fallback sem Fortran, compilacao para i686 e
sparc64, interface Java em 800x480 com heap de 96 MiB e preview
paralelo identico ao serial sao conferidos pelo `validar.sh` e por
teste unitario. Na fixture de 4096 m, o pico de RSS medido foi de
36 MiB no perfil minimo contra 79 MiB no alto, na mesma maquina. EeePC 701 e UltraSPARC de verdade nao estavam na
bancada desta rodada: os tetos foram dimensionados pela classe da
maquina e provados por limite aplicado, nao por medicao no ferro.
