import java.awt.*;
import java.awt.event.KeyEvent;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.*;
import java.util.*;
import java.util.List;
import java.util.regex.*;
import javax.imageio.ImageIO;
import javax.swing.*;
import javax.swing.border.*;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import javax.swing.filechooser.FileNameExtensionFilter;

/**
 * Marduk: interface completa em Swing.
 *
 * Fluxo em tres passos: 1 mundo enki.bin ou cidade local, 2 geracao com
 * semente, pesos, estilo, nucleos e centro da capital, 3 saida, salvar e
 * abrir no EET. Mapa do mundo amostrado com todos os assentamentos e
 * preview isometrico reusando o render do PreviewEditor, com angulo, zoom
 * e modo costas. Java nao gera geometria: quem gera e o Rust com o raster
 * do Fortran.
 */
public class Marduk {
    // ---------- mundo amostrado ----------
    static class Mundo {
        int grade;
        double mundoM;
        double marM;
        int sn;
        float[] altura;
        float[] agua;
        float[] rio;
        byte[] mascara;
    }

    static Mundo lerMundoAmostrado(Path bin) throws Exception {
        try (RandomAccessFile f = new RandomAccessFile(bin.toFile(), "r")) {
            long tamanho = f.length();
            if (tamanho < 36) {
                throw new IOException(bin + " menor que o cabecalho do Enki (36 bytes)");
            }
            byte[] cab = new byte[36];
            f.readFully(cab);
            String magia = new String(cab, 0, 8, "ASCII");
            if (!magia.equals("TMNKWRLD")) {
                throw new IOException(bin + " nao e um mundo do Enki (assinatura TMNKWRLD ausente)");
            }
            ByteBuffer bb = ByteBuffer.wrap(cab).order(ByteOrder.LITTLE_ENDIAN);
            int formato = bb.getInt(8);
            if (formato != 2) {
                throw new IOException("formato " + formato + " do mundo nao suportado, esperado 2");
            }
            long grade = bb.getLong(20);
            if (grade < 2 || grade > 65535) {
                throw new IOException("grade invalida no cabecalho do mundo: " + grade);
            }
            int n = (int) grade;
            long esperado = 36L + grade * grade * 24L;
            if (tamanho != esperado) {
                throw new IOException("tamanho do mundo nao confere com a grade "
                        + n + "x" + n + ": " + tamanho + " bytes, esperado " + esperado);
            }
            Mundo m = new Mundo();
            m.grade = n;
            m.mundoM = bb.getFloat(28);
            m.marM = bb.getFloat(32);
            if (!Double.isFinite(m.mundoM) || m.mundoM <= 0
                    || !Double.isFinite(m.marM)) {
                throw new IOException(
                        "cabecalho do mundo com lado ou mar nao finito");
            }
            // Amostra pelo perfil de hardware, seek por linha
            // amostrada: grade 8100 nao carrega o arquivo de 1,5 GB
            // na memoria, e no minimo a amostra e 256 por lado.
            int ladoAmostra = PreviewEditor.hardware().amostraMapa;
            int passo = Math.max(1, (n + ladoAmostra - 1) / ladoAmostra);
            m.sn = (n - 1) / passo + 1;
            m.altura = lerCampoAmostrado(f, 0, n, passo, m.sn);
            m.agua = lerCampoAmostrado(f, 1, n, passo, m.sn);
            m.rio = lerCampoAmostrado(f, 2, n, passo, m.sn);
            long nn = grade * grade;
            long baseMascara = 36L + 23L * nn;
            byte[] linha = new byte[n];
            m.mascara = new byte[m.sn * m.sn];
            for (int sj = 0; sj < m.sn; sj++) {
                int jj = Math.min(n - 1, sj * passo);
                f.seek(baseMascara + (long) jj * n);
                f.readFully(linha);
                for (int si = 0; si < m.sn; si++) {
                    m.mascara[sj * m.sn + si] = linha[Math.min(n - 1, si * passo)];
                }
            }
            return m;
        }
    }

    static float[] lerCampoAmostrado(RandomAccessFile f, int campo, int n,
                                     int passo, int sn) throws Exception {
        long nn = (long) n * n;
        long base = 36L + campo * nn * 4L;
        byte[] linha = new byte[n * 4];
        float[] saida = new float[sn * sn];
        for (int sj = 0; sj < sn; sj++) {
            int jj = Math.min(n - 1, sj * passo);
            f.seek(base + (long) jj * n * 4L);
            f.readFully(linha);
            ByteBuffer bb = ByteBuffer.wrap(linha).order(ByteOrder.LITTLE_ENDIAN);
            for (int si = 0; si < sn; si++) {
                saida[sj * sn + si] = bb.getFloat(Math.min(n - 1, si * passo) * 4);
            }
        }
        return saida;
    }

    static int corMapaRgb(Mundo m, int k) {
        if (m.mascara[k] == 0) return (24 << 16) | (34 << 8) | 52;
        float h = m.altura[k];
        float a = m.agua[k];
        float r = m.rio[k];
        int vermelho, verde, azul;
        if (a > h + 0.05 || h < m.marM) {
            double prof = Math.min(1.0, Math.max(0.0, (a - h) / 30.0));
            vermelho = (int) (30 - 14 * prof);
            verde = (int) (110 - 50 * prof);
            azul = (int) (200 - 40 * prof);
        } else {
            if (h < m.marM + 2) { vermelho = 238; verde = 220; azul = 165; }
            else if (h < 25) { vermelho = 110; verde = 190; azul = 95; }
            else if (h < 60) { vermelho = 80; verde = 160; azul = 80; }
            else if (h < 120) { vermelho = 145; verde = 150; azul = 85; }
            else if (h < 230) { vermelho = 155; verde = 125; azul = 95; }
            else { vermelho = 235; verde = 235; azul = 230; }
            if (r > 0.08) {
                double t = Math.min(1.0, r);
                vermelho = (int) (vermelho * (1 - t) + 60 * t);
                verde = (int) (verde * (1 - t) + 180 * t);
                azul = (int) (azul * (1 - t) + 230 * t);
            }
        }
        return (vermelho << 16) | (verde << 8) | azul;
    }

    static class AssentamentoMapa {
        String nome;
        String tipo;
        double x;
        double z;
        double raio;
    }

    static BufferedImage desenharMapa(Mundo m,
                                      List<AssentamentoMapa> assentamentos,
                                      int lado) {
        return desenharMapa(m, assentamentos, Collections.<CaminhoMapa>emptyList(), lado, true);
    }

    static class CaminhoMapa {
        String classe;
        List<double[]> pontos = new ArrayList<>();
    }

    /** Mapa com norte para cima; cada assentamento do manifesto vira um
     * circulo do tamanho da pegada, capital em rosa com cruz e nome.
     * Legenda, norte e escala vao desenhados no canto. */
    static BufferedImage desenharMapa(Mundo m,
                                      List<AssentamentoMapa> assentamentos,
                                      int lado, boolean nomes) {
        return desenharMapa(m, assentamentos, Collections.<CaminhoMapa>emptyList(), lado, nomes);
    }

    static BufferedImage desenharMapa(Mundo m,
                                      List<AssentamentoMapa> assentamentos,
                                      List<CaminhoMapa> caminhos,
                                      int lado, boolean nomes) {
        BufferedImage img = new BufferedImage(lado, lado, BufferedImage.TYPE_INT_RGB);
        int[] pixels = ((DataBufferInt) img.getRaster().getDataBuffer()).getData();
        // Cor de cada celula amostrada uma vez so; o resto e escala.
        int[] cores = new int[m.sn * m.sn];
        for (int k = 0; k < cores.length; k++) cores[k] = corMapaRgb(m, k);
        for (int py = 0; py < lado; py++) {
            int sj = Math.min(m.sn - 1, (lado - 1 - py) * m.sn / lado);
            int baseAmostra = sj * m.sn;
            int basePixel = py * lado;
            for (int px = 0; px < lado; px++) {
                int si = Math.min(m.sn - 1, px * m.sn / lado);
                pixels[basePixel + px] = cores[baseAmostra + si];
            }
        }
        Graphics2D g = img.createGraphics();
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,
                RenderingHints.VALUE_ANTIALIAS_ON);
        if (assentamentos != null && !assentamentos.isEmpty() && m.mundoM > 0) {
            double escala = lado / m.mundoM;
            // Rede de caminhos em raiz sob os assentamentos:
            // estrada central grossa e clara, trilha de vila fina.
            if (caminhos != null) {
                for (CaminhoMapa caminho : caminhos) {
                    boolean central = "estrada_central".equals(caminho.classe);
                    for (int passagem = 0; passagem < 2; passagem++) {
                        g.setColor(passagem == 0
                                ? new Color(45, 34, 24, 220)
                                : central ? new Color(255, 232, 170)
                                          : new Color(214, 178, 120));
                        g.setStroke(new BasicStroke(
                                (central ? 4.2f : 2.4f) + (passagem == 0 ? 2.2f : 0f),
                                BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                        for (int i = 1; i < caminho.pontos.size(); i++) {
                            double[] a = caminho.pontos.get(i - 1);
                            double[] b = caminho.pontos.get(i);
                            g.drawLine((int) Math.round(a[0] * escala),
                                    lado - (int) Math.round(a[1] * escala),
                                    (int) Math.round(b[0] * escala),
                                    lado - (int) Math.round(b[1] * escala));
                        }
                    }
                }
            }
            for (AssentamentoMapa a : assentamentos) {
                boolean capital = "capital".equals(a.tipo);
                int cx = (int) Math.round(a.x * escala);
                int cy = lado - (int) Math.round(a.z * escala);
                int r = Math.max(capital ? 10 : 6,
                        (int) Math.round(a.raio * escala));
                g.setColor(capital ? new Color(255, 40, 90)
                        : new Color(255, 190, 40));
                g.setStroke(new BasicStroke(
                        Math.max(2f, lado / (capital ? 280f : 420f))));
                g.drawOval(cx - r, cy - r, 2 * r, 2 * r);
                g.fillOval(cx - 3, cy - 3, 6, 6);
                if (capital) {
                    int cruz = Math.max(8, lado / 70);
                    g.drawLine(cx - cruz, cy, cx + cruz, cy);
                    g.drawLine(cx, cy - cruz, cx, cy + cruz);
                }
                if (nomes && a.nome != null && lado >= 480) {
                    g.setFont(new Font(Font.SANS_SERIF, Font.BOLD,
                            capital ? 15 : 12));
                    // Nome junto do centro: circulo grande nao separa
                    // o rotulo do assentamento dele.
                    int tx = Math.min(lado - 80, cx + 12);
                    int ty = Math.max(16, cy - 10);
                    g.setColor(new Color(20, 24, 32));
                    g.drawString(a.nome, tx + 1, ty + 1);
                    g.setColor(Color.WHITE);
                    g.drawString(a.nome, tx, ty);
                }
            }
        }
        desenharLegendaMapa(g, m, lado, assentamentos);
        g.dispose();
        return img;
    }

    static void desenharLegendaMapa(Graphics2D g, Mundo m, int lado,
                                    List<AssentamentoMapa> assentamentos) {
        boolean temAssentamentos = assentamentos != null
                && !assentamentos.isEmpty();
        int fonte = Math.max(11, lado / 64);
        g.setFont(new Font(Font.SANS_SERIF, Font.BOLD, fonte));
        // Norte no canto superior direito.
        int nx = lado - 30, ny = 34;
        g.setColor(new Color(16, 20, 27, 190));
        g.fillRoundRect(nx - 16, 8, 32, 44, 8, 8);
        g.setColor(Color.WHITE);
        g.setStroke(new BasicStroke(2.4f));
        g.drawLine(nx, ny + 10, nx, ny - 12);
        g.drawLine(nx - 6, ny - 4, nx, ny - 14);
        g.drawLine(nx + 6, ny - 4, nx, ny - 14);
        g.drawString("N", nx - 5, ny + 26);
        if (!temAssentamentos || m.mundoM <= 0) return;
        // Legenda e escala no canto inferior esquerdo.
        String[] rotulos = {"capital", "cidade, vila, aldeia, povoado",
                "caminho em raiz", "rio e agua"};
        Color[] coresLegenda = {new Color(255, 40, 90),
                new Color(255, 190, 40), new Color(255, 232, 170),
                new Color(60, 180, 230)};
        // Barra de escala: maior valor redondo que cabe em 1/4 do mapa.
        double[] candidatos = {100, 200, 500, 1000, 2000, 5000, 10000, 20000};
        double escolhido = 100;
        for (double candidato : candidatos) {
            if (candidato / m.mundoM * lado <= lado / 4.0) escolhido = candidato;
        }
        int barra = (int) Math.round(escolhido / m.mundoM * lado);
        int larguraCaixa = barra + 84;
        for (String rotulo : rotulos) {
            larguraCaixa = Math.max(larguraCaixa,
                    g.getFontMetrics().stringWidth(rotulo) + 44);
        }
        int alturaLinha = fonte + 9;
        int alturaCaixa = alturaLinha * rotulos.length + 30;
        // Canto mais longe dos assentamentos: legenda fixa no canto
        // inferior esquerdo cobria nome e circulo de quem nascia
        // ali. Canto superior direito fica com o norte.
        int[][] cantos = {{12, lado - alturaCaixa - 12},
                {lado - larguraCaixa - 12, lado - alturaCaixa - 12},
                {12, 12}};
        int x0 = cantos[0][0], y0 = cantos[0][1];
        double melhorDistancia = -1;
        double escala = lado / m.mundoM;
        for (int[] canto : cantos) {
            double centroX = canto[0] + larguraCaixa / 2.0;
            double centroY = canto[1] + alturaCaixa / 2.0;
            double menor = Double.MAX_VALUE;
            for (AssentamentoMapa a : assentamentos) {
                double ax = a.x * escala;
                double ay = lado - a.z * escala;
                menor = Math.min(menor,
                        Math.hypot(ax - centroX, ay - centroY));
            }
            if (menor > melhorDistancia) {
                melhorDistancia = menor;
                x0 = canto[0];
                y0 = canto[1];
            }
        }
        g.setColor(new Color(16, 20, 27, 200));
        g.fillRoundRect(x0, y0, larguraCaixa, alturaCaixa, 10, 10);
        for (int i = 0; i < rotulos.length; i++) {
            int cy = y0 + 14 + i * alturaLinha;
            g.setColor(coresLegenda[i]);
            g.setStroke(new BasicStroke(2.4f));
            if (i < 2) {
                g.drawOval(x0 + 10, cy - 7, 14, 14);
                g.fillOval(x0 + 15, cy - 2, 4, 4);
            } else if (i == 2) {
                g.setStroke(new BasicStroke(3.4f, BasicStroke.CAP_ROUND,
                        BasicStroke.JOIN_ROUND));
                g.drawLine(x0 + 8, cy + 3, x0 + 16, cy - 3);
                g.drawLine(x0 + 16, cy - 3, x0 + 25, cy + 2);
            } else {
                g.fillRect(x0 + 10, cy - 5, 14, 10);
            }
            g.setColor(Color.WHITE);
            g.drawString(rotulos[i], x0 + 32, cy + fonte / 3);
        }
        int by = y0 + alturaCaixa - 12;
        g.setColor(Color.WHITE);
        g.setStroke(new BasicStroke(3f));
        g.drawLine(x0 + 12, by, x0 + 12 + barra, by);
        g.drawLine(x0 + 12, by - 5, x0 + 12, by + 5);
        g.drawLine(x0 + 12 + barra, by - 5, x0 + 12 + barra, by + 5);
        String textoEscala = escolhido >= 1000
                ? (int) (escolhido / 1000) + " km" : (int) escolhido + " m";
        g.drawString(textoEscala, x0 + 18 + barra, by + fonte / 3);
    }

    // ---------- manifesto ----------
    static Double numeroManifesto(String texto, String campo) {
        Matcher mt = Pattern.compile("\"" + campo + "\":(-?[0-9]+(?:\\.[0-9]+)?)")
                .matcher(texto);
        return mt.find() ? Double.parseDouble(mt.group(1)) : null;
    }

    static String textoManifesto(String texto, String campo) {
        Matcher mt = Pattern.compile("\"" + campo + "\":\"([^\"]*)\"").matcher(texto);
        return mt.find() ? mt.group(1) : null;
    }

    static List<AssentamentoMapa> assentamentosManifesto(String texto) {
        List<AssentamentoMapa> lista = new ArrayList<>();
        Matcher mt = Pattern.compile(
                "\\{\"nome\":\"([^\"]*)\",\"tipo\":\"([^\"]*)\""
                + ",\"terreno\":\"[^\"]*\""
                + ",\"centro_mundo_x\":(-?[0-9]+(?:\\.[0-9]+)?)"
                + ",\"centro_mundo_z\":(-?[0-9]+(?:\\.[0-9]+)?)"
                + ",\"cota_base_m\":-?[0-9]+(?:\\.[0-9]+)?"
                + ",\"raio_m\":([0-9]+(?:\\.[0-9]+)?)").matcher(texto);
        while (mt.find()) {
            AssentamentoMapa a = new AssentamentoMapa();
            a.nome = mt.group(1);
            a.tipo = mt.group(2);
            a.x = Double.parseDouble(mt.group(3));
            a.z = Double.parseDouble(mt.group(4));
            a.raio = Double.parseDouble(mt.group(5));
            lista.add(a);
        }
        return lista;
    }

    static List<CaminhoMapa> caminhosManifesto(String texto) {
        List<CaminhoMapa> lista = new ArrayList<>();
        Matcher mt = Pattern.compile(
                "\\{\"de\":[0-9]+,\"para\":[0-9]+,\"depth\":-?[0-9]+"
                + ",\"classe\":\"([^\"]*)\"[^}]*?\"pontos\":\\[(.*?)\\]"
                + ",\"pontes\":").matcher(texto);
        Pattern numero = Pattern.compile("-?[0-9]+(?:\\.[0-9]+)?");
        while (mt.find()) {
            CaminhoMapa caminho = new CaminhoMapa();
            caminho.classe = mt.group(1);
            Matcher numeros = numero.matcher(mt.group(2));
            while (numeros.find()) {
                double x = Double.parseDouble(numeros.group());
                if (!numeros.find()) break;
                double z = Double.parseDouble(numeros.group());
                caminho.pontos.add(new double[]{x, z});
            }
            if (caminho.pontos.size() >= 2) lista.add(caminho);
        }
        return lista;
    }

    // ---------- interface ----------
    final JTextField campoBin = new JTextField();
    final JTextField campoSemente = new JTextField("7");
    final JTextField campoPesos = new JTextField("dados/pesos.csv");
    final JComboBox<String> comboEstilo = new JComboBox<>(
            new String[]{"mesopotamico", "vila", "deserto", "costeiro"});
    final JComboBox<String> comboNucleos = new JComboBox<>(
            new String[]{"1/2", "1/4", "1/8", "todos", "1", "2", "4"});
    final JComboBox<String> comboPerfil = new JComboBox<>(
            new String[]{"auto", "minimo", "baixo", "medio", "alto"});
    final JTextField campoSaida = new JTextField("saida");
    final JCheckBox centroManual = new JCheckBox("Centro manual da capital");
    final JTextField campoCentroX = new JTextField();
    final JTextField campoCentroZ = new JTextField();
    final JTextField campoEet = new JTextField(detectarEet());
    final JTextField campoComandoEet = new JTextField("./run.sh {mundo} --marduk {cidade}");
    final JTextArea log = new JTextArea();
    final JLabel status = new JLabel(
            "Escolha um enki.bin ou gere a cidade local.");
    final JProgressBar progresso = new JProgressBar();
    final PreviewEditor.PainelImagem painelMapa = new PreviewEditor.PainelImagem(
            "Sem mundo carregado",
            "Escolha um enki.bin no passo 1 para ver o mapa com os assentamentos.",
            "Mapa do mundo");
    final PreviewEditor.PainelImagem painelIso = new PreviewEditor.PainelImagem(
            "Sem assentamentos ainda",
            "Clique em Gerar tudo para ver o isometrico da cidade gerada.",
            "Preview isometrico");
    final JCheckBox nomesMapa = new JCheckBox("Nomes", true);
    final JSlider sliderAngulo = new JSlider(-180, 180, 0);
    final JSlider sliderZoom = new JSlider(40, 320, 100);
    final JLabel valorAngulo = new JLabel("0 graus");
    final JLabel valorZoom = new JLabel("100%");
    final JCheckBox costas = new JCheckBox("Costas");
    final JLabel kpiAssentamentos = new JLabel("-");
    final JLabel kpiObjetos = new JLabel("-");
    final JLabel kpiCasas = new JLabel("-");
    final JLabel kpiRejeitados = new JLabel("-");
    JButton botaoGerar;
    JButton botaoSalvar;
    JButton botaoEet;
    JButton botaoCancelar;
    JButton botaoEditarPesos;
    JTabbedPane abas;
    JFrame frame;
    Mundo mundoAtual;
    Double centroCidadeX;
    Double centroCidadeZ;
    List<AssentamentoMapa> assentamentos = Collections.<AssentamentoMapa>emptyList();
    List<CaminhoMapa> caminhos = Collections.<CaminhoMapa>emptyList();
    volatile Process processoAtual;
    boolean ocupado;
    javax.swing.Timer esperaIso;

    static String detectarEet() {
        for (String candidato : new String[]{
                "../Enuma-Elish-Tests", "../enuma-tests",
                "../../Enuma-Elish-Tests"}) {
            if (Files.isDirectory(Paths.get(candidato))) return candidato;
        }
        return "../Enuma-Elish-Tests";
    }

    void registrar(String linha) {
        SwingUtilities.invokeLater(() -> {
            log.append(linha + "\n");
            log.setCaretPosition(log.getDocument().getLength());
        });
    }

    void definirStatus(String texto) {
        status.setText(texto);
        status.setToolTipText(texto);
    }

    static void prepararCampo(JComponent campo, String nome, String dica) {
        campo.setMinimumSize(new Dimension(130, 30));
        campo.setPreferredSize(new Dimension(200, 30));
        campo.setToolTipText(dica);
        // Campo ganha nome acessivel do rotulo associado; criar o contexto
        // aqui faz a acessibilidade cuspir NPE no screenshot headless, sem
        // janela de verdade. O nome fica no tooltip e no rotulo.
        if (campo instanceof JTextField) {
            JTextField texto = (JTextField) campo;
            texto.setBorder(new CompoundBorder(
                    new LineBorder(PreviewEditor.BORDA),
                    new EmptyBorder(4, 8, 4, 8)));
        }
        if (campo instanceof JComboBox) {
            JComboBox<?> combo = (JComboBox<?>) campo;
            combo.setBackground(PreviewEditor.IMAGEM_FUNDO);
            combo.setBorder(new LineBorder(PreviewEditor.BORDA));
            Component editor = combo.getEditor().getEditorComponent();
            if (editor instanceof JTextField) {
                JTextField textoEditor = (JTextField) editor;
                textoEditor.setBackground(PreviewEditor.IMAGEM_FUNDO);
                textoEditor.setForeground(PreviewEditor.TEXTO);
                textoEditor.setCaretColor(PreviewEditor.TEXTO);
                textoEditor.setBorder(new EmptyBorder(4, 8, 4, 8));
            }
        }
    }

    JButton botaoEscolher(JTextField campo, boolean pasta, String titulo,
                          FileNameExtensionFilter filtro, Runnable depois) {
        JButton b = PreviewEditor.botao("Escolher", titulo, 0);
        b.setMinimumSize(new Dimension(96, 30));
        b.setPreferredSize(new Dimension(100, 30));
        b.addActionListener(e -> {
            String atual = campo.getText().trim();
            Path inicio = atual.trim().isEmpty() ? Paths.get(".") : Paths.get(atual);
            if (!Files.isDirectory(inicio)) {
                inicio = inicio.getParent() != null
                        ? inicio.getParent() : Paths.get(".");
            }
            JFileChooser fc = new JFileChooser(inicio.toFile());
            fc.setDialogTitle(titulo);
            fc.setFileSelectionMode(pasta
                    ? JFileChooser.DIRECTORIES_ONLY : JFileChooser.FILES_ONLY);
            if (filtro != null) fc.setFileFilter(filtro);
            if (fc.showOpenDialog(frame) == JFileChooser.APPROVE_OPTION) {
                campo.setText(fc.getSelectedFile().getPath());
                if (depois != null) depois.run();
                atualizarEstado();
            }
        });
        return b;
    }

    /** Secao numerada do fluxo, com titulo dourado e borda discreta. */
    static JPanel secao(String titulo) {
        JPanel painel = new JPanel(new GridBagLayout());
        painel.setBackground(PreviewEditor.PAINEL);
        TitledBorder borda = BorderFactory.createTitledBorder(
                new LineBorder(PreviewEditor.BORDA), titulo);
        borda.setTitleColor(PreviewEditor.ACENTO);
        borda.setTitleFont(new Font(Font.SANS_SERIF, Font.BOLD, 13));
        painel.setBorder(new CompoundBorder(borda,
                new EmptyBorder(2, 6, 6, 6)));
        return painel;
    }

    /** Linhas de formulario: rotulo associado, campo elastico, botao inteiro. */
    static class Formulario {
        final JPanel painel;
        int y;

        Formulario(JPanel painel) { this.painel = painel; }

        void linha(String rotulo, int mnemonic, JComponent campo, JButton botao) {
            GridBagConstraints g = new GridBagConstraints();
            g.gridy = y++;
            g.insets = new Insets(3, 4, 3, 4);
            g.anchor = GridBagConstraints.WEST;
            g.fill = GridBagConstraints.HORIZONTAL;
            g.gridx = 0;
            JLabel l = new JLabel(rotulo);
            l.setLabelFor(campo);
            l.setDisplayedMnemonic(mnemonic);
            l.setMinimumSize(new Dimension(118, 30));
            l.setPreferredSize(new Dimension(118, 30));
            painel.add(l, g);
            g.gridx = 1;
            g.weightx = 1;
            painel.add(campo, g);
            g.gridx = 2;
            g.weightx = 0;
            if (botao != null) painel.add(botao, g);
            else painel.add(Box.createHorizontalStrut(100), g);
        }

        void larga(JComponent componente) {
            GridBagConstraints g = new GridBagConstraints();
            g.gridy = y++;
            g.gridx = 0;
            g.gridwidth = 3;
            g.weightx = 1;
            g.insets = new Insets(4, 4, 4, 4);
            g.anchor = GridBagConstraints.WEST;
            g.fill = GridBagConstraints.HORIZONTAL;
            painel.add(componente, g);
        }

        void secundaria(JButton botao) {
            botao.setPreferredSize(new Dimension(160, 30));
            botao.setMinimumSize(new Dimension(120, 30));
            GridBagConstraints g = new GridBagConstraints();
            g.gridy = y++;
            g.gridx = 1;
            g.gridwidth = 2;
            g.weightx = 1;
            g.insets = new Insets(1, 4, 4, 4);
            g.fill = GridBagConstraints.HORIZONTAL;
            painel.add(botao, g);
        }
    }

    /** Coluna de controles que acompanha a largura da viewport: o campo
     * estica e o botao Escolher encosta na borda em qualquer largura. */
    static class ColunaRolavel extends JPanel implements Scrollable {
        private static final long serialVersionUID = 1L;
        @Override public Dimension getPreferredScrollableViewportSize() {
            return getPreferredSize();
        }
        @Override public int getScrollableUnitIncrement(
                Rectangle area, int orientacao, int direcao) { return 18; }
        @Override public int getScrollableBlockIncrement(
                Rectangle area, int orientacao, int direcao) {
            return Math.max(18, area.height - 36);
        }
        @Override public boolean getScrollableTracksViewportWidth() { return true; }
        @Override public boolean getScrollableTracksViewportHeight() { return false; }
    }

    JPanel montarControles() {
        comboNucleos.setEditable(true);
        prepararCampo(campoBin, "Mundo enki.bin",
                "Arquivo enki.bin do Enki. Vazio gera cidade local. Enter carrega o mapa.");
        prepararCampo(campoSemente, "Semente",
                "Semente inteira da geracao deterministica, por exemplo 7");
        prepararCampo(campoPesos, "Pesos",
                "Tabela de pesos versionada dos arquetipos");
        prepararCampo(comboEstilo, "Estilo",
                "Estilo dos assentamentos: paleta e telhado");
        prepararCampo(comboNucleos, "Nucleos",
                "Fracao dos nucleos: 1/8, 1/4, 1/2, todos ou um numero");
        prepararCampo(comboPerfil, "Hardware",
                "Perfil CPU-only: auto detecta, minimo e classe EeePC 701, alto e classe ThinkPad P");
        String perfilAmbiente = System.getenv("MARDUK_PERFIL");
        if (perfilAmbiente != null) {
            comboPerfil.setSelectedItem(
                    perfilAmbiente.trim().toLowerCase(Locale.ROOT));
        }
        prepararCampo(campoSaida, "Pasta de saida",
                "Pasta onde cidade.obj, manifesto e validacao sao gravados. Enter recarrega o preview.");
        prepararCampo(campoEet, "Pasta do EET",
                "Pasta do Enuma Elish Tests, onde fica o run.sh dele");
        prepararCampo(campoComandoEet, "Comando do EET",
                "Modelo do comando. {mundo}, {cidade} e {saida} viram caminhos, mesmo com espaco.");
        prepararCampo(campoCentroX, "Centro x em metros",
                "Centro manual da capital, x em metros do mundo");
        prepararCampo(campoCentroZ, "Centro z em metros",
                "Centro manual da capital, z em metros do mundo");
        campoCentroX.setMinimumSize(new Dimension(70, 30));
        campoCentroZ.setMinimumSize(new Dimension(70, 30));
        campoCentroX.setPreferredSize(new Dimension(90, 30));
        campoCentroZ.setPreferredSize(new Dimension(90, 30));
        centroManual.setToolTipText(
                "Fixa o centro da capital. Exige um enki.bin no passo 1.");
        centroManual.setMnemonic(KeyEvent.VK_C);
        centroManual.setOpaque(false);
        campoBin.addActionListener(e -> carregarMapa());
        campoSaida.addActionListener(e -> {
            atualizarEstado();
            recarregarPreview();
        });
        DocumentListener aoEditar = new DocumentListener() {
            public void insertUpdate(DocumentEvent e) { atualizarEstado(); }
            public void removeUpdate(DocumentEvent e) { atualizarEstado(); }
            public void changedUpdate(DocumentEvent e) { atualizarEstado(); }
        };
        campoBin.getDocument().addDocumentListener(aoEditar);
        campoSaida.getDocument().addDocumentListener(aoEditar);
        centroManual.addActionListener(e -> atualizarEstado());

        JPanel coluna = new ColunaRolavel();
        coluna.setLayout(new BoxLayout(coluna, BoxLayout.Y_AXIS));
        coluna.setBackground(PreviewEditor.FUNDO);
        coluna.setBorder(new EmptyBorder(8, 8, 8, 8));

        // Passo 1: mundo.
        JPanel secaoMundo = secao("1 - Mundo");
        Formulario f1 = new Formulario(secaoMundo);
        f1.linha("Mundo enki.bin", KeyEvent.VK_M, campoBin,
                botaoEscolher(campoBin, false, "Escolher o enki.bin do Enki",
                        new FileNameExtensionFilter("Mundo do Enki (enki.bin)", "bin"),
                        this::carregarMapa));
        JButton limparBin = PreviewEditor.botao("Cidade local, sem mundo",
                "Limpa o enki.bin e gera uma cidade em coordenadas locais (Alt+L)",
                KeyEvent.VK_L);
        limparBin.addActionListener(e -> {
            campoBin.setText("");
            mundoAtual = null;
            centroCidadeX = null;
            centroCidadeZ = null;
            assentamentos = Collections.<AssentamentoMapa>emptyList();
            painelMapa.mostrar(null);
            definirStatus("Cidade local: coordenadas locais, origem no zigurate.");
            atualizarEstado();
        });
        f1.secundaria(limparBin);
        coluna.add(secaoMundo);
        coluna.add(Box.createVerticalStrut(8));

        // Passo 2: geracao.
        JPanel secaoGeracao = secao("2 - Geracao");
        Formulario f2 = new Formulario(secaoGeracao);
        f2.linha("Semente", KeyEvent.VK_S, campoSemente, null);
        f2.linha("Pesos", KeyEvent.VK_P, campoPesos,
                botaoEscolher(campoPesos, false, "Escolher a tabela de pesos",
                        new FileNameExtensionFilter("Pesos CSV", "csv"), null));
        botaoEditarPesos = PreviewEditor.botao("Editar pesos",
                "Abre o editor da tabela de pesos versionada", KeyEvent.VK_D);
        botaoEditarPesos.addActionListener(e -> editarPesos());
        f2.secundaria(botaoEditarPesos);
        f2.linha("Estilo", KeyEvent.VK_T, comboEstilo, null);
        f2.linha("Nucleos", KeyEvent.VK_N, comboNucleos, null);
        f2.linha("Hardware", KeyEvent.VK_H, comboPerfil, null);
        f2.larga(centroManual);
        JPanel centroCampos = new JPanel(new GridBagLayout());
        centroCampos.setOpaque(false);
        GridBagConstraints cg = new GridBagConstraints();
        cg.insets = new Insets(0, 4, 0, 4);
        cg.fill = GridBagConstraints.HORIZONTAL;
        JLabel rotuloX = new JLabel("x m");
        rotuloX.setLabelFor(campoCentroX);
        JLabel rotuloZ = new JLabel("z m");
        rotuloZ.setLabelFor(campoCentroZ);
        cg.gridx = 0; centroCampos.add(rotuloX, cg);
        cg.gridx = 1; cg.weightx = 1; centroCampos.add(campoCentroX, cg);
        cg.gridx = 2; cg.weightx = 0; centroCampos.add(rotuloZ, cg);
        cg.gridx = 3; cg.weightx = 1; centroCampos.add(campoCentroZ, cg);
        GridBagConstraints gCentro = new GridBagConstraints();
        gCentro.gridy = f2.y++;
        gCentro.gridx = 1;
        gCentro.gridwidth = 2;
        gCentro.weightx = 1;
        gCentro.insets = new Insets(1, 4, 4, 4);
        gCentro.fill = GridBagConstraints.HORIZONTAL;
        secaoGeracao.add(centroCampos, gCentro);
        coluna.add(secaoGeracao);
        coluna.add(Box.createVerticalStrut(8));

        // Passo 3: saida e EET.
        JPanel secaoSaida = secao("3 - Saida e EET");
        Formulario f3 = new Formulario(secaoSaida);
        f3.linha("Pasta de saida", KeyEvent.VK_O, campoSaida,
                botaoEscolher(campoSaida, true, "Escolher a pasta de saida",
                        null, this::recarregarPreview));
        f3.linha("Pasta do EET", KeyEvent.VK_E, campoEet,
                botaoEscolher(campoEet, true, "Escolher a pasta do EET",
                        null, null));
        f3.linha("Comando do EET", KeyEvent.VK_K, campoComandoEet, null);
        JTextArea dicaEet = new JTextArea("{mundo} e o enki.bin, {cidade} e o "
                + "cidade.obj gerado, {saida} e a pasta. Caminho com espaco "
                + "continua um argumento so.");
        dicaEet.setEditable(false);
        dicaEet.setLineWrap(true);
        dicaEet.setWrapStyleWord(true);
        dicaEet.setOpaque(false);
        dicaEet.setRows(2);
        dicaEet.setColumns(34);
        dicaEet.setForeground(PreviewEditor.MUTED);
        dicaEet.setFont(dicaEet.getFont().deriveFont(12f));
        f3.larga(dicaEet);
        coluna.add(secaoSaida);
        coluna.add(Box.createVerticalGlue());
        for (Component c : coluna.getComponents()) {
            if (c instanceof JComponent) {
                ((JComponent) c).setAlignmentX(0f);
            }
        }
        return coluna;
    }

    JPanel montarKpis() {
        JPanel kpis = new JPanel(new GridLayout(1, 4, 8, 0));
        kpis.setOpaque(false);
        String[][] dados = {
                {"Assentamentos", null}, {"Objetos", null},
                {"Casas", null}, {"Rejeitados", null}};
        JLabel[] valores = {kpiAssentamentos, kpiObjetos, kpiCasas, kpiRejeitados};
        for (int i = 0; i < dados.length; i++) {
            JPanel cartao = new JPanel(new GridLayout(2, 1, 0, 1));
            cartao.setBackground(PreviewEditor.SUPERFICIE);
            cartao.setBorder(new CompoundBorder(
                    new LineBorder(PreviewEditor.BORDA),
                    new EmptyBorder(4, 8, 4, 8)));
            JLabel rotulo = new JLabel(dados[i][0]);
            rotulo.setForeground(PreviewEditor.MUTED);
            rotulo.setFont(rotulo.getFont().deriveFont(11f));
            valores[i].setForeground(PreviewEditor.TEXTO);
            valores[i].setFont(valores[i].getFont().deriveFont(Font.BOLD, 16f));
            valores[i].getAccessibleContext().setAccessibleName(dados[i][0]);
            cartao.add(rotulo);
            cartao.add(valores[i]);
            kpis.add(cartao);
        }
        return kpis;
    }

    JPanel montarAcoes() {
        JPanel acoes = new JPanel(new BorderLayout(0, 8));
        acoes.setBackground(PreviewEditor.PAINEL);
        acoes.setBorder(new EmptyBorder(8, 10, 8, 10));
        acoes.add(montarKpis(), BorderLayout.NORTH);

        JPanel botoes = new JPanel(new BorderLayout(8, 8));
        botoes.setOpaque(false);
        botaoGerar = PreviewEditor.botaoPrimario("Gerar tudo",
                "Gera assentamentos com o binario Rust (Alt+G)", KeyEvent.VK_G);
        botaoGerar.setPreferredSize(new Dimension(160, 42));
        botaoGerar.addActionListener(e -> gerar());
        JPanel secundarios = new JPanel(new GridLayout(1, 2, 8, 0));
        secundarios.setOpaque(false);
        botaoSalvar = PreviewEditor.botao("Salvar saida",
                "Copia o pacote gerado para outra pasta (Alt+V)", KeyEvent.VK_V);
        botaoSalvar.addActionListener(e -> salvarSaida());
        botaoEet = PreviewEditor.botao("Abrir no EET",
                "Abre o mundo e a cidade no Enuma Elish Tests (Alt+A)",
                KeyEvent.VK_A);
        botaoEet.addActionListener(e -> abrirNoEet());
        secundarios.add(botaoSalvar);
        secundarios.add(botaoEet);
        botoes.add(botaoGerar, BorderLayout.NORTH);
        botoes.add(secundarios, BorderLayout.CENTER);
        acoes.add(botoes, BorderLayout.CENTER);

        JPanel rodape = new JPanel(new BorderLayout(8, 4));
        rodape.setOpaque(false);
        progresso.setIndeterminate(true);
        progresso.setVisible(false);
        progresso.setPreferredSize(new Dimension(120, 14));
        progresso.getAccessibleContext().setAccessibleName("Progresso");
        botaoCancelar = PreviewEditor.botao("Cancelar",
                "Interrompe o processo em andamento", KeyEvent.VK_X);
        botaoCancelar.setEnabled(false);
        botaoCancelar.addActionListener(e -> {
            Process processo = processoAtual;
            if (processo != null) {
                processo.destroy();
                registrar("cancelamento pedido pelo usuario.");
                definirStatus("Cancelando ...");
            }
        });
        JPanel linhaProgresso = new JPanel(new BorderLayout(8, 0));
        linhaProgresso.setOpaque(false);
        linhaProgresso.add(progresso, BorderLayout.CENTER);
        linhaProgresso.add(botaoCancelar, BorderLayout.EAST);
        status.setForeground(PreviewEditor.MUTED);
        status.setFont(status.getFont().deriveFont(12.5f));
        status.getAccessibleContext().setAccessibleName("Status");
        rodape.add(linhaProgresso, BorderLayout.NORTH);
        rodape.add(status, BorderLayout.CENTER);
        acoes.add(rodape, BorderLayout.SOUTH);
        return acoes;
    }

    JPanel montarAbaMapa() {
        JPanel aba = new JPanel(new BorderLayout(0, 6));
        aba.setBackground(PreviewEditor.FUNDO);
        JPanel ferramentas = new JPanel(new PreviewEditor.WrapLayout(FlowLayout.LEFT, 8, 4));
        ferramentas.setOpaque(false);
        nomesMapa.setToolTipText("Mostra o nome de cada assentamento no mapa");

        nomesMapa.addActionListener(e -> redesenharMapa());
        JButton recarregar = PreviewEditor.botao("Recarregar mapa",
                "Le o enki.bin de novo e redesenha o mapa", KeyEvent.VK_R);
        recarregar.addActionListener(e -> carregarMapa());
        ferramentas.add(nomesMapa);
        ferramentas.add(recarregar);
        aba.add(ferramentas, BorderLayout.NORTH);
        aba.add(painelMapa, BorderLayout.CENTER);
        return aba;
    }

    JPanel montarAbaIso() {
        JPanel aba = new JPanel(new BorderLayout(0, 6));
        aba.setBackground(PreviewEditor.FUNDO);
        JPanel ferramentas = new JPanel(new PreviewEditor.WrapLayout(FlowLayout.LEFT, 8, 4));
        ferramentas.setOpaque(false);
        JLabel rotuloAngulo = new JLabel("Angulo");
        rotuloAngulo.setLabelFor(sliderAngulo);
        sliderAngulo.setToolTipText("Azimute da camera isometrico");
        sliderAngulo.getAccessibleContext().setAccessibleName("Angulo");
        sliderAngulo.setPreferredSize(new Dimension(150, 30));
        sliderAngulo.setMinimumSize(new Dimension(90, 30));
        sliderAngulo.setOpaque(false);
        JLabel rotuloZoom = new JLabel("Zoom");
        rotuloZoom.setLabelFor(sliderZoom);
        sliderZoom.setToolTipText("Zoom do preview, 40% a 320%");
        sliderZoom.getAccessibleContext().setAccessibleName("Zoom");
        sliderZoom.setPreferredSize(new Dimension(120, 30));
        sliderZoom.setMinimumSize(new Dimension(80, 30));
        sliderZoom.setOpaque(false);
        valorAngulo.setForeground(PreviewEditor.MUTED);
        valorZoom.setForeground(PreviewEditor.MUTED);
        costas.setToolTipText(
                "Pinta de magenta face com normal virada para longe da camera");
costas.setOpaque(false);
        JButton atualizar = PreviewEditor.botao("Atualizar",
                "Recarrega cidade.obj e cidade.mtl da pasta de saida (Alt+U)",
                KeyEvent.VK_U);
        atualizar.addActionListener(e -> recarregarPreview());
        sliderAngulo.addChangeListener(e -> {
            valorAngulo.setText(sliderAngulo.getValue() + " graus");
            agendarRenderIso();
        });
        sliderZoom.addChangeListener(e -> {
            valorZoom.setText(sliderZoom.getValue() + "%");
            agendarRenderIso();
        });
        costas.addActionListener(e -> agendarRenderIso());
        ferramentas.add(rotuloAngulo);
        ferramentas.add(sliderAngulo);
        ferramentas.add(valorAngulo);
        ferramentas.add(rotuloZoom);
        ferramentas.add(sliderZoom);
        ferramentas.add(valorZoom);
        ferramentas.add(costas);
        ferramentas.add(atualizar);
        aba.add(ferramentas, BorderLayout.NORTH);
        aba.add(painelIso, BorderLayout.CENTER);
        return aba;
    }

    JPanel montarAbaLog() {
        JPanel aba = new JPanel(new BorderLayout(0, 6));
        aba.setBackground(PreviewEditor.FUNDO);
        JPanel ferramentas = new JPanel(new PreviewEditor.WrapLayout(FlowLayout.LEFT, 8, 4));
        ferramentas.setOpaque(false);
        JButton limpar = PreviewEditor.botao("Limpar log",
                "Apaga o log desta sessao", 0);
        limpar.addActionListener(e -> log.setText(""));
        JButton copiar = PreviewEditor.botao("Copiar log",
                "Copia o log inteiro para a area de transferencia", 0);
        copiar.addActionListener(e -> {
            log.selectAll();
            log.copy();
            log.setCaretPosition(log.getDocument().getLength());
            definirStatus("Log copiado.");
        });
        ferramentas.add(limpar);
        ferramentas.add(copiar);
        log.setEditable(false);
        log.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
        log.setBackground(PreviewEditor.IMAGEM_FUNDO);
        log.setForeground(PreviewEditor.TEXTO);
        log.setCaretColor(PreviewEditor.TEXTO);
        aba.add(ferramentas, BorderLayout.NORTH);
        aba.add(new JScrollPane(log), BorderLayout.CENTER);
        return aba;
    }

    JSplitPane montarPainel() {
        JPanel esquerda = new JPanel(new BorderLayout());
        esquerda.setBackground(PreviewEditor.FUNDO);
        esquerda.setMinimumSize(new Dimension(430, 420));

        JPanel topo = new JPanel(new BorderLayout(12, 0));
        topo.setBackground(PreviewEditor.PAINEL);
        topo.setBorder(new EmptyBorder(9, 14, 8, 14));
        JLabel titulo = new JLabel("Marduk");
        titulo.setFont(titulo.getFont().deriveFont(Font.BOLD, 22f));
        titulo.setForeground(PreviewEditor.TEXTO);
        JLabel subtitulo = new JLabel(
                "Estruturas e assentamentos do Enuma Elish");
        subtitulo.setForeground(PreviewEditor.MUTED);
        subtitulo.setVerticalAlignment(SwingConstants.BOTTOM);
        topo.add(titulo, BorderLayout.WEST);
        topo.add(subtitulo, BorderLayout.CENTER);
        esquerda.add(topo, BorderLayout.NORTH);

        JScrollPane rolagem = new JScrollPane(montarControles());
        rolagem.setBorder(null);
        rolagem.getVerticalScrollBar().setUnitIncrement(18);
        rolagem.getHorizontalScrollBar().setUnitIncrement(18);
        rolagem.setHorizontalScrollBarPolicy(
                ScrollPaneConstants.HORIZONTAL_SCROLLBAR_NEVER);
        esquerda.add(rolagem, BorderLayout.CENTER);
        esquerda.add(montarAcoes(), BorderLayout.SOUTH);

        abas = new JTabbedPane();
        abas.setMinimumSize(new Dimension(340, 320));
        abas.addTab("Mapa do mundo", montarAbaMapa());
        abas.addTab("Isometrico", montarAbaIso());
        abas.addTab("Log", montarAbaLog());
        abas.setMnemonicAt(0, KeyEvent.VK_1);
        abas.setMnemonicAt(1, KeyEvent.VK_2);
        abas.setMnemonicAt(2, KeyEvent.VK_3);
        abas.getAccessibleContext().setAccessibleName("Mapa, isometrico e log");
        // Aba selecionada em dourado: o Metal nao distingue sozinho no escuro.
        Runnable destacarAba = () -> {
            for (int i = 0; i < abas.getTabCount(); i++) {
                abas.setForegroundAt(i, i == abas.getSelectedIndex()
                        ? PreviewEditor.ACENTO : PreviewEditor.TEXTO);
            }
        };
        abas.addChangeListener(e -> destacarAba.run());
        destacarAba.run();

        JSplitPane divisao = new JSplitPane(
                JSplitPane.HORIZONTAL_SPLIT, esquerda, abas);
        divisao.setResizeWeight(0.40);
        divisao.setContinuousLayout(true);
        divisao.setOneTouchExpandable(true);
        atualizarEstado();
        return divisao;
    }

    static int larguraEsquerda(int larguraTotal) {
        if (larguraTotal < 900) {
            return Math.max(300, (int) Math.round(larguraTotal * 0.44));
        }
        return Math.max(440, Math.min(560, (int) Math.round(larguraTotal * 0.42)));
    }

    void montar() {
        frame = new JFrame("Marduk Open Structures Generator");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        JSplitPane painel = montarPainel();
        frame.setContentPane(painel);
        frame.setMinimumSize(
                PreviewEditor.tamanhoJanela(980, 640, 640, 420));
        frame.setSize(PreviewEditor.tamanhoJanela(1280, 820, 640, 420));
        frame.setLocationRelativeTo(null);
        frame.setVisible(true);
        painel.setDividerLocation(larguraEsquerda(frame.getWidth()));
        registrar("Marduk pronto. Perfil de hardware "
                + PreviewEditor.hardware().nome + ", binario em "
                + "target/release/marduk ou target/minimo/marduk.");
        recarregarPreview();
    }

    static void aplicarTema() {
        PreviewEditor.aplicarTema();
    }

    /** Estado dos botoes conforme o fluxo: sem cidade gerada nao salva
     * nem abre no EET; centro manual so com enki.bin; ocupado trava tudo
     * menos cancelar. */
    void atualizarEstado() {
        if (botaoGerar == null) return;
        boolean temBin = !campoBin.getText().trim().trim().isEmpty();
        centroManual.setEnabled(!ocupado && temBin);
        boolean manual = temBin && centroManual.isSelected();
        campoCentroX.setEnabled(!ocupado && manual);
        campoCentroZ.setEnabled(!ocupado && manual);
        Path cidade = Paths.get(campoSaida.getText().trim(), "cidade.obj");
        boolean temCidade = Files.isRegularFile(cidade);
        botaoGerar.setEnabled(!ocupado);
        botaoSalvar.setEnabled(!ocupado && temCidade);
        botaoEet.setEnabled(!ocupado && temCidade);
        if (botaoEditarPesos != null) botaoEditarPesos.setEnabled(!ocupado);
        botaoCancelar.setEnabled(ocupado && processoAtual != null);
        botaoCancelar.setVisible(ocupado);
        progresso.setVisible(ocupado);
    }

    void definirOcupado(boolean valor, String mensagem) {
        ocupado = valor;
        if (mensagem != null) definirStatus(mensagem);
        atualizarEstado();
    }

    static void renderizarInterfacePng(Path saida, int largura, int altura)
            throws Exception {
        aplicarTema();
        Marduk app = new Marduk();
        JSplitPane painel = app.montarPainel();
        // Screenshot com o estado real da pasta de saida, se houver cidade:
        // a amostra mostra o fluxo preenchido, nao o vazio.
        app.preencherEstadoAtual();
        painel.setSize(largura, altura);
        painel.addNotify();
        painel.setDividerLocation(larguraEsquerda(largura));
        painel.validate();
        painel.doLayout();
        painel.validate();
        painel.doLayout();
        BufferedImage img = new BufferedImage(
                largura, altura, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = img.createGraphics();
        g.setColor(PreviewEditor.FUNDO);
        g.fillRect(0, 0, largura, altura);
        painel.paintAll(g);
        g.dispose();
        if (saida.getParent() != null) Files.createDirectories(saida.getParent());
        ImageIO.write(img, "png", saida.toFile());
        System.out.println("interface " + saida + " " + largura + "x" + altura);
    }

    /** Le manifesto e preview da pasta de saida de forma sincrona.
     * Usado pelo screenshot headless; a janela usa o caminho assincrono. */
    void preencherEstadoAtual() {
        try {
            Path pasta = Paths.get(campoSaida.getText().trim());
            Path obj = pasta.resolve("cidade.obj");
            Path mtl = pasta.resolve("cidade.mtl");
            Path manifesto = pasta.resolve("manifesto.json");
            if (!Files.isRegularFile(obj) || !Files.isRegularFile(mtl)) return;
            if (Files.isRegularFile(manifesto)) {
                String texto = PreviewEditor.lerTexto(manifesto);
                aplicarManifesto(texto);
                definirStatus("Assentamentos: " + resumoManifesto(texto) + ".");
            }
            PreviewEditor.angulo = sliderAngulo.getValue();
            PreviewEditor.zoom = sliderZoom.getValue() / 100.0;
            PreviewEditor.modoCostas = costas.isSelected();
            PreviewEditor.carregar(obj, mtl);
            painelIso.mostrar(PreviewEditor.render(
                    Math.min(1100, PreviewEditor.hardware().previewLargura),
                    Math.min(825, PreviewEditor.hardware().previewAltura)));
            if (abas != null) abas.setSelectedIndex(1);
            log.append("preview de " + obj + " com "
                    + PreviewEditor.totalTris() + " triangulos\n");
            atualizarEstado();
        } catch (Exception ex) {
            log.append("preview nao carregado: " + causa(ex) + "\n");
        }
    }

    void editarPesos() {
        Path arquivo = Paths.get(campoPesos.getText().trim());
        JTextArea texto = new JTextArea(16, 52);
        texto.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 13));
        texto.setBackground(PreviewEditor.IMAGEM_FUNDO);
        texto.setForeground(PreviewEditor.TEXTO);
        texto.setCaretColor(PreviewEditor.TEXTO);
        texto.getAccessibleContext().setAccessibleName("Editor de pesos");
        try {
            texto.setText(PreviewEditor.lerTexto(arquivo));
        } catch (Exception ex) {
            texto.setText("versao,1\n"
                    + "arquetipo,peso_base,peso_centro,peso_margem,custo\n");
            registrar("pesos nao lidos de " + arquivo + ": " + ex.getMessage());
        }
        JLabel erro = new JLabel(" ");
        erro.setForeground(new Color(255, 150, 140));
        JDialog dialogo = new JDialog(frame, "Pesos: " + arquivo, true);
        JButton cancelar = PreviewEditor.botao("Cancelar",
                "Fecha sem gravar", KeyEvent.VK_C);
        cancelar.addActionListener(e -> dialogo.dispose());
        JButton salvar = PreviewEditor.botaoPrimario("Salvar pesos versionados",
                "Valida a tabela, sobe a versao e grava (Alt+S)", KeyEvent.VK_S);
        salvar.addActionListener(e -> {
            String problema = PreviewEditor.validarPesos(texto.getText());
            if (problema != null) {
                erro.setText(problema);
                texto.requestFocusInWindow();
                return;
            }
            try {
                texto.setText(PreviewEditor.salvarPesos(arquivo, texto.getText()));
                registrar("pesos salvos em " + arquivo + " com versao subida.");
                definirStatus("Pesos salvos. Gere de novo para aplicar.");
                dialogo.dispose();
            } catch (Exception ex) {
                erro.setText(ex.getMessage());
            }
        });
        JPanel botoes = new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 6));
        botoes.setBackground(PreviewEditor.PAINEL);
        botoes.add(cancelar);
        botoes.add(salvar);
        JPanel sul = new JPanel(new BorderLayout());
        sul.setBackground(PreviewEditor.PAINEL);
        erro.setBorder(new EmptyBorder(4, 12, 0, 12));
        sul.add(erro, BorderLayout.NORTH);
        sul.add(botoes, BorderLayout.SOUTH);
        dialogo.setLayout(new BorderLayout());
        dialogo.getContentPane().setBackground(PreviewEditor.FUNDO);
        dialogo.add(new JScrollPane(texto), BorderLayout.CENTER);
        dialogo.add(sul, BorderLayout.SOUTH);
        dialogo.setMinimumSize(new Dimension(560, 420));
        dialogo.pack();
        dialogo.setLocationRelativeTo(frame);
        dialogo.setVisible(true);
    }

    void carregarMapa() {
        String bin = campoBin.getText().trim();
        if (bin.trim().isEmpty()) {
            definirStatus("Sem enki.bin: cidade local, sem mapa do mundo.");
            return;
        }
        if (!Files.isRegularFile(Paths.get(bin))) {
            definirStatus("enki.bin nao encontrado: " + bin);
            registrar("erro: enki.bin nao encontrado: " + bin);
            campoBin.requestFocusInWindow();
            campoBin.selectAll();
            return;
        }
        definirOcupado(true, "Lendo o mapa amostrado de " + bin + " ...");
        new SwingWorker<Mundo, Void>() {
            @Override protected Mundo doInBackground() throws Exception {
                return lerMundoAmostrado(Paths.get(bin));
            }
            @Override protected void done() {
                definirOcupado(false, null);
                try {
                    mundoAtual = get();
                    redesenharMapa();
                    if (abas != null) abas.setSelectedIndex(0);
                    definirStatus("Mundo grade " + mundoAtual.grade + ", lado "
                            + Math.round(mundoAtual.mundoM) + " m, mar "
                            + mundoAtual.marM + " m. Gere para assentar capital, "
                            + "cidades, vilas, aldeias e povoados.");
                    registrar("mapa carregado: grade " + mundoAtual.grade
                            + " amostra " + mundoAtual.sn + "x" + mundoAtual.sn);
                } catch (Exception ex) {
                    definirStatus("Erro lendo o mundo: " + causa(ex));
                    registrar("erro lendo o mundo: " + causa(ex));
                }
            }
        }.execute();
    }

    void redesenharMapa() {
        if (mundoAtual == null) return;
        painelMapa.mostrar(desenharMapa(
                mundoAtual, assentamentos, caminhos,
                PreviewEditor.hardware().mapaLado, nomesMapa.isSelected()));
    }

    static String causa(Exception ex) {
        Throwable t = ex.getCause() != null ? ex.getCause() : ex;
        return String.valueOf(t.getMessage());
    }

    Path binario() {
        // Release normal ou perfil minimo de compilacao, o que
        // existir. Em maquina pequena o run.sh compila o minimo.
        for (String candidato : new String[]{
                "target/release/marduk", "target/minimo/marduk",
                "target/release/marduk.exe", "target/minimo/marduk.exe"}) {
            Path local = Paths.get(candidato);
            if (Files.isExecutable(local)) return local;
        }
        return null;
    }

    static class Problema {
        private final String mensagem;
        private final JComponent campo;
        Problema(String mensagem, JComponent campo) {
            this.mensagem = mensagem;
            this.campo = campo;
        }
        String mensagem() { return mensagem; }
        JComponent campo() { return campo; }
    }

    /** Validacao do passo a passo antes de chamar o binario. */
    Problema validarGeracao() {
        String bin = campoBin.getText().trim();
        if (!bin.trim().isEmpty() && !Files.isRegularFile(Paths.get(bin))) {
            return new Problema("enki.bin nao encontrado: " + bin, campoBin);
        }
        String semente = campoSemente.getText().trim();
        try {
            if (Long.parseUnsignedLong(semente) < 0) throw new NumberFormatException();
        } catch (NumberFormatException ex) {
            return new Problema("Semente tem que ser um inteiro sem sinal, "
                    + "por exemplo 7.", campoSemente);
        }
        String pesos = campoPesos.getText().trim();
        if (pesos.trim().isEmpty() || !Files.isRegularFile(Paths.get(pesos))) {
            return new Problema("Tabela de pesos nao encontrada: " + pesos,
                    campoPesos);
        }
        String nucleos = String.valueOf(comboNucleos.getSelectedItem()).trim();
        if (!nucleos.matches("todos|[1-9][0-9]*|1/[248]")) {
            return new Problema("Nucleos tem que ser 1/8, 1/4, 1/2, todos "
                    + "ou um numero de nucleos.", comboNucleos);
        }
        String perfil = String.valueOf(comboPerfil.getSelectedItem()).trim();
        if (!perfil.matches("auto|minimo|baixo|medio|alto")) {
            return new Problema("Hardware tem que ser auto, minimo, "
                    + "baixo, medio ou alto.", comboPerfil);
        }
        if (campoSaida.getText().trim().trim().isEmpty()) {
            return new Problema("Pasta de saida vazia.", campoSaida);
        }
        if (centroManual.isSelected()) {
            if (bin.trim().isEmpty()) {
                return new Problema("Centro manual da capital exige um "
                        + "enki.bin no passo 1.", campoBin);
            }
            for (JTextField campo : new JTextField[]{campoCentroX, campoCentroZ}) {
                try {
                    Double.parseDouble(campo.getText().trim().replace(',', '.'));
                } catch (NumberFormatException ex) {
                    return new Problema("Centro manual tem que ser numero "
                            + "em metros, x e z.", campo);
                }
            }
        }
        return null;
    }

    void mostrarProblema(Problema problema) {
        definirStatus(problema.mensagem());
        registrar("erro: " + problema.mensagem());
        problema.campo().requestFocusInWindow();
        if (problema.campo() instanceof JTextField) {
            ((JTextField) problema.campo()).selectAll();
        }
    }

    void gerar() {
        Problema problema = validarGeracao();
        if (problema != null) {
            mostrarProblema(problema);
            return;
        }
        Path binario = binario();
        if (binario == null) {
            registrar("erro: binario nao encontrado em target/release/marduk "
                    + "nem target/minimo/marduk. Rode ./run.sh smoke uma "
                    + "vez para compilar.");
            definirStatus("Compile antes com ./run.sh smoke.");
            return;
        }
        List<String> comando = new ArrayList<>();
        comando.add(binario.toString());
        comando.add("--semente");
        comando.add(campoSemente.getText().trim());
        comando.add("--dados");
        comando.add(campoPesos.getText().trim());
        comando.add("--estilo");
        comando.add(String.valueOf(comboEstilo.getSelectedItem()));
        comando.add("--nucleos");
        comando.add(String.valueOf(comboNucleos.getSelectedItem()).trim());
        comando.add("--perfil");
        comando.add(String.valueOf(comboPerfil.getSelectedItem()).trim());
        comando.add("--saida");
        comando.add(campoSaida.getText().trim());
        if (!campoBin.getText().trim().trim().isEmpty()) {
            comando.add("--bin");
            comando.add(campoBin.getText().trim());
            if (centroManual.isSelected()) {
                comando.add("--centro");
                comando.add(campoCentroX.getText().trim().replace(',', '.') + ","
                        + campoCentroZ.getText().trim().replace(',', '.'));
            }
        }
        registrar("$ " + String.join(" ", comando));
        executarComLog(comando, null, "Gerando assentamentos ...", codigo -> {
            if (codigo == 0) {
                definirStatus("Assentamentos gerados em "
                        + campoSaida.getText().trim() + ".");
                recarregarPreview();
            } else {
                definirStatus("Geracao terminou com codigo " + codigo
                        + ". Veja a aba Log.");
                if (abas != null) abas.setSelectedIndex(2);
            }
            atualizarEstado();
        });
    }

    interface AoTerminar { void aplicar(int codigo); }

    void executarComLog(List<String> comando, Path diretorio,
                        String mensagem, AoTerminar aoTerminar) {
        definirOcupado(true, mensagem);
        new SwingWorker<Integer, String>() {
            @Override protected Integer doInBackground() throws Exception {
                ProcessBuilder pb = new ProcessBuilder(comando);
                if (diretorio != null) pb.directory(diretorio.toFile());
                pb.redirectErrorStream(true);
                processoAtual = pb.start();
                SwingUtilities.invokeLater(() -> atualizarEstado());
                try (BufferedReader leitor = new BufferedReader(
                        new InputStreamReader(processoAtual.getInputStream()))) {
                    String linha;
                    while ((linha = leitor.readLine()) != null) publish(linha);
                }
                return processoAtual.waitFor();
            }
            @Override protected void process(List<String> linhas) {
                for (String linha : linhas) registrar(linha);
            }
            @Override protected void done() {
                processoAtual = null;
                int codigo;
                try {
                    codigo = get();
                } catch (Exception ex) {
                    registrar("erro executando: " + causa(ex));
                    codigo = 1;
                }
                definirOcupado(false, null);
                if (aoTerminar != null) aoTerminar.aplicar(codigo);
            }
        }.execute();
    }

    void aplicarManifesto(String texto) {
        centroCidadeX = numeroManifesto(texto, "centro_mundo_x");
        centroCidadeZ = numeroManifesto(texto, "centro_mundo_z");
        assentamentos = assentamentosManifesto(texto);
        caminhos = caminhosManifesto(texto);
        Double quantidade = numeroManifesto(texto, "quantidade_assentamentos");
        Double objetos = numeroManifesto(texto, "objetos");
        Double casas = numeroManifesto(texto, "casas");
        Double rejeitados = numeroManifesto(texto, "lotes_rejeitados_terreno");
        kpiAssentamentos.setText(quantidade == null
                ? String.valueOf(assentamentos.size())
                : String.valueOf(quantidade.intValue()));
        kpiObjetos.setText(objetos == null ? "-" : String.valueOf(objetos.intValue()));
        kpiCasas.setText(casas == null ? "-" : String.valueOf(casas.intValue()));
        kpiRejeitados.setText(rejeitados == null
                ? "-" : String.valueOf(rejeitados.intValue()));
    }

    String resumoManifesto(String texto) {
        // Tudo lido do texto, sem depender de estado anterior da
        // interface: o resumo roda fora da EDT antes de aplicar.
        Double quantidade = numeroManifesto(texto, "quantidade_assentamentos");
        Double ligacoes = numeroManifesto(texto, "ligacoes");
        Double pontes = numeroManifesto(texto, "pontes_estruturais");
        Double centroX = numeroManifesto(texto, "centro_mundo_x");
        Double centroZ = numeroManifesto(texto, "centro_mundo_z");
        boolean comMundo = "mundo_enki".equals(
                textoManifesto(texto, "coordenadas"));
        return "assentamentos "
                + (quantidade == null ? assentamentosManifesto(texto).size()
                                       : quantidade.intValue())
                + ", coordenadas " + textoManifesto(texto, "coordenadas")
                + ", estilo " + textoManifesto(texto, "estilo")
                + ", caminhos " + (ligacoes == null ? 0 : ligacoes.intValue())
                + ", pontes " + (pontes == null ? 0 : pontes.intValue())
                + (!comMundo || centroX == null || centroZ == null ? ""
                   : ", centro " + Math.round(centroX) + ","
                     + Math.round(centroZ));
    }

    void agendarRenderIso() {
        if (esperaIso == null) {
            esperaIso = new javax.swing.Timer(110, e -> renderizarIso());
            esperaIso.setRepeats(false);
        }
        esperaIso.restart();
    }

    void renderizarIso() {
        if (PreviewEditor.totalTris() == 0) return;
        PreviewEditor.angulo = sliderAngulo.getValue();
        PreviewEditor.zoom = sliderZoom.getValue() / 100.0;
        PreviewEditor.modoCostas = costas.isSelected();
        new SwingWorker<BufferedImage, Void>() {
            @Override protected BufferedImage doInBackground() {
                return PreviewEditor.render(
                    Math.min(1100, PreviewEditor.hardware().previewLargura),
                    Math.min(825, PreviewEditor.hardware().previewAltura));
            }
            @Override protected void done() {
                try {
                    painelIso.mostrar(get());
                } catch (Exception ex) {
                    registrar("erro no preview: " + causa(ex));
                }
            }
        }.execute();
    }

    void recarregarPreview() {
        Path saida = Paths.get(campoSaida.getText().trim());
        Path manifesto = saida.resolve("manifesto.json");
        Path obj = saida.resolve("cidade.obj");
        Path mtl = saida.resolve("cidade.mtl");
        if (!Files.isRegularFile(obj) || !Files.isRegularFile(mtl)) {
            atualizarEstado();
            return;
        }
        new SwingWorker<BufferedImage, Void>() {
            String resumo;
            @Override protected BufferedImage doInBackground() throws Exception {
                if (Files.isRegularFile(manifesto)) {
                    String texto = PreviewEditor.lerTexto(manifesto);
                    SwingUtilities.invokeLater(() -> aplicarManifesto(texto));
                    resumo = resumoManifesto(texto);
                }
                PreviewEditor.angulo = sliderAngulo.getValue();
                PreviewEditor.zoom = sliderZoom.getValue() / 100.0;
                PreviewEditor.modoCostas = costas.isSelected();
                PreviewEditor.carregar(obj, mtl);
                return PreviewEditor.render(
                    Math.min(1100, PreviewEditor.hardware().previewLargura),
                    Math.min(825, PreviewEditor.hardware().previewAltura));
            }
            @Override protected void done() {
                try {
                    painelIso.mostrar(get());
                    redesenharMapa();
                    if (resumo != null) {
                        definirStatus("Assentamentos: " + resumo + ".");
                        registrar("preview: " + resumo + ", triangulos "
                                + PreviewEditor.totalTris());
                    }
                } catch (Exception ex) {
                    registrar("erro no preview: " + causa(ex));
                }
                atualizarEstado();
            }
        }.execute();
    }

    void salvarSaida() {
        Path saida = Paths.get(campoSaida.getText().trim());
        if (!Files.isDirectory(saida)) {
            definirStatus("Nada para salvar: gere os assentamentos antes.");
            return;
        }
        JFileChooser fc = new JFileChooser(".");
        fc.setFileSelectionMode(JFileChooser.DIRECTORIES_ONLY);
        fc.setDialogTitle("Salvar pacote dos assentamentos em");
        if (fc.showSaveDialog(frame) != JFileChooser.APPROVE_OPTION) return;
        Path destino = fc.getSelectedFile().toPath();
        String[] pacote = {"cidade.obj", "cidade.mtl", "cidade.bin",
                "cidade-lod1.obj", "cidade-lod1.mtl", "cidade-lod1.bin",
                "manifesto.json", "validacao.csv", "limpeza-arvores.csv"};
        boolean sobrescreve = false;
        for (String nome : pacote) {
            if (Files.exists(destino.resolve(nome))) sobrescreve = true;
        }
        if (sobrescreve && JOptionPane.showConfirmDialog(frame,
                "A pasta destino ja tem arquivos do pacote. Sobrescrever?",
                "Salvar saida", JOptionPane.OK_CANCEL_OPTION)
                != JOptionPane.OK_OPTION) {
            definirStatus("Salvar cancelado, nada sobrescrito.");
            return;
        }
        definirOcupado(true, "Salvando pacote em " + destino + " ...");
        new SwingWorker<Integer, String>() {
            @Override protected Integer doInBackground() throws Exception {
                Files.createDirectories(destino);
                int copiados = 0;
                for (String nome : pacote) {
                    Path origem = saida.resolve(nome);
                    if (Files.exists(origem)) {
                        Files.copy(origem, destino.resolve(nome),
                                StandardCopyOption.REPLACE_EXISTING);
                        publish("copiado " + nome + " para " + destino);
                        copiados++;
                    }
                }
                return copiados;
            }
            @Override protected void process(List<String> linhas) {
                for (String linha : linhas) registrar(linha);
            }
            @Override protected void done() {
                definirOcupado(false, null);
                try {
                    definirStatus(get() + " arquivos salvos em " + destino + ".");
                } catch (Exception ex) {
                    definirStatus("Erro salvando a saida: " + causa(ex));
                    registrar("erro salvando: " + causa(ex));
                }
            }
        }.execute();
    }

    /** Tokeniza o modelo do comando respeitando aspas e so depois troca
     * {mundo}, {cidade} e {saida}: caminho com espaco continua um
     * argumento so. Token que e so {mundo} vazio some do comando. */
    static List<String> montarComandoEet(String modelo, String mundo,
                                         String cidade, String saida) {
        List<String> tokens = new ArrayList<>();
        StringBuilder atual = new StringBuilder();
        char aspas = 0;
        boolean temToken = false;
        for (int i = 0; i < modelo.length(); i++) {
            char c = modelo.charAt(i);
            if (aspas != 0) {
                if (c == aspas) aspas = 0;
                else atual.append(c);
            } else if (c == '"' || c == '\'') {
                aspas = c;
                temToken = true;
            } else if (Character.isWhitespace(c)) {
                if (temToken || atual.length() > 0) {
                    tokens.add(atual.toString());
                    atual.setLength(0);
                    temToken = false;
                }
            } else {
                atual.append(c);
                temToken = true;
            }
        }
        if (temToken || atual.length() > 0) tokens.add(atual.toString());
        List<String> comando = new ArrayList<>();
        for (String token : tokens) {
            if (token.equals("{mundo}") && mundo.trim().isEmpty()) continue;
            comando.add(token.replace("{mundo}", mundo)
                    .replace("{cidade}", cidade)
                    .replace("{saida}", saida));
        }
        return comando;
    }

    void abrirNoEet() {
        Path eet = Paths.get(campoEet.getText().trim());
        if (!Files.isDirectory(eet) || !Files.exists(eet.resolve("run.sh"))) {
            definirStatus("EET nao encontrado em " + eet + ". Confira a pasta.");
            registrar("erro: run.sh do EET nao encontrado em " + eet);
            campoEet.requestFocusInWindow();
            campoEet.selectAll();
            return;
        }
        Path saida = Paths.get(campoSaida.getText().trim()).toAbsolutePath();
        if (!Files.isRegularFile(saida.resolve("cidade.obj"))) {
            definirStatus("Sem cidade.obj em " + saida + ". Gere antes de abrir no EET.");
            return;
        }
        String mundo = campoBin.getText().trim().trim().isEmpty() ? ""
                : Paths.get(campoBin.getText().trim()).toAbsolutePath().toString();
        List<String> comando = montarComandoEet(campoComandoEet.getText(), mundo,
                saida.resolve("cidade.obj").toString(), saida.toString());
        if (comando.isEmpty()) {
            definirStatus("Comando do EET vazio.");
            campoComandoEet.requestFocusInWindow();
            return;
        }
        registrar("$ (em " + eet + ") " + String.join(" ", comando));
        executarComLog(comando, eet,
                "Abrindo no EET. A interface nao trava, log na aba Log.",
                codigo -> {
                    registrar("EET terminou com codigo " + codigo + ".");
                    definirStatus("EET terminou com codigo " + codigo + ".");
                });
    }

    /** Autoteste headless da interface: validacao, comando do EET com
     * espaco, pesos, OBJ com quad e indice negativo, mapa com legenda. */
    static void testeInterface() throws Exception {
        aplicarTema();
        Marduk app = new Marduk();
        JSplitPane painel = app.montarPainel();
        painel.setSize(1020, 680);
        painel.validate();
        painel.doLayout();
        verificar(app.validarGeracao() == null, "estado inicial devia validar");
        app.campoSemente.setText("abc");
        verificar(app.validarGeracao() != null
                && app.validarGeracao().campo() == app.campoSemente,
                "semente invalida devia apontar o campo");
        app.campoSemente.setText("7");
        app.campoBin.setText("nao-existe.bin");
        verificar(app.validarGeracao() != null
                && app.validarGeracao().campo() == app.campoBin,
                "bin inexistente devia apontar o campo");
        app.campoBin.setText("");
        app.comboNucleos.setSelectedItem("metade");
        verificar(app.validarGeracao() != null, "nucleos invalido devia falhar");
        app.comboNucleos.setSelectedItem("1/2");
        verificar(app.botaoGerar.getMnemonic() == KeyEvent.VK_G,
                "gerar sem mnemonico");
        verificar(app.campoBin.getAccessibleContext().getAccessibleName() != null,
                "campo sem nome acessivel");
        List<String> comando = montarComandoEet(
                "./run.sh {mundo} --marduk {cidade}",
                "/tmp/meu mundo/enki.bin", "/tmp/saida com espaco/cidade.obj",
                "/tmp/saida com espaco");
        verificar(comando.equals(Arrays.asList("./run.sh", "/tmp/meu mundo/enki.bin",
                "--marduk", "/tmp/saida com espaco/cidade.obj")),
                "comando do EET quebrou caminho com espaco: " + comando);
        verificar(montarComandoEet("./run.sh {mundo} --marduk {cidade}", "",
                "cidade.obj", "saida").equals(
                Arrays.asList("./run.sh", "--marduk", "cidade.obj")),
                "mundo vazio devia sair do comando");
        String pesosBons = "versao,1\n"
                + "arquetipo,peso_base,peso_centro,peso_margem,custo\n"
                + "casa,1,2,3,4\n";
        verificar(PreviewEditor.validarPesos(pesosBons) == null,
                "pesos bons rejeitados");
        verificar(PreviewEditor.validarPesos("casa,1,2\n") != null,
                "pesos ruins aceitos");
        verificar(PreviewEditor.validarPesos(
                pesosBons.replace("casa,1", "casa,1.5")) != null,
                "peso fracionario aceito no editor");
        verificar(PreviewEditor.validarPesos(
                pesosBons.replace("casa,1", "casa,NaN")) != null,
                "peso NaN aceito no editor");
        verificar(PreviewEditor.validarPesos(
                pesosBons.replace("casa,1", "castelo,1")) != null,
                "arquetipo desconhecido aceito no editor");
        verificar(PreviewEditor.validarPesos(
                pesosBons + "casa,1,1,1,1\n") != null,
                "arquetipo duplicado aceito no editor");
        Path dir = Files.createTempDirectory("marduk-teste-interface");
        Path obj = dir.resolve("quad.obj");
        Path mtl = dir.resolve("quad.mtl");
        PreviewEditor.gravarTexto(mtl, "newmtl parede\nKd 0.8 0.5 0.3\n");
        PreviewEditor.gravarTexto(obj, "v 0 0 0\nv 10 0 0\nv 10 10 10\nv 0 10 10\n"
                + "usemtl parede\nf -4 -3 -2 -1\n");
        PreviewEditor.carregar(obj, mtl);
        verificar(PreviewEditor.totalTris() == 2,
                "quad com indice negativo devia virar 2 triangulos");
        BufferedImage iso = PreviewEditor.render(320, 240);
        verificar(iso.getWidth() == 320, "render isometrico falhou");
        verificar(PreviewEditor.hardwarePorNome("eeepc").previewLargura
                == 640, "perfil minimo devia caber no EeePC");
        verificar(PreviewEditor.hardwarePorNome("alto").threads >= 1,
                "perfil alto sem thread");
        PreviewEditor.threadsPreviewForcadas = 1;
        BufferedImage serial = PreviewEditor.render(320, 240);
        PreviewEditor.threadsPreviewForcadas = 4;
        BufferedImage paralelo = PreviewEditor.render(320, 240);
        PreviewEditor.threadsPreviewForcadas = 0;
        verificar(Arrays.equals(
                serial.getRGB(0, 0, 320, 240, null, 0, 320),
                paralelo.getRGB(0, 0, 320, 240, null, 0, 320)),
                "preview paralelo difere do serial");
        Mundo mundo = new Mundo();
        mundo.grade = 4;
        mundo.mundoM = 1000;
        mundo.marM = 0;
        mundo.sn = 4;
        mundo.altura = new float[16];
        mundo.agua = new float[16];
        mundo.rio = new float[16];
        mundo.mascara = new byte[16];
        Arrays.fill(mundo.altura, 30f);
        Arrays.fill(mundo.mascara, (byte) 1);
        AssentamentoMapa capital = new AssentamentoMapa();
        capital.nome = "Teste";
        capital.tipo = "capital";
        capital.x = 500;
        capital.z = 500;
        capital.raio = 100;
        BufferedImage mapa = desenharMapa(mundo, Collections.singletonList(capital), 640, true);
        verificar(mapa.getWidth() == 640, "mapa falhou");
        Files.deleteIfExists(obj);
        Files.deleteIfExists(mtl);
        Files.deleteIfExists(dir);
        System.out.println("teste interface ok: validacao, comando EET, "
                + "pesos, quad, mapa e isometrico");
    }

    static void verificar(boolean condicao, String mensagem) {
        if (!condicao) throw new IllegalStateException("teste falhou: " + mensagem);
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && (args[0].equals("--help") || args[0].equals("-h"))) {
            System.out.println("uso: Marduk            abre a interface");
            System.out.println("     Marduk --mapa-png mundo.bin manifesto.json|- mapa.png");
            System.out.println("     Marduk --iso-png cidade.obj cidade.mtl iso.png");
            System.out.println("     Marduk --interface-png interface.png [largura altura]");
            System.out.println("     Marduk --teste-interface");
            return;
        }
        if (args.length == 1 && args[0].equals("--teste-interface")) {
            testeInterface();
            // A EDT acorda ao tocar no contexto acessivel e segura o JVM.
            System.exit(0);
        }
        if (args.length == 4 && args[0].equals("--mapa-png")) {
            Mundo m = lerMundoAmostrado(Paths.get(args[1]));
            List<AssentamentoMapa> lista = Collections.<AssentamentoMapa>emptyList();
            List<CaminhoMapa> caminhosMapa = Collections.<CaminhoMapa>emptyList();
            if (!args[2].equals("-")) {
                String texto = PreviewEditor.lerTexto(Paths.get(args[2]));
                lista = assentamentosManifesto(texto);
                caminhosMapa = caminhosManifesto(texto);
            }
            ImageIO.write(desenharMapa(m, lista, caminhosMapa,
                    PreviewEditor.hardware().mapaLado, true),
                    "png", new File(args[3]));
            System.out.println("mapa " + args[3] + " grade=" + m.grade
                    + " amostra=" + m.sn + " assentamentos=" + lista.size()
                    + " caminhos=" + caminhosMapa.size());
            return;
        }
        if (args.length == 4 && args[0].equals("--iso-png")) {
            PreviewEditor.carregar(Paths.get(args[1]), Paths.get(args[2]));
            ImageIO.write(PreviewEditor.render(
                    PreviewEditor.hardware().previewLargura,
                    PreviewEditor.hardware().previewAltura),
                    "png", new File(args[3]));
            System.out.println("isometrico " + args[3]
                    + " triangulos=" + PreviewEditor.totalTris()
                    + " centro=" + Math.round(PreviewEditor.centroX) + ","
                    + Math.round(PreviewEditor.centroZ));
            return;
        }
        if (args.length >= 2 && args[0].equals("--interface-png")) {
            int largura = args.length >= 4 ? Integer.parseInt(args[2]) : 1280;
            int altura = args.length >= 4 ? Integer.parseInt(args[3]) : 820;
            renderizarInterfacePng(Paths.get(args[1]), largura, altura);
            System.exit(0);
        }
        aplicarTema();
        SwingUtilities.invokeLater(() -> new Marduk().montar());
    }
}
