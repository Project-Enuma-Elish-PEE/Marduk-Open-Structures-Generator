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
 * centro automatico ou manual, gera chamando o binario release em Rust com
 * log ao vivo e mostra o mapa do mundo amostrado com o retangulo da cidade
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

    /** Mapa com norte para cima; retangulo da muralha se houver centro. */
    static BufferedImage desenharMapa(Mundo m, Double centroX, Double centroZ, int lado) {
        BufferedImage img = new BufferedImage(lado, lado, BufferedImage.TYPE_INT_RGB);
        for (int py = 0; py < lado; py++) {
            int sj = Math.min(m.sn - 1, (lado - 1 - py) * m.sn / lado);
            for (int px = 0; px < lado; px++) {
                int si = Math.min(m.sn - 1, px * m.sn / lado);
                img.setRGB(px, py, corMapa(m, sj * m.sn + si).getRGB());
            }
        }
        if (centroX != null && centroZ != null && m.mundoM > 0) {
            Graphics2D g = img.createGraphics();
            double escala = lado / m.mundoM;
            int x0 = (int) Math.round((centroX - 104) * escala);
            int x1 = (int) Math.round((centroX + 104) * escala);
            int y0 = lado - (int) Math.round((centroZ + 104) * escala);
            int y1 = lado - (int) Math.round((centroZ - 104) * escala);
            int cx = (int) Math.round(centroX * escala);
            int cy = lado - (int) Math.round(centroZ * escala);
            g.setColor(new Color(255, 40, 90));
            g.setStroke(new BasicStroke(Math.max(2f, lado / 320f)));
            g.drawRect(x0, y0, Math.max(3, x1 - x0), Math.max(3, y1 - y0));
            int cruz = Math.max(6, lado / 80);
            g.drawLine(cx - cruz, cy, cx + cruz, cy);
            g.drawLine(cx, cy - cruz, cx, cy + cruz);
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

    // ---------- interface ----------
    final JTextField campoBin = new JTextField();
    final JTextField campoSemente = new JTextField("7");
    final JTextField campoPesos = new JTextField("dados/pesos.csv");
    final JComboBox<String> comboEstilo = new JComboBox<>(
            new String[]{"mesopotamico", "vila", "deserto", "costeiro"});
    final JComboBox<String> comboNucleos = new JComboBox<>(
            new String[]{"1/2", "1/4", "1/8", "todos", "1", "2", "4"});
    final JTextField campoSaida = new JTextField("saida");
    final JCheckBox centroManual = new JCheckBox("Centro manual");
    final JTextField campoCentroX = new JTextField();
    final JTextField campoCentroZ = new JTextField();
    final JTextField campoEet = new JTextField(detectarEet());
    final JTextField campoComandoEet = new JTextField("./run.sh {mundo} --marduk {cidade}");
    final JTextArea log = new JTextArea();
    final JLabel status = new JLabel("Escolha um enki.bin ou gere a cidade local.");
    final PainelImagem painelMapa = new PainelImagem(
            "Sem mundo carregado. Escolha um enki.bin para ver o mapa.");
    final PainelImagem painelIso = new PainelImagem(
            "Sem cidade ainda. Gere para ver o isometrico.");
    JButton botaoGerar;
    Mundo mundoAtual;
    Double centroCidadeX;
    Double centroCidadeZ;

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
            setPreferredSize(new Dimension(760, 620));
        }
        void mostrar(BufferedImage img) {
            imagem = img;
            repaint();
        }
        @Override protected void paintComponent(Graphics g) {
            super.paintComponent(g);
            if (imagem == null) {
                g.setColor(new Color(200, 205, 215));
                g.drawString(vazio, 24, 40);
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

    JPanel linha(String rotulo, JComponent campo, JButton botao) {
        JPanel p = new JPanel(new BorderLayout(6, 0));
        JLabel l = new JLabel(rotulo);
        l.setPreferredSize(new Dimension(150, 24));
        p.add(l, BorderLayout.WEST);
        p.add(campo, BorderLayout.CENTER);
        if (botao != null) p.add(botao, BorderLayout.EAST);
        p.setMaximumSize(new Dimension(Integer.MAX_VALUE, 32));
        return p;
    }

    JButton botaoEscolher(JTextField campo, boolean pasta, Runnable depois) {
        JButton b = new JButton("Escolher");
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

    void montar() {
        frame = new JFrame("Marduk Open Structures Generator");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        comboNucleos.setEditable(true);
        campoCentroX.setEnabled(false);
        campoCentroZ.setEnabled(false);
        centroManual.addActionListener(e -> {
            campoCentroX.setEnabled(centroManual.isSelected());
            campoCentroZ.setEnabled(centroManual.isSelected());
        });

        JPanel controles = new JPanel();
        controles.setLayout(new BoxLayout(controles, BoxLayout.Y_AXIS));
        controles.setBorder(BorderFactory.createEmptyBorder(10, 10, 10, 10));
        controles.add(linha("Mundo enki.bin", campoBin,
                botaoEscolher(campoBin, false, this::carregarMapa)));
        JButton limparBin = new JButton("Cidade local, sem mundo");
        limparBin.addActionListener(e -> {
            campoBin.setText("");
            mundoAtual = null;
            centroCidadeX = null;
            centroCidadeZ = null;
            painelMapa.mostrar(null);
            status.setText("Cidade local: coordenadas locais, origem no zigurate.");
        });
        controles.add(linha("", limparBin, null));
        controles.add(linha("Semente", campoSemente, null));
        JButton editarPesos = new JButton("Editar pesos");
        editarPesos.addActionListener(e -> editarPesos());
        JPanel pesosLinha = linha("Pesos", campoPesos,
                botaoEscolher(campoPesos, false, null));
        controles.add(pesosLinha);
        controles.add(linha("", editarPesos, null));
        controles.add(linha("Estilo", comboEstilo, null));
        controles.add(linha("Nucleos", comboNucleos, null));
        controles.add(linha("Pasta de saida", campoSaida,
                botaoEscolher(campoSaida, true, null)));
        JPanel centroLinha = new JPanel(new BorderLayout(6, 0));
        centroLinha.add(centroManual, BorderLayout.WEST);
        JPanel centroCampos = new JPanel(new GridLayout(1, 4, 4, 0));
        centroCampos.add(new JLabel("x m"));
        centroCampos.add(campoCentroX);
        centroCampos.add(new JLabel("z m"));
        centroCampos.add(campoCentroZ);
        centroLinha.add(centroCampos, BorderLayout.CENTER);
        centroLinha.setMaximumSize(new Dimension(Integer.MAX_VALUE, 32));
        controles.add(centroLinha);
        controles.add(linha("Pasta do EET", campoEet,
                botaoEscolher(campoEet, true, null)));
        controles.add(linha("Comando do EET", campoComandoEet, null));
        JLabel dicaEet = new JLabel(
                "<html>{mundo} e o enki.bin, {cidade} e o cidade.obj gerado, "
                + "{saida} e a pasta. Ajuste se o run.sh do EET pedir outra forma.</html>");
        dicaEet.setMaximumSize(new Dimension(Integer.MAX_VALUE, 44));
        controles.add(dicaEet);

        botaoGerar = new JButton("Gerar cidade");
        botaoGerar.setFont(botaoGerar.getFont().deriveFont(Font.BOLD, 15f));
        botaoGerar.addActionListener(e -> gerar());
        JButton botaoSalvar = new JButton("Salvar saida");
        botaoSalvar.addActionListener(e -> salvarSaida());
        JButton botaoEet = new JButton("Abrir no EET");
        botaoEet.addActionListener(e -> abrirNoEet());
        JPanel botoes = new JPanel(new GridLayout(1, 3, 6, 0));
        botoes.add(botaoGerar);
        botoes.add(botaoSalvar);
        botoes.add(botaoEet);
        botoes.setMaximumSize(new Dimension(Integer.MAX_VALUE, 40));
        controles.add(Box.createVerticalStrut(8));
        controles.add(botoes);
        controles.add(Box.createVerticalStrut(8));
        status.setMaximumSize(new Dimension(Integer.MAX_VALUE, 60));
        controles.add(status);
        controles.add(Box.createVerticalGlue());

        log.setEditable(false);
        log.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
        JTabbedPane abas = new JTabbedPane();
        abas.addTab("Mapa do mundo", painelMapa);
        abas.addTab("Isometrico", painelIso);
        abas.addTab("Log", new JScrollPane(log));

        JScrollPane rolagem = new JScrollPane(controles);
        rolagem.setPreferredSize(new Dimension(430, 700));
        frame.setLayout(new BorderLayout());
        frame.add(rolagem, BorderLayout.WEST);
        frame.add(abas, BorderLayout.CENTER);
        frame.setSize(1280, 820);
        frame.setLocationRelativeTo(null);
        frame.setVisible(true);
        registrar("Marduk pronto. Binario esperado em target/release/marduk.");
        recarregarPreview();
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
                            + mundoAtual.marM + " m. Gere para assentar a cidade.");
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
        painelMapa.mostrar(desenharMapa(mundoAtual, centroCidadeX, centroCidadeZ, 900));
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
                status.setText("Cidade gerada em " + campoSaida.getText().trim() + ".");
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
                    Double objetos = numeroManifesto(texto, "objetos");
                    Double casas = numeroManifesto(texto, "casas");
                    Double rejeitados = numeroManifesto(texto, "lotes_rejeitados_terreno");
                    resumo = "coordenadas " + textoManifesto(texto, "coordenadas")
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
                        status.setText("Cidade: " + resumo + ".");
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
            status.setText("Nada para salvar: gere a cidade antes.");
            return;
        }
        JFileChooser fc = new JFileChooser(".");
        fc.setFileSelectionMode(JFileChooser.DIRECTORIES_ONLY);
        fc.setDialogTitle("Salvar pacote da cidade em");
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
            return;
        }
        if (args.length == 4 && args[0].equals("--mapa-png")) {
            Mundo m = lerMundoAmostrado(Paths.get(args[1]));
            Double cx = null;
            Double cz = null;
            if (!args[2].equals("-")) {
                String texto = Files.readString(Paths.get(args[2]));
                cx = numeroManifesto(texto, "centro_mundo_x");
                cz = numeroManifesto(texto, "centro_mundo_z");
            }
            ImageIO.write(desenharMapa(m, cx, cz, 1000), "png", new File(args[3]));
            System.out.println("mapa " + args[3] + " grade=" + m.grade
                    + " amostra=" + m.sn + " centro=" + cx + "," + cz);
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
        SwingUtilities.invokeLater(() -> new Marduk().montar());
    }
}
