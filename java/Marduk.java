import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.*;
import java.util.*;
import java.util.List;
import java.util.regex.*;
import javax.imageio.ImageIO;
import javax.swing.*;

/**
 * Marduk: interface completa em Swing.
 *
 * Seleciona o enki.bin do Enki, semente, pesos, estilo, nucleos, saida e
 * centro da capital automatico ou manual, gera chamando o binario Rust com
 * log ao vivo e mostra o mapa do mundo amostrado com todos os assentamentos
 * e o preview isometrico reusando o render do PreviewEditor. Java nao gera
 * geometria: quem gera e o Rust com o raster do Fortran.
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
            // Amostra de no maximo 640 por lado, seek por linha amostrada:
            // grade 8100 nao carrega o arquivo de 1,5 GB na memoria.
            int passo = Math.max(1, (n + 639) / 640);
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

    static Color corMapa(Mundo m, int k) {
        if (m.mascara[k] == 0) return new Color(24, 34, 52);
        float h = m.altura[k];
        float a = m.agua[k];
        float r = m.rio[k];
        if (a > h + 0.05 || h < m.marM) {
            double prof = Math.min(1.0, Math.max(0.0, (a - h) / 30.0));
            return new Color((int) (30 - 14 * prof), (int) (110 - 50 * prof),
                    (int) (200 - 40 * prof));
        }
        Color base;
        if (h < m.marM + 2) base = new Color(238, 220, 165);
        else if (h < 25) base = new Color(110, 190, 95);
        else if (h < 60) base = new Color(80, 160, 80);
        else if (h < 120) base = new Color(145, 150, 85);
        else if (h < 230) base = new Color(155, 125, 95);
        else base = new Color(235, 235, 230);
        if (r > 0.08) {
            double t = Math.min(1.0, r);
            base = new Color(
                    (int) (base.getRed() * (1 - t) + 60 * t),
                    (int) (base.getGreen() * (1 - t) + 180 * t),
                    (int) (base.getBlue() * (1 - t) + 230 * t));
        }
        return base;
    }

    static class AssentamentoMapa {
        String nome;
        String tipo;
        double x;
        double z;
        double raio;
    }

    /** Mapa com norte para cima; cada assentamento do manifesto vira um
     * circulo do tamanho da pegada, capital em rosa com cruz e nome. */
    static BufferedImage desenharMapa(Mundo m,
                                      List<AssentamentoMapa> assentamentos,
                                      int lado) {
        BufferedImage img = new BufferedImage(lado, lado, BufferedImage.TYPE_INT_RGB);
        for (int py = 0; py < lado; py++) {
            int sj = Math.min(m.sn - 1, (lado - 1 - py) * m.sn / lado);
            for (int px = 0; px < lado; px++) {
                int si = Math.min(m.sn - 1, px * m.sn / lado);
                img.setRGB(px, py, corMapa(m, sj * m.sn + si).getRGB());
            }
        }
        if (assentamentos != null && !assentamentos.isEmpty() && m.mundoM > 0) {
            Graphics2D g = img.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,
                               RenderingHints.VALUE_ANTIALIAS_ON);
            double escala = lado / m.mundoM;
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
                if (a.nome != null && lado >= 640) {
                    g.setFont(new Font(Font.SANS_SERIF, Font.BOLD,
                                       capital ? 15 : 12));
                    int tx = Math.min(lado - 70, cx + r + 4);
                    int ty = Math.max(14, cy - r - 4);
                    g.setColor(new Color(20, 24, 32));
                    g.drawString(a.nome, tx + 1, ty + 1);
                    g.setColor(Color.WHITE);
                    g.drawString(a.nome, tx, ty);
                }
            }
            g.dispose();
        }
        return img;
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

    // ---------- interface ----------
    final JTextField campoBin = new JTextField();
    final JTextField campoSemente = new JTextField("7");
    final JTextField campoPesos = new JTextField("dados/pesos.csv");
    final JComboBox<String> comboEstilo = new JComboBox<>(
            new String[]{"mesopotamico", "vila", "deserto", "costeiro"});
    final JComboBox<String> comboNucleos = new JComboBox<>(
            new String[]{"1/2", "1/4", "1/8", "todos", "1", "2", "4"});
    final JTextField campoSaida = new JTextField("saida");
    final JCheckBox centroManual = new JCheckBox("Centro manual da capital");
    final JTextField campoCentroX = new JTextField();
    final JTextField campoCentroZ = new JTextField();
    final JTextField campoEet = new JTextField(detectarEet());
    final JTextField campoComandoEet = new JTextField("./run.sh {mundo} --marduk {cidade}");
    final JTextArea log = new JTextArea();
    final JTextArea status = new JTextArea("Escolha um enki.bin ou gere a cidade local.");
    final PainelImagem painelMapa = new PainelImagem(
            "Sem mundo carregado. Escolha um enki.bin para ver o mapa.");
    final PainelImagem painelIso = new PainelImagem(
            "Sem assentamentos ainda. Gere para ver o isometrico.");
    JButton botaoGerar;
    Mundo mundoAtual;
    Double centroCidadeX;
    Double centroCidadeZ;
    List<AssentamentoMapa> assentamentos = List.of();

    static String detectarEet() {
        for (String candidato : new String[]{
                "../Enuma-Elish-Tests", "../enuma-tests",
                "../../Enuma-Elish-Tests"}) {
            if (Files.isDirectory(Paths.get(candidato))) return candidato;
        }
        return "../Enuma-Elish-Tests";
    }

    static class PainelImagem extends JPanel {
        BufferedImage imagem;
        final String vazio;
        PainelImagem(String vazio) {
            this.vazio = vazio;
            setBackground(new Color(24, 28, 36));
            setPreferredSize(new Dimension(720, 620));
            setMinimumSize(new Dimension(320, 260));
        }
        void mostrar(BufferedImage img) {
            imagem = img;
            repaint();
        }
        @Override protected void paintComponent(Graphics g) {
            super.paintComponent(g);
            if (imagem == null) {
                g.setColor(new Color(200, 205, 215));
                FontMetrics fm = g.getFontMetrics();
                int larguraMax = Math.max(80, getWidth() - 48);
                int y = 40;
                StringBuilder linhaAtual = new StringBuilder();
                for (String palavra : vazio.split(" ")) {
                    String candidata = linhaAtual.length() == 0
                            ? palavra : linhaAtual + " " + palavra;
                    if (fm.stringWidth(candidata) > larguraMax
                            && linhaAtual.length() > 0) {
                        g.drawString(linhaAtual.toString(), 24, y);
                        y += fm.getHeight() + 4;
                        linhaAtual = new StringBuilder(palavra);
                    } else {
                        linhaAtual = new StringBuilder(candidata);
                    }
                }
                if (linhaAtual.length() > 0) g.drawString(linhaAtual.toString(), 24, y);
                return;
            }
            double escala = Math.min((double) getWidth() / imagem.getWidth(),
                    (double) getHeight() / imagem.getHeight());
            int w = (int) (imagem.getWidth() * escala);
            int h = (int) (imagem.getHeight() * escala);
            g.drawImage(imagem, (getWidth() - w) / 2, (getHeight() - h) / 2, w, h, null);
        }
    }

    void registrar(String linha) {
        SwingUtilities.invokeLater(() -> {
            log.append(linha + "\n");
            log.setCaretPosition(log.getDocument().getLength());
        });
    }

    static void prepararCampo(JComponent campo) {
        campo.setMinimumSize(new Dimension(150, 30));
        campo.setPreferredSize(new Dimension(235, 30));
    }

    static void prepararBotao(JButton botao) {
        botao.setMinimumSize(new Dimension(104, 32));
        botao.setPreferredSize(new Dimension(108, 32));
        botao.setMargin(new Insets(4, 10, 4, 10));
    }

    JButton botaoEscolher(JTextField campo, boolean pasta, Runnable depois) {
        JButton b = new JButton("Escolher");
        prepararBotao(b);
        b.addActionListener(e -> {
            JFileChooser fc = new JFileChooser(
                    campo.getText().isBlank() ? "." : campo.getText());
            fc.setFileSelectionMode(pasta
                    ? JFileChooser.DIRECTORIES_ONLY : JFileChooser.FILES_ONLY);
            if (fc.showOpenDialog(thisFrame()) == JFileChooser.APPROVE_OPTION) {
                campo.setText(fc.getSelectedFile().getPath());
                if (depois != null) depois.run();
            }
        });
        return b;
    }

    JFrame frame;
    JFrame thisFrame() { return frame; }

    JSplitPane montarPainel() {
        comboNucleos.setEditable(true);
        for (JComponent campo : new JComponent[]{campoBin, campoSemente,
                campoPesos, comboEstilo, comboNucleos, campoSaida,
                campoEet, campoComandoEet}) prepararCampo(campo);
        campoCentroX.setEnabled(false);
        campoCentroZ.setEnabled(false);
        campoCentroX.setMinimumSize(new Dimension(72, 30));
        campoCentroZ.setMinimumSize(new Dimension(72, 30));
        centroManual.addActionListener(e -> {
            campoCentroX.setEnabled(centroManual.isSelected());
            campoCentroZ.setEnabled(centroManual.isSelected());
        });

        JPanel controles = new JPanel(new GridBagLayout());
        controles.setBorder(BorderFactory.createEmptyBorder(12, 12, 12, 12));
        controles.setMinimumSize(new Dimension(455, 0));
        controles.setPreferredSize(new Dimension(515, 760));
        // Cada linha: rotulo fixo, campo elastico e botao inteiro. Nada
        // depende da largura preferida gigante de JTextField sem colunas.
        int[] y = {0};
        class Formulario {
            void linha(String rotulo, JComponent campo, JButton botao) {
                GridBagConstraints g = new GridBagConstraints();
                g.gridy = y[0]++;
                g.insets = new Insets(4, 4, 4, 4);
                g.anchor = GridBagConstraints.WEST;
                g.fill = GridBagConstraints.HORIZONTAL;
                g.gridx = 0;
                g.weightx = 0;
                JLabel l = new JLabel(rotulo);
                l.setMinimumSize(new Dimension(122, 30));
                l.setPreferredSize(new Dimension(122, 30));
                controles.add(l, g);
                g.gridx = 1;
                g.weightx = 1;
                controles.add(campo, g);
                g.gridx = 2;
                g.weightx = 0;
                if (botao != null) controles.add(botao, g);
                else controles.add(Box.createHorizontalStrut(108), g);
            }
            void larga(JComponent componente) {
                GridBagConstraints g = new GridBagConstraints();
                g.gridy = y[0]++;
                g.gridx = 0;
                g.gridwidth = 3;
                g.weightx = 1;
                g.insets = new Insets(4, 4, 4, 4);
                g.anchor = GridBagConstraints.WEST;
                g.fill = GridBagConstraints.HORIZONTAL;
                controles.add(componente, g);
            }
            void secundaria(JButton botao) {
                prepararBotao(botao);
                botao.setPreferredSize(new Dimension(260, 32));
                GridBagConstraints g = new GridBagConstraints();
                g.gridy = y[0]++;
                g.gridx = 1;
                g.gridwidth = 2;
                g.weightx = 1;
                g.insets = new Insets(2, 4, 4, 4);
                g.fill = GridBagConstraints.HORIZONTAL;
                controles.add(botao, g);
            }
        }
        Formulario f = new Formulario();

        f.linha("Mundo enki.bin", campoBin,
                botaoEscolher(campoBin, false, this::carregarMapa));
        JButton limparBin = new JButton("Cidade local, sem mundo");
        limparBin.addActionListener(e -> {
            campoBin.setText("");
            mundoAtual = null;
            centroCidadeX = null;
            centroCidadeZ = null;
            assentamentos = List.of();
            painelMapa.mostrar(null);
            status.setText("Cidade local: coordenadas locais, origem no zigurate.");
        });
        f.secundaria(limparBin);
        f.linha("Semente", campoSemente, null);
        f.linha("Pesos", campoPesos, botaoEscolher(campoPesos, false, null));
        JButton editarPesos = new JButton("Editar pesos");
        editarPesos.addActionListener(e -> editarPesos());
        f.secundaria(editarPesos);
        f.linha("Estilo", comboEstilo, null);
        f.linha("Nucleos", comboNucleos, null);
        f.linha("Pasta de saida", campoSaida,
                botaoEscolher(campoSaida, true, null));

        JPanel centroCampos = new JPanel(new GridBagLayout());
        GridBagConstraints cg = new GridBagConstraints();
        cg.insets = new Insets(0, 2, 0, 2);
        cg.fill = GridBagConstraints.HORIZONTAL;
        cg.gridx = 0; centroCampos.add(new JLabel("x m"), cg);
        cg.gridx = 1; cg.weightx = 1; centroCampos.add(campoCentroX, cg);
        cg.gridx = 2; cg.weightx = 0; centroCampos.add(new JLabel("z m"), cg);
        cg.gridx = 3; cg.weightx = 1; centroCampos.add(campoCentroZ, cg);
        // Checkbox ocupa a coluna do rotulo, campos ocupam o resto.
        GridBagConstraints gCentro = new GridBagConstraints();
        gCentro.gridy = y[0]++;
        gCentro.insets = new Insets(4, 4, 4, 4);
        gCentro.anchor = GridBagConstraints.WEST;
        gCentro.fill = GridBagConstraints.HORIZONTAL;
        gCentro.gridx = 0;
        controles.add(centroManual, gCentro);
        gCentro.gridx = 1;
        gCentro.gridwidth = 2;
        gCentro.weightx = 1;
        controles.add(centroCampos, gCentro);

        f.linha("Pasta do EET", campoEet,
                botaoEscolher(campoEet, true, null));
        f.linha("Comando do EET", campoComandoEet, null);

        JTextArea dicaEet = new JTextArea(
                "{mundo} e o enki.bin, {cidade} e o cidade.obj gerado, "
                + "{saida} e a pasta. Ajuste se o run.sh do EET pedir outra forma.");
        dicaEet.setEditable(false);
        dicaEet.setLineWrap(true);
        dicaEet.setWrapStyleWord(true);
        dicaEet.setOpaque(false);
        dicaEet.setRows(3);
        dicaEet.setFont(new Font(Font.SANS_SERIF, Font.PLAIN, 13));
        f.larga(dicaEet);

        botaoGerar = new JButton("Gerar tudo");
        botaoGerar.setFont(botaoGerar.getFont().deriveFont(Font.BOLD, 15f));
        botaoGerar.addActionListener(e -> gerar());
        JButton botaoSalvar = new JButton("Salvar saida");
        botaoSalvar.addActionListener(e -> salvarSaida());
        JButton botaoEet = new JButton("Abrir no EET");
        botaoEet.addActionListener(e -> abrirNoEet());
        for (JButton b : new JButton[]{botaoGerar, botaoSalvar, botaoEet}) {
            prepararBotao(b);
            b.setPreferredSize(new Dimension(150, 42));
            b.setMinimumSize(new Dimension(132, 42));
        }
        JPanel botoes = new JPanel(new GridLayout(1, 3, 8, 0));
        botoes.add(botaoGerar);
        botoes.add(botaoSalvar);
        botoes.add(botaoEet);
        botoes.setMinimumSize(new Dimension(412, 42));
        f.larga(botoes);

        status.setEditable(false);
        status.setLineWrap(true);
        status.setWrapStyleWord(true);
        status.setOpaque(false);
        status.setRows(3);
        status.setFont(new Font(Font.SANS_SERIF, Font.PLAIN, 13));
        f.larga(status);

        // Espaco elastico no fim sem empurrar os controles para fora.
        GridBagConstraints gFim = new GridBagConstraints();
        gFim.gridy = y[0]++;
        gFim.gridx = 0;
        gFim.gridwidth = 3;
        gFim.weighty = 1;
        controles.add(Box.createVerticalGlue(), gFim);

        log.setEditable(false);
        log.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
        JTabbedPane abas = new JTabbedPane();
        abas.setMinimumSize(new Dimension(360, 320));
        abas.addTab("Mapa do mundo", painelMapa);
        abas.addTab("Isometrico", painelIso);
        abas.addTab("Log", new JScrollPane(log));

        JScrollPane rolagem = new JScrollPane(controles);
        rolagem.setMinimumSize(new Dimension(478, 420));
        rolagem.setPreferredSize(new Dimension(530, 760));
        rolagem.getVerticalScrollBar().setUnitIncrement(18);
        rolagem.getHorizontalScrollBar().setUnitIncrement(18);

        JSplitPane divisao = new JSplitPane(
                JSplitPane.HORIZONTAL_SPLIT, rolagem, abas);
        divisao.setResizeWeight(0.42);
        divisao.setDividerLocation(545);
        divisao.setContinuousLayout(true);
        divisao.setOneTouchExpandable(true);
        return divisao;
    }

    void montar() {
        frame = new JFrame("Marduk Open Structures Generator");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        frame.setContentPane(montarPainel());
        frame.setMinimumSize(new Dimension(1020, 680));
        frame.setSize(1280, 820);
        frame.setLocationRelativeTo(null);
        frame.setVisible(true);
        registrar("Marduk pronto. Binario esperado em target/release/marduk.");
        recarregarPreview();
    }

    static void aplicarTema() {
        try {
            UIManager.setLookAndFeel(UIManager.getSystemLookAndFeelClassName());
        } catch (Exception ignorado) {
            // Metal padrao continua utilizavel.
        }
    }

    static void renderizarInterfacePng(Path saida, int largura, int altura)
            throws Exception {
        aplicarTema();
        Marduk app = new Marduk();
        JSplitPane painel = app.montarPainel();
        painel.setSize(largura, altura);
        painel.addNotify();
        painel.setDividerLocation(545);
        painel.validate();
        painel.doLayout();
        // Segunda passada: JScrollPane e JSplitPane ajustam filhos no
        // primeiro layout, o screenshot precisa do tamanho final.
        painel.validate();
        painel.doLayout();
        BufferedImage img = new BufferedImage(
                largura, altura, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = img.createGraphics();
        g.setColor(UIManager.getColor("Panel.background"));
        g.fillRect(0, 0, largura, altura);
        painel.paintAll(g);
        g.dispose();
        if (saida.getParent() != null) Files.createDirectories(saida.getParent());
        ImageIO.write(img, "png", saida.toFile());
        System.out.println("interface " + saida + " " + largura + "x" + altura);
    }

    void editarPesos() {
        Path arquivo = Paths.get(campoPesos.getText().trim());
        JTextArea texto = new JTextArea(16, 52);
        texto.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 13));
        try {
            texto.setText(Files.readString(arquivo));
        } catch (Exception ex) {
            texto.setText("versao,1\n");
            registrar("pesos nao lidos de " + arquivo + ": " + ex.getMessage());
        }
        JDialog dialogo = new JDialog(frame, "Pesos: " + arquivo, true);
        JButton salvar = new JButton("Salvar pesos versionados");
        salvar.addActionListener(e -> {
            try {
                String txt = texto.getText();
                Matcher mt = Pattern.compile("versao,(\\d+)").matcher(txt);
                if (mt.find()) {
                    int versao = Integer.parseInt(mt.group(1)) + 1;
                    txt = mt.replaceFirst("versao," + versao);
                }
                if (arquivo.getParent() != null) {
                    Files.createDirectories(arquivo.getParent());
                }
                Files.writeString(arquivo, txt);
                texto.setText(txt);
                registrar("pesos salvos em " + arquivo + " com versao subida.");
                dialogo.dispose();
            } catch (Exception ex) {
                JOptionPane.showMessageDialog(dialogo, ex.toString());
            }
        });
        dialogo.setLayout(new BorderLayout());
        dialogo.add(new JScrollPane(texto), BorderLayout.CENTER);
        dialogo.add(salvar, BorderLayout.SOUTH);
        dialogo.pack();
        dialogo.setLocationRelativeTo(frame);
        dialogo.setVisible(true);
    }

    void carregarMapa() {
        String bin = campoBin.getText().trim();
        if (bin.isBlank()) return;
        status.setText("Lendo o mapa amostrado de " + bin + " ...");
        new SwingWorker<Mundo, Void>() {
            @Override protected Mundo doInBackground() throws Exception {
                return lerMundoAmostrado(Paths.get(bin));
            }
            @Override protected void done() {
                try {
                    mundoAtual = get();
                    redesenharMapa();
                    status.setText("Mundo grade " + mundoAtual.grade + ", lado "
                            + Math.round(mundoAtual.mundoM) + " m, mar "
                            + mundoAtual.marM + " m. Gere para assentar capital, cidades, vilas, aldeias e povoados.");
                    registrar("mapa carregado: grade " + mundoAtual.grade
                            + " amostra " + mundoAtual.sn + "x" + mundoAtual.sn);
                } catch (Exception ex) {
                    status.setText("Erro lendo o mundo.");
                    registrar("erro lendo o mundo: " + causa(ex));
                }
            }
        }.execute();
    }

    void redesenharMapa() {
        if (mundoAtual == null) return;
        painelMapa.mostrar(desenharMapa(mundoAtual, assentamentos, 900));
    }

    static String causa(Exception ex) {
        Throwable t = ex.getCause() != null ? ex.getCause() : ex;
        return String.valueOf(t.getMessage());
    }

    Path binario() {
        Path local = Paths.get("target/release/marduk");
        if (Files.isExecutable(local)) return local;
        Path exe = Paths.get("target/release/marduk.exe");
        if (Files.isExecutable(exe)) return exe;
        return null;
    }

    void gerar() {
        Path binario = binario();
        if (binario == null) {
            registrar("erro: binario nao encontrado em target/release/marduk. "
                    + "Rode ./run.sh smoke uma vez para compilar.");
            status.setText("Compile antes com ./run.sh smoke.");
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
        comando.add("--saida");
        comando.add(campoSaida.getText().trim());
        if (!campoBin.getText().trim().isBlank()) {
            comando.add("--bin");
            comando.add(campoBin.getText().trim());
            if (centroManual.isSelected()) {
                comando.add("--centro");
                comando.add(campoCentroX.getText().trim() + ","
                        + campoCentroZ.getText().trim());
            }
        }
        botaoGerar.setEnabled(false);
        status.setText("Gerando ...");
        registrar("$ " + String.join(" ", comando));
        executarComLog(comando, null, codigo -> {
            botaoGerar.setEnabled(true);
            if (codigo == 0) {
                status.setText("Assentamentos gerados em " + campoSaida.getText().trim() + ".");
                recarregarPreview();
            } else {
                status.setText("Geracao falhou com codigo " + codigo + ". Veja o log.");
            }
        });
    }

    interface AoTerminar { void aplicar(int codigo); }

    void executarComLog(List<String> comando, Path diretorio, AoTerminar aoTerminar) {
        new SwingWorker<Integer, String>() {
            @Override protected Integer doInBackground() throws Exception {
                ProcessBuilder pb = new ProcessBuilder(comando);
                if (diretorio != null) pb.directory(diretorio.toFile());
                pb.redirectErrorStream(true);
                Process processo = pb.start();
                try (BufferedReader leitor = new BufferedReader(
                        new InputStreamReader(processo.getInputStream()))) {
                    String linha;
                    while ((linha = leitor.readLine()) != null) publish(linha);
                }
                return processo.waitFor();
            }
            @Override protected void process(List<String> linhas) {
                for (String linha : linhas) registrar(linha);
            }
            @Override protected void done() {
                int codigo;
                try {
                    codigo = get();
                } catch (Exception ex) {
                    registrar("erro executando: " + causa(ex));
                    codigo = 1;
                }
                if (aoTerminar != null) aoTerminar.aplicar(codigo);
            }
        }.execute();
    }

    void recarregarPreview() {
        Path saida = Paths.get(campoSaida.getText().trim());
        Path manifesto = saida.resolve("manifesto.json");
        Path obj = saida.resolve("cidade.obj");
        Path mtl = saida.resolve("cidade.mtl");
        if (!Files.exists(obj) || !Files.exists(mtl)) return;
        new SwingWorker<BufferedImage, Void>() {
            String resumo;
            @Override protected BufferedImage doInBackground() throws Exception {
                if (Files.exists(manifesto)) {
                    String texto = Files.readString(manifesto);
                    centroCidadeX = numeroManifesto(texto, "centro_mundo_x");
                    centroCidadeZ = numeroManifesto(texto, "centro_mundo_z");
                    assentamentos = assentamentosManifesto(texto);
                    Double quantidade = numeroManifesto(
                            texto, "quantidade_assentamentos");
                    Double objetos = numeroManifesto(texto, "objetos");
                    Double casas = numeroManifesto(texto, "casas");
                    Double rejeitados = numeroManifesto(texto, "lotes_rejeitados_terreno");
                    resumo = "assentamentos "
                            + (quantidade == null ? assentamentos.size()
                                                  : quantidade.intValue())
                            + ", coordenadas " + textoManifesto(texto, "coordenadas")
                            + ", estilo " + textoManifesto(texto, "estilo")
                            + ", objetos " + (objetos == null ? "?" : objetos.intValue())
                            + ", casas " + (casas == null ? "?" : casas.intValue())
                            + ", lotes rejeitados pelo terreno "
                            + (rejeitados == null ? "?" : rejeitados.intValue())
                            + (centroCidadeX == null ? ""
                               : ", centro " + Math.round(centroCidadeX) + ","
                                 + Math.round(centroCidadeZ));
                }
                PreviewEditor.angulo = 0;
                PreviewEditor.zoom = 1.0;
                PreviewEditor.modoCostas = false;
                PreviewEditor.carregar(obj, mtl);
                return PreviewEditor.render(1100, 825);
            }
            @Override protected void done() {
                try {
                    painelIso.mostrar(get());
                    redesenharMapa();
                    if (resumo != null) {
                        status.setText("Assentamentos: " + resumo + ".");
                        registrar("preview: " + resumo);
                    }
                } catch (Exception ex) {
                    registrar("erro no preview: " + causa(ex));
                }
            }
        }.execute();
    }

    void salvarSaida() {
        Path saida = Paths.get(campoSaida.getText().trim());
        if (!Files.isDirectory(saida)) {
            status.setText("Nada para salvar: gere os assentamentos antes.");
            return;
        }
        JFileChooser fc = new JFileChooser(".");
        fc.setFileSelectionMode(JFileChooser.DIRECTORIES_ONLY);
        fc.setDialogTitle("Salvar pacote dos assentamentos em");
        if (fc.showSaveDialog(frame) != JFileChooser.APPROVE_OPTION) return;
        Path destino = fc.getSelectedFile().toPath();
        String[] pacote = {"cidade.obj", "cidade.mtl", "cidade.bin",
                "cidade-lod1.obj", "cidade-lod1.mtl", "cidade-lod1.bin",
                "manifesto.json", "validacao.csv"};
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
                try {
                    status.setText(get() + " arquivos salvos em " + destino + ".");
                } catch (Exception ex) {
                    status.setText("Erro salvando a saida.");
                    registrar("erro salvando: " + causa(ex));
                }
            }
        }.execute();
    }

    void abrirNoEet() {
        Path eet = Paths.get(campoEet.getText().trim());
        if (!Files.isDirectory(eet) || !Files.exists(eet.resolve("run.sh"))) {
            status.setText("EET nao encontrado em " + eet + ". Confira a pasta.");
            registrar("erro: run.sh do EET nao encontrado em " + eet);
            return;
        }
        Path saida = Paths.get(campoSaida.getText().trim()).toAbsolutePath();
        String mundo = campoBin.getText().trim().isBlank() ? ""
                : Paths.get(campoBin.getText().trim()).toAbsolutePath().toString();
        String comandoTexto = campoComandoEet.getText()
                .replace("{mundo}", mundo)
                .replace("{cidade}", saida.resolve("cidade.obj").toString())
                .replace("{saida}", saida.toString());
        List<String> comando = new ArrayList<>();
        for (String parte : comandoTexto.trim().split("\\s+")) {
            if (!parte.isBlank()) comando.add(parte);
        }
        if (comando.isEmpty()) {
            status.setText("Comando do EET vazio.");
            return;
        }
        status.setText("Abrindo no EET, log na aba Log. A interface nao trava.");
        registrar("$ (em " + eet + ") " + String.join(" ", comando));
        executarComLog(comando, eet, codigo ->
                registrar("EET terminou com codigo " + codigo + "."));
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && (args[0].equals("--help") || args[0].equals("-h"))) {
            System.out.println("uso: Marduk            abre a interface");
            System.out.println("     Marduk --mapa-png mundo.bin manifesto.json|- mapa.png");
            System.out.println("     Marduk --iso-png cidade.obj cidade.mtl iso.png");
            System.out.println("     Marduk --interface-png interface.png [largura altura]");
            return;
        }
        if (args.length == 4 && args[0].equals("--mapa-png")) {
            Mundo m = lerMundoAmostrado(Paths.get(args[1]));
            List<AssentamentoMapa> lista = List.of();
            if (!args[2].equals("-")) {
                String texto = Files.readString(Paths.get(args[2]));
                lista = assentamentosManifesto(texto);
            }
            ImageIO.write(desenharMapa(m, lista, 1000), "png", new File(args[3]));
            System.out.println("mapa " + args[3] + " grade=" + m.grade
                    + " amostra=" + m.sn + " assentamentos=" + lista.size());
            return;
        }
        if (args.length == 4 && args[0].equals("--iso-png")) {
            PreviewEditor.carregar(Paths.get(args[1]), Paths.get(args[2]));
            ImageIO.write(PreviewEditor.render(1400, 1050), "png", new File(args[3]));
            System.out.println("isometrico " + args[3]
                    + " triangulos=" + PreviewEditor.tris.size()
                    + " centro=" + Math.round(PreviewEditor.centroX) + ","
                    + Math.round(PreviewEditor.centroZ));
            return;
        }
        if (args.length >= 2 && args[0].equals("--interface-png")) {
            int largura = args.length >= 4 ? Integer.parseInt(args[2]) : 1280;
            int altura = args.length >= 4 ? Integer.parseInt(args[3]) : 820;
            renderizarInterfacePng(Paths.get(args[1]), largura, altura);
            return;
        }
        aplicarTema();
        SwingUtilities.invokeLater(() -> new Marduk().montar());
    }
}
