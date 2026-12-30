// Perfil de hardware adaptativo, CPU-only, do Asus EeePC 701 ao
// ThinkPad P recente, passando por UltraSPARC big-endian e 32 bits.
//
// O perfil nao muda a gramatica nem a escala humana. Ele corta o
// trabalho que escala com a maquina: lado da amostra do mundo, passo
// do retalho fino, grade da rede de caminhos, quantidade de
// assentamentos planejados, orcamento de objetos, teto de threads,
// tamanho do preview e do mapa no Java e buffer de escrita. Capital
// nunca e cortada: limite e orcamento de planejamento para os demais
// assentamentos, e estouro real vai declarado no manifesto.
//
// Precedencia: CLI, depois ambiente, depois deteccao automatica.
// Deteccao usa RAM total efetiva (MemTotal, teto de cgroup quando
// houver), nucleos, largura de ponteiro e arquitetura. RAM
// disponivel instantanea nao entra: ela oscila com cache e com o
// vizinho de processo, e perfil que oscila quebra determinismo de
// planejamento entre duas execucoes na mesma maquina.

use std::env;
use std::fs;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nivel {
    Minimo,
    Baixo,
    Medio,
    Alto,
}

impl Nivel {
    pub fn nome(self) -> &'static str {
        match self {
            Nivel::Minimo => "minimo",
            Nivel::Baixo => "baixo",
            Nivel::Medio => "medio",
            Nivel::Alto => "alto",
        }
    }
    pub fn analisar(texto: &str) -> Option<Option<Nivel>> {
        // None externo: texto invalido. Some(None): auto.
        match texto.trim().to_ascii_lowercase().as_str() {
            "auto" | "automatico" => Some(None),
            "minimo" | "eeepc" | "netbook" | "sparc-antigo" => {
                Some(Some(Nivel::Minimo))
            }
            "baixo" => Some(Some(Nivel::Baixo)),
            "medio" => Some(Some(Nivel::Medio)),
            "alto" | "workstation" | "thinkpad-p" => Some(Some(Nivel::Alto)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PerfilHardware {
    pub nivel: Nivel,
    pub origem: &'static str,
    pub ram_total_mib: Option<u64>,
    pub nucleos_detectados: usize,
    pub nucleos_limite: usize,
    pub max_assentamentos: usize,
    pub max_objetos: usize,
    pub max_vertices: usize,
    pub max_triangulos: usize,
    pub amostra_mundo_lado: usize,
    pub retalho_passo_min_m: f32,
    pub grade_caminho_lado: usize,
    pub preview_largura: usize,
    pub preview_altura: usize,
    pub mapa_lado: usize,
    pub java_heap_mib: usize,
    pub buffer_escrita_bytes: usize,
}

impl PerfilHardware {
    pub fn padrao(nivel: Nivel, origem: &'static str,
                  ram_total_mib: Option<u64>,
                  nucleos_detectados: usize) -> PerfilHardware {
        let nucleos_detectados = nucleos_detectados.max(1);
        let mut p = match nivel {
            // EeePC 701: Celeron M de 1 nucleo, 512 MiB, tela
            // 800x480, disco pequeno. Amostra 256 mantem as imagens
            // integrais do sitio em poucos MiB, preview cabe na
            // tela com a janela, heap Java de 96 MiB deixa o resto
            // para o sistema e para o processo Rust, um de cada vez.
            Nivel::Minimo => PerfilHardware {
                nivel, origem, ram_total_mib, nucleos_detectados,
                nucleos_limite: 1,
                max_assentamentos: 4,
                max_objetos: 1800,
                max_vertices: 700_000,
                max_triangulos: 420_000,
                amostra_mundo_lado: 256,
                retalho_passo_min_m: 6.0,
                grade_caminho_lado: 192,
                preview_largura: 640,
                preview_altura: 400,
                mapa_lado: 512,
                java_heap_mib: 96,
                buffer_escrita_bytes: 64 * 1024,
            },
            Nivel::Baixo => PerfilHardware {
                nivel, origem, ram_total_mib, nucleos_detectados,
                nucleos_limite: 2,
                max_assentamentos: 8,
                max_objetos: 3500,
                max_vertices: 1_400_000,
                max_triangulos: 850_000,
                amostra_mundo_lado: 384,
                retalho_passo_min_m: 4.0,
                grade_caminho_lado: 256,
                preview_largura: 800,
                preview_altura: 500,
                mapa_lado: 640,
                java_heap_mib: 160,
                buffer_escrita_bytes: 128 * 1024,
            },
            Nivel::Medio => PerfilHardware {
                nivel, origem, ram_total_mib, nucleos_detectados,
                nucleos_limite: 4,
                max_assentamentos: 14,
                max_objetos: 6500,
                max_vertices: 2_600_000,
                max_triangulos: 1_600_000,
                amostra_mundo_lado: 640,
                retalho_passo_min_m: 2.5,
                grade_caminho_lado: 320,
                preview_largura: 1100,
                preview_altura: 825,
                mapa_lado: 800,
                java_heap_mib: 256,
                buffer_escrita_bytes: 256 * 1024,
            },
            // ThinkPad P recente: tetos sao os historicos do Marduk,
            // amostra 1024, retalho 1,5 m, grade 384, 24
            // assentamentos. Threads com teto de 32 para OpenMP e
            // preview nao criarem enxame em maquina de muitos
            // nucleos logicos.
            Nivel::Alto => PerfilHardware {
                nivel, origem, ram_total_mib, nucleos_detectados,
                nucleos_limite: 32,
                max_assentamentos: 24,
                max_objetos: 12_000,
                max_vertices: 5_000_000,
                max_triangulos: 3_200_000,
                amostra_mundo_lado: 1024,
                retalho_passo_min_m: 1.5,
                grade_caminho_lado: 384,
                preview_largura: 1400,
                preview_altura: 1050,
                mapa_lado: 1000,
                java_heap_mib: 512,
                buffer_escrita_bytes: 1024 * 1024,
            },
        };
        p.nucleos_limite = p.nucleos_limite.min(nucleos_detectados).max(1);
        p
    }

    pub fn json(&self) -> String {
        format!(
            "{{\"perfil\":\"{}\",\"origem\":\"{}\",\"cpu_only\":true,\
             \"arquitetura\":\"{}\",\"sistema\":\"{}\",\
             \"endian\":\"{}\",\"ponteiro_bits\":{},\
             \"ram_total_mib\":{},\"nucleos_detectados\":{},\
             \"nucleos_limite\":{},\"max_assentamentos\":{},\
             \"max_objetos\":{},\"max_vertices\":{},\
             \"max_triangulos\":{},\"amostra_mundo_lado\":{},\
             \"retalho_passo_min_m\":{:.1},\"grade_caminho_lado\":{},\
             \"preview_largura\":{},\"preview_altura\":{},\
             \"mapa_lado\":{},\"java_heap_mib\":{},\
             \"raster_fonte\":\"{}\"}}",
            self.nivel.nome(), self.origem,
            env::consts::ARCH, env::consts::OS,
            if cfg!(target_endian = "big") { "big" } else { "little" },
            usize::BITS,
            self.ram_total_mib
                .map(|v| v.to_string())
                .unwrap_or_else(|| "null".to_string()),
            self.nucleos_detectados, self.nucleos_limite,
            self.max_assentamentos, self.max_objetos,
            self.max_vertices, self.max_triangulos,
            self.amostra_mundo_lado, self.retalho_passo_min_m,
            self.grade_caminho_lado,
            self.preview_largura, self.preview_altura,
            self.mapa_lado, self.java_heap_mib,
            raster_fonte())
    }
}

pub fn raster_fonte() -> &'static str {
    if cfg!(marduk_sem_fortran) {
        "rust_fallback"
    } else {
        "fortran"
    }
}

// Estimativa de objetos por tipo, com folga sobre o medido na
// fixture e na capital local. Serve para orcamento de planejamento:
// assentamento novo so entra se a soma estimada couber, capital
// entra sempre.
pub fn objetos_estimados(tipo: &str) -> usize {
    match tipo {
        "capital" => 520,
        "cidade" => 430,
        "vila" => 280,
        "aldeia" => 200,
        _ => 140,
    }
}

// Quantos assentamentos cabem no orcamento, a partir da lista de
// tipos que o tamanho do mundo pediria. Pelo menos 1, a capital.
pub fn assentamentos_no_orcamento(tipos: &[&str], max_assentamentos: usize,
                                  max_objetos: usize) -> usize {
    let mut total = 0usize;
    let mut soma = 0usize;
    for tipo in tipos.iter().take(max_assentamentos.max(1)) {
        let custo = objetos_estimados(tipo);
        if total >= 1 && soma.saturating_add(custo) > max_objetos {
            break;
        }
        soma = soma.saturating_add(custo);
        total += 1;
    }
    total.max(1)
}

fn ram_do_ambiente() -> Option<u64> {
    env::var("MARDUK_RAM_MIB").ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| *v > 0)
}

fn ram_meminfo() -> Option<u64> {
    let texto = fs::read_to_string("/proc/meminfo").ok()?;
    for linha in texto.lines() {
        if let Some(resto) = linha.strip_prefix("MemTotal:") {
            let kib: u64 = resto.split_whitespace().next()?.parse().ok()?;
            return Some(kib / 1024);
        }
    }
    None
}

fn ram_cgroup() -> Option<u64> {
    // cgroup v2, depois v1. Valor "max" ou teto absurdo nao limita.
    for caminho in ["/sys/fs/cgroup/memory.max",
                    "/sys/fs/cgroup/memory/memory.limit_in_bytes"] {
        if let Ok(texto) = fs::read_to_string(caminho) {
            if let Ok(bytes) = texto.trim().parse::<u64>() {
                if bytes > 0 && bytes < (1u64 << 62) {
                    return Some(bytes / (1024 * 1024));
                }
            }
        }
    }
    None
}

pub fn ram_total_mib() -> Option<u64> {
    if let Some(v) = ram_do_ambiente() {
        return Some(v);
    }
    match (ram_meminfo(), ram_cgroup()) {
        (Some(total), Some(teto)) => Some(total.min(teto)),
        (Some(total), None) => Some(total),
        (None, teto) => teto,
    }
}

pub fn nivel_automatico(ram_mib: Option<u64>, nucleos: usize,
                        ponteiro_bits: u32, arquitetura: &str) -> Nivel {
    let nivel = match ram_mib {
        Some(ram) if ram <= 768 => Nivel::Minimo,
        Some(ram) if ram <= 2048 => Nivel::Baixo,
        Some(ram) if ram <= 6144 => Nivel::Medio,
        Some(_) => Nivel::Alto,
        // Sem leitura de RAM: 32 bits e SPARC caem para o lado
        // seguro, maquina moderna de 64 bits fica no alto historico
        // e quem quiser corta com --perfil.
        None if ponteiro_bits <= 32 => Nivel::Baixo,
        None if arquitetura.starts_with("sparc") => Nivel::Medio,
        None => Nivel::Alto,
    };
    // Um nucleo so com pouca RAM e a assinatura do netbook antigo.
    if nucleos <= 1 && matches!(nivel, Nivel::Baixo)
        && ram_mib.map(|r| r <= 1024).unwrap_or(false) {
        return Nivel::Minimo;
    }
    nivel
}

// Resolve CLI, ambiente e deteccao. `cli` e o texto de --perfil,
// quando dado. Sobrescritas finas vem depois, em aplicar_limites.
pub fn resolver(cli: Option<&str>) -> Result<PerfilHardware, String> {
    // Sob taskset a afinidade ja vem cortada: total original viaja
    // no ambiente para o manifesto nao mentir.
    let nucleos = env::var("MARDUK_NUCLEOS_TOTAL").ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism()
            .map(|n| n.get()).unwrap_or(1));
    let ram = ram_total_mib();
    let (nivel, origem) = if let Some(texto) = cli {
        match Nivel::analisar(texto) {
            Some(Some(n)) => (n, "cli"),
            Some(None) => (nivel_automatico(ram, nucleos, usize::BITS,
                                            env::consts::ARCH), "cli_auto"),
            None => return Err(format!(
                "perfil desconhecido: {texto} (auto, minimo, baixo, medio, alto)")),
        }
    } else if let Ok(texto) = env::var("MARDUK_PERFIL") {
        if texto.trim().is_empty() {
            (nivel_automatico(ram, nucleos, usize::BITS,
                              env::consts::ARCH), "auto")
        } else {
            match Nivel::analisar(&texto) {
                Some(Some(n)) => (n, "ambiente"),
                Some(None) => (nivel_automatico(ram, nucleos, usize::BITS,
                                                env::consts::ARCH), "auto"),
                None => return Err(format!(
                    "MARDUK_PERFIL desconhecido: {texto} (auto, minimo, baixo, medio, alto)")),
            }
        }
    } else {
        (nivel_automatico(ram, nucleos, usize::BITS,
                          env::consts::ARCH), "auto")
    };
    let mut perfil = PerfilHardware::padrao(nivel, origem, ram, nucleos);
    aplicar_limites_ambiente(&mut perfil)?;
    Ok(perfil)
}

fn numero_ambiente(nome: &str) -> Result<Option<usize>, String> {
    match env::var(nome) {
        Err(_) => Ok(None),
        Ok(texto) if texto.trim().is_empty() => Ok(None),
        Ok(texto) => texto.trim().parse::<usize>()
            .map(Some)
            .map_err(|_| format!("{nome} invalido: {texto}, esperado inteiro positivo")),
    }
}

fn aplicar_limites_ambiente(p: &mut PerfilHardware) -> Result<(), String> {
    if let Some(v) = numero_ambiente("MARDUK_MAX_ASSENTAMENTOS")? {
        p.max_assentamentos = v.clamp(1, 24);
    }
    if let Some(v) = numero_ambiente("MARDUK_MAX_OBJETOS")? {
        p.max_objetos = v.max(1);
    }
    if let Some(v) = numero_ambiente("MARDUK_AMOSTRA_MUNDO")? {
        p.amostra_mundo_lado = v.clamp(64, 2048);
    }
    if let Ok(texto) = env::var("MARDUK_PREVIEW") {
        if !texto.trim().is_empty() {
            let (l, a) = analisar_preview(&texto)?;
            p.preview_largura = l;
            p.preview_altura = a;
        }
    }
    Ok(())
}

pub fn analisar_preview(texto: &str) -> Result<(usize, usize), String> {
    let partes: Vec<&str> = texto.trim().split(['x', 'X']).collect();
    if partes.len() != 2 {
        return Err(format!("preview invalido: {texto}, esperado LARGURAxALTURA"));
    }
    let l: usize = partes[0].trim().parse()
        .map_err(|_| format!("preview invalido: {texto}"))?;
    let a: usize = partes[1].trim().parse()
        .map_err(|_| format!("preview invalido: {texto}"))?;
    if !(160..=3840).contains(&l) || !(120..=2160).contains(&a) {
        return Err(format!(
            "preview fora da faixa 160x120 a 3840x2160: {texto}"));
    }
    // Produto cabe em usize de 32 bits com folga na faixa acima.
    Ok((l, a))
}

// Leitura little-endian explicita: formato do Enki e MARDUK03 sao
// little-endian por contrato, em SPARC big-endian igualzinho. Nada
// de transmute nem de leitura alinhada da struct.
pub fn ler_u32_le(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(0..4)?.try_into().ok()?))
}
pub fn ler_u64_le(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(0..8)?.try_into().ok()?))
}
pub fn ler_f32_le(bytes: &[u8]) -> Option<f32> {
    Some(f32::from_le_bytes(bytes.get(0..4)?.try_into().ok()?))
}

// Fallback do raster em Rust, mesma conta e mesma ordem de
// operacoes do Fortran, para maquina sem gfortran: SPARC Solaris,
// cross-compile, netbook onde baixar toolchain nao cabe. So entra
// quando o build nao achou Fortran utilizavel ou quando
// MARDUK_SEM_FORTRAN pede, e o manifesto declara a fonte.
#[cfg(marduk_sem_fortran)]
pub mod raster_fallback {
    // SAFETY: quem chama garante ponteiros validos para n*n f64,
    // mesmo contrato da subrotina Fortran bind(C).
    #[no_mangle]
    pub unsafe extern "C" fn raster_custo(
        n: i32, altura: *const f64, celula: f64,
        declive: *mut f64, curvatura: *mut f64, custo: *mut f64,
    ) {
        if n <= 0 || altura.is_null() {
            return;
        }
        let n = n as usize;
        let total = match n.checked_mul(n) {
            Some(v) => v,
            None => return,
        };
        let altura = std::slice::from_raw_parts(altura, total);
        let declive = std::slice::from_raw_parts_mut(declive, total);
        let curvatura = std::slice::from_raw_parts_mut(curvatura, total);
        let custo = std::slice::from_raw_parts_mut(custo, total);
        for j in 0..n {
            let jm = j.saturating_sub(1);
            let jp = (j + 1).min(n - 1);
            for i in 0..n {
                let im = i.saturating_sub(1);
                let ip = (i + 1).min(n - 1);
                let k = j * n + i;
                let dx = (altura[j * n + ip] - altura[j * n + im])
                    / ((ip - im) as f64 * celula);
                let dz = (altura[jp * n + i] - altura[jm * n + i])
                    / ((jp - jm) as f64 * celula);
                declive[k] = (dx * dx + dz * dz).sqrt();
                curvatura[k] = (altura[j * n + ip] + altura[j * n + im]
                    + altura[jp * n + i] + altura[jm * n + i]
                    - 4.0 * altura[k]).abs() / (celula * celula);
                custo[k] = 1.0 + 18.0 * declive[k] + 2.5 * curvatura[k];
            }
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn raster_fundacao(
        n: i32, altura: *const f64, x: i32, z: i32, raio: i32,
        cota: *mut f64, profundidade: *mut f64,
    ) {
        if n <= 0 || altura.is_null() || cota.is_null()
            || profundidade.is_null() {
            return;
        }
        let n = n as usize;
        let total = match n.checked_mul(n) {
            Some(v) => v,
            None => return,
        };
        let altura = std::slice::from_raw_parts(altura, total);
        let mut minimo = 1.0e30f64;
        let mut maximo = -1.0e30f64;
        // Fortran recebe x e z base 1; aqui viram base 0.
        let (cx, cz) = (x - 1, z - 1);
        for j in (cz - raio).max(0)..=(cz + raio).min(n as i32 - 1) {
            for i in (cx - raio).max(0)..=(cx + raio).min(n as i32 - 1) {
                let v = altura[j as usize * n + i as usize];
                minimo = minimo.min(v);
                maximo = maximo.max(v);
            }
        }
        *cota = minimo;
        *profundidade = 0.35 + (maximo - minimo);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn eeepc_cai_no_minimo_e_thinkpad_no_alto() {
        assert_eq!(nivel_automatico(Some(512), 1, 32, "x86"),
                   Nivel::Minimo);
        assert_eq!(nivel_automatico(Some(1024), 1, 32, "x86"),
                   Nivel::Minimo);
        assert_eq!(nivel_automatico(Some(2048), 2, 64, "x86_64"),
                   Nivel::Baixo);
        assert_eq!(nivel_automatico(Some(4096), 4, 64, "x86_64"),
                   Nivel::Medio);
        assert_eq!(nivel_automatico(Some(32768), 24, 64, "x86_64"),
                   Nivel::Alto);
        assert_eq!(nivel_automatico(None, 8, 64, "sparc64"),
                   Nivel::Medio);
        assert_eq!(nivel_automatico(None, 1, 32, "sparc"),
                   Nivel::Baixo);
        assert_eq!(nivel_automatico(None, 16, 64, "x86_64"),
                   Nivel::Alto);
    }

    #[test]
    fn tetos_crescem_com_o_perfil() {
        let minimo = PerfilHardware::padrao(Nivel::Minimo, "teste",
                                            Some(512), 1);
        let alto = PerfilHardware::padrao(Nivel::Alto, "teste",
                                          Some(32768), 24);
        assert_eq!(minimo.nucleos_limite, 1);
        assert_eq!(alto.nucleos_limite, 24);
        assert!(minimo.amostra_mundo_lado < alto.amostra_mundo_lado);
        assert!(minimo.max_assentamentos < alto.max_assentamentos);
        assert!(minimo.preview_largura <= 800);
        assert!(minimo.preview_altura <= 480);
        // Amostra minima: integrais f64 cabem em poucos MiB.
        let lado = minimo.amostra_mundo_lado + 1;
        assert!(lado * lado * 8 * 8 < 8 * 1024 * 1024);
    }

    #[test]
    fn orcamento_corta_assentamento_sem_cortar_capital() {
        let tipos = ["capital", "cidade", "vila", "aldeia", "povoado"];
        assert_eq!(assentamentos_no_orcamento(&tipos, 24, 12_000), 5);
        assert_eq!(assentamentos_no_orcamento(&tipos, 4, 1800), 4);
        assert_eq!(assentamentos_no_orcamento(&tipos, 24, 600), 1);
        assert_eq!(assentamentos_no_orcamento(&tipos, 24, 1), 1);
        assert_eq!(assentamentos_no_orcamento(&tipos, 1, 12_000), 1);
    }

    #[test]
    fn little_endian_independe_do_hospedeiro() {
        assert_eq!(ler_u32_le(&[4, 3, 2, 1]), Some(0x0102_0304));
        assert_eq!(ler_u64_le(&[8, 7, 6, 5, 4, 3, 2, 1]),
                   Some(0x0102_0304_0506_0708));
        assert_eq!(ler_f32_le(&1.5f32.to_le_bytes()), Some(1.5));
        assert_eq!(ler_u32_le(&[1, 2]), None);
        assert_eq!(0x0102_0304u32.to_le_bytes(), [4, 3, 2, 1]);
    }

    #[test]
    fn preview_parse_e_faixa() {
        assert_eq!(analisar_preview("640x400").unwrap(), (640, 400));
        assert!(analisar_preview("640").is_err());
        assert!(analisar_preview("80x60").is_err());
        assert!(analisar_preview("9999x9999").is_err());
    }

    #[test]
    fn nomes_de_perfil() {
        assert_eq!(Nivel::analisar("eeepc"), Some(Some(Nivel::Minimo)));
        assert_eq!(Nivel::analisar("ALTO"), Some(Some(Nivel::Alto)));
        assert_eq!(Nivel::analisar("auto"), Some(None));
        assert_eq!(Nivel::analisar("turbo"), None);
    }
}
