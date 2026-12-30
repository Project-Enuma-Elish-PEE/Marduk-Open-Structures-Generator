import java.awt.*;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.List;
import java.util.regex.*;
import javax.imageio.ImageIO;
import javax.swing.*;
import javax.swing.border.*;
import javax.swing.plaf.ColorUIResource;
import javax.swing.plaf.metal.DefaultMetalTheme;
import javax.swing.plaf.metal.MetalLookAndFeel;

/**
 * Marduk: preview isometrico e editor de pesos em Java. Nao gera geometria.
 *
 * O render projeta cada vertice uma vez so e pinta direto no raster da
 * imagem, com z-buffer por pixel. A janela standalone tem angulo, zoom e
 * modo costas; a interface completa do Marduk reusa carregar e render.
 */
public class PreviewEditor {
    record Tri(int a, int b, int c, Color cor) {}

    static final Object TRAVA = new Object();
    static List<double[]> vertices = new ArrayList<>();
    static List<Tri> tris = new ArrayList<>();

    static double zoom = 1.0;
    // Auditoria visual: azimute em graus, centro do mundo, modo costas pinta
    // face com normal virada para longe da camera de magenta.
    static double angulo = 0, centroX = 0, centroZ = 0, centroY = 0;
    static double extensaoX = 320, extensaoZ = 320, extensaoY = 40;
    static boolean modoCostas = false;

    // ---------- carga OBJ/MTL ----------
    static void carregar(Path obj, Path mtl) throws Exception {
        Map<String, Color> mats = new HashMap<>();
        String atual = null;
        try (BufferedReader leitor = Files.newBufferedReader(mtl)) {
            String linha;
            int numero = 0;
            while ((linha = leitor.readLine()) != null) {
                numero++;
                String[] p = linha.trim().split("\\s+");
                if (p.length == 2 && p[0].equals("newmtl")) {
                    atual = p[1];
                } else if (p.length == 4 && p[0].equals("Kd") && atual != null) {
                    try {
                        float r = Float.parseFloat(p[1]);
                        float g = Float.parseFloat(p[2]);
                        float b = Float.parseFloat(p[3]);
                        if (!Float.isFinite(r) || !Float.isFinite(g)
                                || !Float.isFinite(b)) {
                            throw new NumberFormatException("Kd nao finito");
                        }
                        mats.put(atual, new Color(
                                limitar(r), limitar(g), limitar(b)));
                    } catch (NumberFormatException ex) {
                        throw new IOException(mtl + " linha " + numero
                                + ": Kd invalido", ex);
                    }
                }
            }
        }
        List<double[]> novosVertices = new ArrayList<>();
        List<Tri> novosTris = new ArrayList<>();
        Color cor = Color.GRAY;
        try (BufferedReader leitor = Files.newBufferedReader(obj)) {
            String linha;
            int numero = 0;
            while ((linha = leitor.readLine()) != null) {
                numero++;
                String texto = linha.trim();
                if (texto.isEmpty() || texto.charAt(0) == '#') continue;
                String[] p = texto.split("\\s+");
                try {
                    if (p.length >= 4 && p[0].equals("v")) {
                        double[] vertice = {
                                Double.parseDouble(p[1]),
                                Double.parseDouble(p[2]),
                                Double.parseDouble(p[3])};
                        if (!Double.isFinite(vertice[0])
                                || !Double.isFinite(vertice[1])
                                || !Double.isFinite(vertice[2])) {
                            throw new IllegalArgumentException(
                                    "vertice nao finito");
                        }
                        novosVertices.add(vertice);
                    } else if (p.length == 2 && p[0].equals("usemtl")) {
                        cor = mats.getOrDefault(p[1], Color.GRAY);
                    } else if (p.length >= 4 && p[0].equals("f")) {
                        // Leque: quad e poligono viram triangulos, indice
                        // negativo conta do fim, como manda o OBJ.
                        int primeiro = indice(p[1], novosVertices.size());
                        for (int k = 2; k + 1 < p.length; k++) {
                            novosTris.add(new Tri(primeiro,
                                    indice(p[k], novosVertices.size()),
                                    indice(p[k + 1], novosVertices.size()), cor));
                        }
                    }
                } catch (RuntimeException ex) {
                    throw new IOException(obj + " linha " + numero
                            + ": " + texto, ex);
                }
            }
        }
        // Auto-centro pelo bbox: cidade em coordenadas do mundo Enki, com
        // centro a quilometros da origem, cai no meio da tela igual a local.
        double novoCentroX = 0, novoCentroZ = 0, novoCentroY = 0;
        double novaExtensaoX = 320, novaExtensaoZ = 320, novaExtensaoY = 40;
        if (!novosVertices.isEmpty()) {
            double minx = 1e18, maxx = -1e18, miny = 1e18, maxy = -1e18;
            double minz = 1e18, maxz = -1e18;
            for (double[] v : novosVertices) {
                minx = Math.min(minx, v[0]); maxx = Math.max(maxx, v[0]);
                miny = Math.min(miny, v[1]); maxy = Math.max(maxy, v[1]);
                minz = Math.min(minz, v[2]); maxz = Math.max(maxz, v[2]);
            }
            novoCentroX = (minx + maxx) / 2;
            novoCentroZ = (minz + maxz) / 2;
            novoCentroY = miny;
            novaExtensaoX = Math.max(1, maxx - minx);
            novaExtensaoZ = Math.max(1, maxz - minz);
            novaExtensaoY = Math.max(1, maxy - miny);
        }
        synchronized (TRAVA) {
            vertices = novosVertices;
            tris = novosTris;
            centroX = novoCentroX;
            centroZ = novoCentroZ;
            centroY = novoCentroY;
            extensaoX = novaExtensaoX;
            extensaoZ = novaExtensaoZ;
            extensaoY = novaExtensaoY;
        }
    }

    static float limitar(float valor) {
        return Math.max(0f, Math.min(1f, valor));
    }

    static int indice(String token, int total) {
        int bruto = Integer.parseInt(token.split("/")[0]);
        int indice = bruto < 0 ? total + bruto : bruto - 1;
        if (indice < 0 || indice >= total) {
            throw new IllegalArgumentException(
                    "indice de vertice fora da malha: " + token);
        }
        return indice;
    }

    // ---------- render isometrico ----------
    static BufferedImage render(int largura, int altura) {
        synchronized (TRAVA) {
            return renderTravado(largura, altura);
        }
    }

    static BufferedImage renderTravado(int largura, int altura) {
        BufferedImage img = new BufferedImage(
                largura, altura, BufferedImage.TYPE_INT_RGB);
        int[] pixels = ((DataBufferInt) img.getRaster().getDataBuffer()).getData();
        Arrays.fill(pixels, new Color(135, 205, 245).getRGB());
        if (tris.isEmpty() || vertices.isEmpty()) return img;
        double[] zbuf = new double[largura * altura];
        Arrays.fill(zbuf, -1e18);
        // Escala pela extensao real projetada, nao por tamanho fixo: a
        // cidade inteira cabe na tela em coordenada local ou do mundo.
        double projLargura = (extensaoX + extensaoZ) * 0.866 + 16;
        double projAltura = (extensaoX + extensaoZ) * 0.5 + extensaoY + 16;
        double escala = Math.min(largura / projLargura, altura / projAltura) * zoom;
        // Cada vertice gira e projeta uma vez; triangulo so le o resultado.
        int total = vertices.size();
        double[] telaX = new double[total];
        double[] telaY = new double[total];
        double[] telaZ = new double[total];
        double[] mundoX = new double[total];
        double[] mundoY = new double[total];
        double[] mundoZ = new double[total];
        double rad = Math.toRadians(angulo);
        double cos = Math.cos(rad), sen = Math.sin(rad);
        for (int i = 0; i < total; i++) {
            double[] v = vertices.get(i);
            double x = v[0] - centroX, z = v[2] - centroZ;
            double gx = x * cos - z * sen;
            double gz = x * sen + z * cos;
            double gy = v[1] - centroY;
            mundoX[i] = gx; mundoY[i] = gy; mundoZ[i] = gz;
            telaX[i] = largura / 2.0 + (gx - gz) * 0.866 * escala;
            telaY[i] = altura * 0.5 + extensaoY * 0.5 * escala
                    - ((gx + gz) * 0.5 + gy) * escala;
            telaZ[i] = -gx - gz + gy;
        }
        for (Tri t : tris) {
            double ax = mundoX[t.a], ay = mundoY[t.a], az = mundoZ[t.a];
            double ux = mundoX[t.b] - ax, uy = mundoY[t.b] - ay, uz = mundoZ[t.b] - az;
            double vx = mundoX[t.c] - ax, vy = mundoY[t.c] - ay, vz = mundoZ[t.c] - az;
            double nx = uy * vz - uz * vy;
            double ny = uz * vx - ux * vz;
            double nz = ux * vy - uy * vx;
            double norma = Math.sqrt(nx * nx + ny * ny + nz * nz) + 1e-9;
            // Luz com sinal: normal invertida escurece em vez de fingir certa.
            double luz = 0.38 + 0.62 * Math.max(0.0,
                    (nx * 0.4 + ny * 0.85 + nz * 0.3) / norma);
            // Rumo do observador neste azimute: gradiente da profundidade.
            double costas = (-nx + ny - nz) / norma;
            int rgb;
            if (modoCostas && costas < 0.02) {
                rgb = 0xFF00C8;
            } else {
                int r = Math.min(255, (int) (t.cor.getRed() * luz));
                int g = Math.min(255, (int) (t.cor.getGreen() * luz));
                int b = Math.min(255, (int) (t.cor.getBlue() * luz));
                rgb = (r << 16) | (g << 8) | b;
            }
            double x0 = telaX[t.a], y0 = telaY[t.a], z0 = telaZ[t.a];
            double x1 = telaX[t.b], y1 = telaY[t.b], z1 = telaZ[t.b];
            double x2 = telaX[t.c], y2 = telaY[t.c], z2 = telaZ[t.c];
            int minx = Math.max(0, (int) Math.floor(Math.min(x0, Math.min(x1, x2))));
            int maxx = Math.min(largura - 1,
                    (int) Math.ceil(Math.max(x0, Math.max(x1, x2))));
            int miny = Math.max(0, (int) Math.floor(Math.min(y0, Math.min(y1, y2))));
            int maxy = Math.min(altura - 1,
                    (int) Math.ceil(Math.max(y0, Math.max(y1, y2))));
            double den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
            if (Math.abs(den) < 1e-9) continue;
            for (int y = miny; y <= maxy; y++) {
                int base = y * largura;
                for (int x = minx; x <= maxx; x++) {
                    double w0 = ((y1 - y2) * (x - x2) + (x2 - x1) * (y - y2)) / den;
                    double w1 = ((y2 - y0) * (x - x2) + (x0 - x2) * (y - y2)) / den;
                    double w2 = 1 - w0 - w1;
                    if (w0 < -0.001 || w1 < -0.001 || w2 < -0.001) continue;
                    double z = w0 * z0 + w1 * z1 + w2 * z2;
                    int idx = base + x;
                    if (z > zbuf[idx]) {
                        zbuf[idx] = z;
                        pixels[idx] = rgb;
                    }
                }
            }
        }
        return img;
    }

    // ---------- pesos ----------
    static final String[] ARQUETIPOS = {"casa", "mercado", "palacio",
            "templo", "torre", "muro", "ponte", "ruina"};

    /** Erro de validacao dos pesos, ou null se a tabela esta sa.
     * Mesma regra do motor Rust: peso inteiro sem sinal ate
     * 1000000, arquetipo conhecido sem duplicar, versao e
     * cabecalho uma vez so. Antes o editor aceitava peso
     * fracionario e NaN que o motor lia como zero silencioso. */
    static String validarPesos(String texto) {
        boolean temVersao = false, temCabecalho = false;
        Set<String> vistos = new HashSet<>();
        int linhasDados = 0;
        String[] linhas = texto.split("\n");
        for (int i = 0; i < linhas.length; i++) {
            String linha = linhas[i].trim();
            if (linha.isEmpty()) continue;
            if (linha.startsWith("versao,")) {
                if (temVersao) return "linha " + (i + 1) + ": versao duplicada";
                if (!linha.matches("versao,\\d+")) {
                    return "linha " + (i + 1) + ": versao tem que ser numero inteiro";
                }
                temVersao = true;
            } else if (linha.startsWith("arquetipo,")) {
                if (temCabecalho) {
                    return "linha " + (i + 1) + ": cabecalho duplicado";
                }
                temCabecalho = true;
            } else {
                String[] p = linha.split(",");
                if (p.length != 5) {
                    return "linha " + (i + 1)
                            + ": esperado arquetipo,peso_base,peso_centro,peso_margem,custo";
                }
                String nome = p[0].trim();
                if (!Arrays.asList(ARQUETIPOS).contains(nome)) {
                    return "linha " + (i + 1) + ": arquetipo desconhecido: " + nome;
                }
                if (!vistos.add(nome)) {
                    return "linha " + (i + 1) + ": arquetipo duplicado: " + nome;
                }
                for (int k = 1; k < 5; k++) {
                    String valor = p[k].trim();
                    if (!valor.matches("\\d+")) {
                        return "linha " + (i + 1)
                                + ": peso tem que ser inteiro sem sinal: " + valor;
                    }
                    try {
                        if (Long.parseLong(valor) > 1000000L) {
                            return "linha " + (i + 1)
                                    + ": peso acima de 1000000: " + valor;
                        }
                    } catch (NumberFormatException ex) {
                        return "linha " + (i + 1) + ": peso grande demais: " + valor;
                    }
                }
                linhasDados++;
            }
        }
        if (!temVersao) return "falta a linha versao,N";
        if (!temCabecalho) return "falta o cabecalho arquetipo,peso_base,...";
        if (linhasDados == 0) return "nenhum arquetipo na tabela";
        return null;
    }

    /** Valida, sobe a versao e grava. Devolve o texto gravado. */
    static String salvarPesos(Path arquivo, String texto) throws Exception {
        String erro = validarPesos(texto);
        if (erro != null) throw new IOException("pesos invalidos: " + erro);
        Matcher mt = Pattern.compile("versao,(\\d+)").matcher(texto);
        String gravado = texto;
        if (mt.find()) {
            long versao = Long.parseLong(mt.group(1));
            if (versao >= Integer.MAX_VALUE) {
                throw new IOException("pesos invalidos: versao grande demais");
            }
            gravado = mt.replaceFirst("versao," + (versao + 1));
        }
        if (arquivo.getParent() != null) Files.createDirectories(arquivo.getParent());
        Files.writeString(arquivo, gravado);
        return gravado;
    }

    // ---------- tema ----------
    // Mesma paleta da interface do Marduk: fundo escuro, texto claro,
    // acento dourado. Texto escuro nunca fica em fundo escuro.
    static final Color FUNDO = new Color(23, 27, 34);
    static final Color PAINEL = new Color(31, 36, 46);
    static final Color SUPERFICIE = new Color(38, 45, 56);
    static final Color BORDA = new Color(74, 84, 100);
    static final Color TEXTO = new Color(238, 242, 247);
    static final Color MUTED = new Color(184, 194, 207);
    static final Color ACENTO = new Color(224, 164, 88);
    static final Color ACENTO_TEXTO = new Color(34, 24, 10);
    static final Color IMAGEM_FUNDO = new Color(16, 20, 27);

    /** Tema Metal na paleta da interface: scrollbar, abas, divisor e
     * seta do combo herdam o escuro em vez do cinza claro padrao. */
    static class TemaMarduk extends DefaultMetalTheme {
        private static ColorUIResource cor(Color c) {
            return new ColorUIResource(c);
        }
        @Override public String getName() { return "Marduk"; }
        @Override protected ColorUIResource getPrimary1() { return cor(ACENTO); }
        @Override protected ColorUIResource getPrimary2() { return cor(BORDA); }
        @Override protected ColorUIResource getPrimary3() { return cor(SUPERFICIE); }
        @Override protected ColorUIResource getSecondary1() { return cor(BORDA); }
        @Override protected ColorUIResource getSecondary2() { return cor(SUPERFICIE); }
        @Override protected ColorUIResource getSecondary3() { return cor(PAINEL); }
        @Override public ColorUIResource getFocusColor() { return cor(ACENTO); }
        @Override public ColorUIResource getDesktopColor() { return cor(FUNDO); }
        @Override public ColorUIResource getControl() { return cor(PAINEL); }
        @Override public ColorUIResource getControlShadow() { return cor(BORDA); }
        @Override public ColorUIResource getControlDarkShadow() { return cor(FUNDO); }
        @Override public ColorUIResource getControlHighlight() { return cor(SUPERFICIE); }
        @Override public ColorUIResource getControlInfo() { return cor(TEXTO); }
        @Override public ColorUIResource getControlTextColor() { return cor(TEXTO); }
        @Override public ColorUIResource getPrimaryControl() { return cor(SUPERFICIE); }
        @Override public ColorUIResource getPrimaryControlShadow() { return cor(BORDA); }
        @Override public ColorUIResource getPrimaryControlDarkShadow() { return cor(FUNDO); }
        @Override public ColorUIResource getPrimaryControlHighlight() { return cor(BORDA); }
        @Override public ColorUIResource getPrimaryControlInfo() { return cor(TEXTO); }
        @Override public ColorUIResource getUserTextColor() { return cor(TEXTO); }
        @Override public ColorUIResource getSystemTextColor() { return cor(MUTED); }
        @Override public ColorUIResource getInactiveSystemTextColor() { return cor(MUTED); }
        @Override public ColorUIResource getInactiveControlTextColor() { return cor(MUTED); }
        @Override public ColorUIResource getWindowTitleBackground() { return cor(PAINEL); }
        @Override public ColorUIResource getWindowTitleForeground() { return cor(TEXTO); }
        @Override public ColorUIResource getWindowTitleInactiveBackground() { return cor(FUNDO); }
        @Override public ColorUIResource getMenuBackground() { return cor(PAINEL); }
        @Override public ColorUIResource getMenuForeground() { return cor(TEXTO); }
        @Override public ColorUIResource getMenuSelectedBackground() { return cor(ACENTO); }
        @Override public ColorUIResource getMenuSelectedForeground() { return cor(ACENTO_TEXTO); }
        @Override public ColorUIResource getMenuDisabledForeground() { return cor(MUTED); }
        @Override public ColorUIResource getSeparatorBackground() { return cor(BORDA); }
        @Override public ColorUIResource getSeparatorForeground() { return cor(BORDA); }
    }

    static void aplicarTema() {
        try {
            MetalLookAndFeel.setCurrentTheme(new TemaMarduk());
            UIManager.setLookAndFeel(
                    "javax.swing.plaf.metal.MetalLookAndFeel");
        } catch (Exception ignorado) {
            // O padrao da plataforma continua utilizavel.
        }
        Font base = new Font(Font.SANS_SERIF, Font.PLAIN, 13);
        Font negrito = base.deriveFont(Font.BOLD);
        Object[][] pares = {
                {"Panel.background", FUNDO}, {"Panel.foreground", TEXTO},
                {"Label.background", FUNDO}, {"Label.foreground", TEXTO},
                {"Label.font", base},
                {"Button.background", SUPERFICIE},
                {"Button.foreground", TEXTO}, {"Button.font", base},
                {"Button.focus", ACENTO},
                {"TextField.background", IMAGEM_FUNDO},
                {"TextField.foreground", TEXTO},
                {"TextField.caretForeground", TEXTO},
                {"TextField.font", base},
                {"TextArea.background", IMAGEM_FUNDO},
                {"TextArea.foreground", TEXTO},
                {"TextArea.caretForeground", TEXTO},
                {"ComboBox.background", SUPERFICIE},
                {"ComboBox.foreground", TEXTO}, {"ComboBox.font", base},
                {"CheckBox.background", FUNDO},
                {"CheckBox.foreground", TEXTO}, {"CheckBox.font", base},
                {"TabbedPane.background", FUNDO},
                {"TabbedPane.foreground", TEXTO},
                {"TabbedPane.selected", SUPERFICIE},
                {"TabbedPane.font", negrito},
                {"TitledBorder.titleColor", ACENTO},
                {"TitledBorder.font", negrito},
                {"ToolTip.background", SUPERFICIE},
                {"ToolTip.foreground", TEXTO}, {"ToolTip.font", base},
                {"ProgressBar.background", SUPERFICIE},
                {"ProgressBar.foreground", ACENTO},
                {"Slider.background", FUNDO},
                {"Slider.foreground", ACENTO},
                {"ScrollPane.background", FUNDO},
                {"Viewport.background", FUNDO},
                {"OptionPane.background", PAINEL},
                {"OptionPane.messageForeground", TEXTO},
                {"FileChooser.background", PAINEL},
                {"ScrollBar.background", PAINEL},
                {"ScrollBar.foreground", BORDA},
                {"ScrollBar.thumb", SUPERFICIE},
                {"ScrollBar.thumbHighlight", BORDA},
                {"ScrollBar.thumbDarkShadow", FUNDO},
                {"ScrollBar.track", FUNDO},
                {"ScrollBar.trackHighlight", PAINEL},
                {"TabbedPane.tabAreaBackground", FUNDO},
                {"TabbedPane.contentAreaColor", FUNDO},
                {"TabbedPane.selectedForeground", ACENTO},
                {"TabbedPane.light", BORDA},
                {"TabbedPane.highlight", BORDA},
                {"TabbedPane.shadow", FUNDO},
                {"TabbedPane.darkShadow", FUNDO},
                {"ComboBox.buttonBackground", BORDA},
                {"ComboBox.buttonHighlight", BORDA},
                {"ComboBox.buttonShadow", BORDA},
                {"ComboBox.buttonDarkShadow", FUNDO},
                {"ComboBox.selectionBackground", ACENTO},
                {"ComboBox.selectionForeground", ACENTO_TEXTO},
                {"CheckBox.disabledText", MUTED},
                {"Button.disabledText", MUTED},
                {"TextField.inactiveForeground", MUTED},
                {"SplitPane.background", FUNDO},
                {"SplitPane.highlight", BORDA},
                {"SplitPane.shadow", FUNDO},
                {"SplitPane.darkShadow", FUNDO},
        };
        for (Object[] par : pares) UIManager.put(par[0], par[1]);
        UIManager.put("Button.gradient", null);
        UIManager.put("CheckBox.gradient", null);
        UIManager.put("TabbedPane.gradient", null);
        UIManager.put("ScrollBar.gradient", java.util.Arrays.asList(
                0.3f, 0.3f, SUPERFICIE, SUPERFICIE, SUPERFICIE));
    }

    static JButton botao(String texto, String dica, int mnemonic) {
        JButton b = new JButton(texto);
        b.setToolTipText(dica);
        b.setMnemonic(mnemonic);
        b.getAccessibleContext().setAccessibleName(texto);
        b.getAccessibleContext().setAccessibleDescription(dica);
        b.setMinimumSize(new Dimension(96, 34));
        b.setMargin(new Insets(5, 12, 5, 12));
        b.setBorder(new CompoundBorder(
                new LineBorder(BORDA), new EmptyBorder(4, 10, 4, 10)));
        return b;
    }

    static JButton botaoPrimario(String texto, String dica, int mnemonic) {
        JButton b = botao(texto, dica, mnemonic);
        b.setBackground(ACENTO);
        b.setForeground(ACENTO_TEXTO);
        b.setFont(b.getFont().deriveFont(Font.BOLD, 14f));
        b.setBorder(new CompoundBorder(
                new LineBorder(ACENTO.darker()), new EmptyBorder(5, 12, 5, 12)));
        return b;
    }

    /** Painel de imagem que escala sem deformar e explica o vazio. */
    static class PainelImagem extends JPanel {
        private static final long serialVersionUID = 1L;
        transient BufferedImage imagem;
        final String tituloVazio;
        final String dicaVazia;

        PainelImagem(String tituloVazio, String dicaVazia, String nomeAcessivel) {
            this.tituloVazio = tituloVazio;
            this.dicaVazia = dicaVazia;
            setBackground(IMAGEM_FUNDO);
            setBorder(new LineBorder(BORDA));
            setPreferredSize(new Dimension(720, 560));
            setMinimumSize(new Dimension(300, 240));
            getAccessibleContext().setAccessibleName(nomeAcessivel);
            getAccessibleContext().setAccessibleDescription(
                    tituloVazio + ". " + dicaVazia);
        }

        void mostrar(BufferedImage img) {
            imagem = img;
            repaint();
        }

        @Override protected void paintComponent(Graphics g) {
            super.paintComponent(g);
            Graphics2D g2 = (Graphics2D) g;
            g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING,
                    RenderingHints.VALUE_ANTIALIAS_ON);
            if (imagem == null) {
                int larguraMax = Math.max(120, Math.min(520, getWidth() - 64));
                Font titulo = getFont().deriveFont(Font.BOLD, 16f);
                Font dica = getFont().deriveFont(13f);
                java.util.List<String> linhasTitulo =
                        quebrar(tituloVazio, g2.getFontMetrics(titulo), larguraMax);
                java.util.List<String> linhasDica =
                        quebrar(dicaVazia, g2.getFontMetrics(dica), larguraMax);
                int alturaTotal = linhasTitulo.size() * 24 + 8
                        + linhasDica.size() * 19;
                int y = Math.max(32, (getHeight() - alturaTotal) / 2 + 16);
                g2.setFont(titulo);
                g2.setColor(TEXTO);
                for (String linha : linhasTitulo) {
                    int w = g2.getFontMetrics().stringWidth(linha);
                    g2.drawString(linha, (getWidth() - w) / 2, y);
                    y += 24;
                }
                y += 8;
                g2.setFont(dica);
                g2.setColor(MUTED);
                for (String linha : linhasDica) {
                    int w = g2.getFontMetrics().stringWidth(linha);
                    g2.drawString(linha, (getWidth() - w) / 2, y);
                    y += 19;
                }
                return;
            }
            g2.setColor(new Color(imagem.getRGB(0, 0)));
            g2.fillRect(0, 0, getWidth(), getHeight());
            g2.setRenderingHint(RenderingHints.KEY_INTERPOLATION,
                    RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            double escala = Math.min((double) getWidth() / imagem.getWidth(),
                    (double) getHeight() / imagem.getHeight());
            int w = Math.max(1, (int) (imagem.getWidth() * escala));
            int h = Math.max(1, (int) (imagem.getHeight() * escala));
            g2.drawImage(imagem, (getWidth() - w) / 2, (getHeight() - h) / 2,
                    w, h, null);
        }

        static java.util.List<String> quebrar(String texto, FontMetrics fm,
                                              int larguraMax) {
            java.util.List<String> linhas = new ArrayList<>();
            StringBuilder atual = new StringBuilder();
            for (String palavra : texto.split(" ")) {
                String candidata = atual.length() == 0
                        ? palavra : atual + " " + palavra;
                if (fm.stringWidth(candidata) > larguraMax && atual.length() > 0) {
                    linhas.add(atual.toString());
                    atual = new StringBuilder(palavra);
                } else {
                    atual = new StringBuilder(candidata);
                }
            }
            if (atual.length() > 0) linhas.add(atual.toString());
            return linhas;
        }
    }

    /** FlowLayout que quebra linha e avisa a altura certa ao pai. */
    static class WrapLayout extends FlowLayout {
        private static final long serialVersionUID = 1L;

        WrapLayout(int alinhamento, int hgap, int vgap) {
            super(alinhamento, hgap, vgap);
        }

        @Override public Dimension preferredLayoutSize(Container pai) {
            return tamanho(pai, true);
        }

        @Override public Dimension minimumLayoutSize(Container pai) {
            Dimension minimo = tamanho(pai, false);
            minimo.width -= getHgap() + 1;
            return minimo;
        }

        private Dimension tamanho(Container pai, boolean preferido) {
            synchronized (pai.getTreeLock()) {
                int larguraMax = pai.getWidth();
                if (larguraMax == 0) larguraMax = Integer.MAX_VALUE;
                Insets insets = pai.getInsets();
                int larguraUtil = larguraMax - insets.left - insets.right
                        - getHgap() * 2;
                Dimension dimensao = new Dimension(0, 0);
                int linhaLargura = 0, linhaAltura = 0;
                for (Component c : pai.getComponents()) {
                    if (!c.isVisible()) continue;
                    Dimension d = preferido ? c.getPreferredSize()
                            : c.getMinimumSize();
                    if (linhaLargura + d.width > larguraUtil
                            && linhaLargura > 0) {
                        dimensao.width = Math.max(dimensao.width, linhaLargura);
                        dimensao.height += linhaAltura + getVgap();
                        linhaLargura = 0;
                        linhaAltura = 0;
                    }
                    linhaLargura += d.width + getHgap();
                    linhaAltura = Math.max(linhaAltura, d.height);
                }
                dimensao.width = Math.max(dimensao.width, linhaLargura);
                dimensao.height += linhaAltura;
                dimensao.width += insets.left + insets.right + getHgap() * 2;
                dimensao.height += insets.top + insets.bottom + getVgap() * 2;
                return dimensao;
            }
        }
    }

    // ---------- janela standalone ----------
    static class Janela {
        final Path obj;
        final Path mtl;
        final Path pesosArquivo = Paths.get("dados/pesos.csv");
        final PainelImagem painel = new PainelImagem(
                "Sem preview ainda",
                "Confira o cidade.obj e o cidade.mtl e clique em Atualizar.",
                "Preview isometrico");
        final JTextArea pesos = new JTextArea();
        final JLabel status = new JLabel(" ");
        final JSlider sliderAngulo = new JSlider(-180, 180, 0);
        final JSlider sliderZoom = new JSlider(40, 320, 100);
        final JLabel valorAngulo = new JLabel("0 graus");
        final JLabel valorZoom = new JLabel("100%");
        final JCheckBox costas = new JCheckBox("Costas");
        JFrame frame;
        javax.swing.Timer espera;

        Janela(Path obj, Path mtl) {
            this.obj = obj;
            this.mtl = mtl;
        }

        JPanel montarPainel() {
            JPanel raiz = new JPanel(new BorderLayout(0, 0));
            raiz.setBackground(FUNDO);

            JPanel topo = new JPanel(new BorderLayout(12, 0));
            topo.setBackground(PAINEL);
            topo.setBorder(new EmptyBorder(10, 14, 10, 14));
            JLabel titulo = new JLabel("Marduk: preview e pesos");
            titulo.setFont(titulo.getFont().deriveFont(Font.BOLD, 18f));
            titulo.setForeground(TEXTO);
            JLabel subtitulo = new JLabel(obj + " e " + mtl);
            subtitulo.setForeground(MUTED);
            JPanel titulos = new JPanel(new GridLayout(2, 1, 0, 2));
            titulos.setOpaque(false);
            titulos.add(titulo);
            titulos.add(subtitulo);
            topo.add(titulos, BorderLayout.WEST);
            JButton atualizar = botaoPrimario("Atualizar",
                    "Recarrega o OBJ e o MTL e renderiza de novo (Alt+A)",
                    java.awt.event.KeyEvent.VK_A);
            atualizar.addActionListener(e -> recarregar());
            topo.add(atualizar, BorderLayout.EAST);
            raiz.add(topo, BorderLayout.NORTH);

            JPanel ferramentas = new JPanel(new WrapLayout(FlowLayout.LEFT, 10, 4));
            ferramentas.setBackground(FUNDO);
            JLabel rotuloAngulo = new JLabel("Angulo");
            rotuloAngulo.setLabelFor(sliderAngulo);
            rotuloAngulo.setDisplayedMnemonic(java.awt.event.KeyEvent.VK_N);
            sliderAngulo.setToolTipText("Azimute da camera isometrico");
            sliderAngulo.getAccessibleContext().setAccessibleName("Angulo");
            sliderAngulo.setPreferredSize(new Dimension(180, 30));
            JLabel rotuloZoom = new JLabel("Zoom");
            rotuloZoom.setLabelFor(sliderZoom);
            rotuloZoom.setDisplayedMnemonic(java.awt.event.KeyEvent.VK_Z);
            sliderZoom.setToolTipText("Zoom do preview, 40% a 320%");
            sliderZoom.getAccessibleContext().setAccessibleName("Zoom");
            sliderZoom.setPreferredSize(new Dimension(150, 30));
            costas.setToolTipText(
                    "Pinta de magenta face com normal virada para longe da camera");
            costas.setMnemonic(java.awt.event.KeyEvent.VK_C);
            valorAngulo.setForeground(MUTED);
            valorZoom.setForeground(MUTED);
            ferramentas.add(rotuloAngulo);
            ferramentas.add(sliderAngulo);
            ferramentas.add(valorAngulo);
            ferramentas.add(rotuloZoom);
            ferramentas.add(sliderZoom);
            ferramentas.add(valorZoom);
            ferramentas.add(costas);
            sliderAngulo.addChangeListener(e -> {
                valorAngulo.setText(sliderAngulo.getValue() + " graus");
                agendarRender();
            });
            sliderZoom.addChangeListener(e -> {
                valorZoom.setText(sliderZoom.getValue() + "%");
                agendarRender();
            });
            costas.addActionListener(e -> agendarRender());

            JPanel esquerda = new JPanel(new BorderLayout());
            esquerda.setBackground(FUNDO);
            esquerda.add(ferramentas, BorderLayout.NORTH);
            esquerda.add(painel, BorderLayout.CENTER);

            JPanel direita = new JPanel(new BorderLayout(0, 8));
            direita.setBackground(FUNDO);
            direita.setBorder(new EmptyBorder(8, 8, 8, 8));
            direita.setMinimumSize(new Dimension(300, 240));
            JLabel rotuloPesos = new JLabel("Pesos: " + pesosArquivo);
            rotuloPesos.setFont(rotuloPesos.getFont().deriveFont(Font.BOLD));
            rotuloPesos.setForeground(ACENTO);
            rotuloPesos.setLabelFor(pesos);
            pesos.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 13));
            pesos.setToolTipText("Tabela de pesos versionada do gerador");
            try {
                pesos.setText(Files.readString(pesosArquivo));
            } catch (Exception ex) {
                pesos.setText("versao,1\n"
                        + "arquetipo,peso_base,peso_centro,peso_margem,custo\n");
                status.setText("Pesos nao lidos de " + pesosArquivo
                        + ": " + ex.getMessage());
            }
            JPanel botoesPesos = new JPanel(new GridLayout(1, 2, 8, 0));
            botoesPesos.setOpaque(false);
            JButton recarregarPesos = botao("Recarregar pesos",
                    "Descarta a edicao e le o arquivo de novo",
                    java.awt.event.KeyEvent.VK_R);
            recarregarPesos.addActionListener(e -> {
                try {
                    pesos.setText(Files.readString(pesosArquivo));
                    status.setText("Pesos recarregados de " + pesosArquivo + ".");
                } catch (Exception ex) {
                    status.setText("Erro lendo pesos: " + ex.getMessage());
                }
            });
            JButton salvar = botaoPrimario("Salvar pesos",
                    "Valida a tabela, sobe a versao e grava (Alt+S)",
                    java.awt.event.KeyEvent.VK_S);
            salvar.addActionListener(e -> {
                try {
                    pesos.setText(salvarPesos(pesosArquivo, pesos.getText()));
                    status.setText("Pesos salvos em " + pesosArquivo
                            + " com versao subida. Gere de novo para aplicar.");
                } catch (Exception ex) {
                    status.setText(ex.getMessage());
                    JOptionPane.showMessageDialog(frame, ex.getMessage(),
                            "Pesos invalidos", JOptionPane.ERROR_MESSAGE);
                }
            });
            botoesPesos.add(recarregarPesos);
            botoesPesos.add(salvar);
            direita.add(rotuloPesos, BorderLayout.NORTH);
            direita.add(new JScrollPane(pesos), BorderLayout.CENTER);
            direita.add(botoesPesos, BorderLayout.SOUTH);

            JSplitPane divisao = new JSplitPane(
                    JSplitPane.HORIZONTAL_SPLIT, esquerda, direita);
            divisao.setResizeWeight(0.68);
            divisao.setContinuousLayout(true);
            divisao.setOneTouchExpandable(true);
            raiz.add(divisao, BorderLayout.CENTER);

            status.setForeground(MUTED);
            status.setBorder(new EmptyBorder(7, 14, 7, 14));
            status.getAccessibleContext().setAccessibleName("Status");
            JPanel rodape = new JPanel(new BorderLayout());
            rodape.setBackground(PAINEL);
            rodape.add(status, BorderLayout.CENTER);
            raiz.add(rodape, BorderLayout.SOUTH);
            return raiz;
        }

        void agendarRender() {
            if (espera == null) {
                espera = new javax.swing.Timer(110, e -> renderizar());
                espera.setRepeats(false);
            }
            espera.restart();
        }

        void aplicarControles() {
            angulo = sliderAngulo.getValue();
            zoom = sliderZoom.getValue() / 100.0;
            modoCostas = costas.isSelected();
        }

        void renderizar() {
            aplicarControles();
            new SwingWorker<BufferedImage, Void>() {
                @Override protected BufferedImage doInBackground() {
                    return render(1100, 825);
                }
                @Override protected void done() {
                    try {
                        painel.mostrar(get());
                    } catch (Exception ex) {
                        status.setText("Erro no preview: " + ex.getMessage());
                    }
                }
            }.execute();
        }

        void recarregar() {
            status.setText("Carregando " + obj + " ...");
            new SwingWorker<BufferedImage, Void>() {
                @Override protected BufferedImage doInBackground() throws Exception {
                    carregar(obj, mtl);
                    aplicarControles();
                    return render(1100, 825);
                }
                @Override protected void done() {
                    try {
                        painel.mostrar(get());
                        status.setText(tris.size() + " triangulos, centro "
                                + Math.round(centroX) + "," + Math.round(centroZ)
                                + ", extensao " + Math.round(extensaoX) + "x"
                                + Math.round(extensaoZ) + " m.");
                    } catch (Exception ex) {
                        Throwable causa = ex.getCause() != null ? ex.getCause() : ex;
                        status.setText("Erro carregando preview: "
                                + causa.getMessage());
                    }
                }
            }.execute();
        }

        /** Screenshot headless da janela, com o preview ja renderizado. */
        BufferedImage renderizarJanela(int largura, int altura) throws Exception {
            carregar(obj, mtl);
            aplicarControles();
            painel.mostrar(render(1100, 825));
            status.setText(tris.size() + " triangulos, centro "
                    + Math.round(centroX) + "," + Math.round(centroZ) + ".");
            JPanel raiz = montarPainel();
            // montarPainel recria os controles visuais; o painel de imagem
            // e o mesmo objeto, entao a imagem entra no layout novo.
            raiz.setSize(largura, altura);
            raiz.addNotify();
            raiz.validate();
            raiz.doLayout();
            raiz.validate();
            raiz.doLayout();
            BufferedImage img = new BufferedImage(
                    largura, altura, BufferedImage.TYPE_INT_RGB);
            Graphics2D g = img.createGraphics();
            g.setColor(FUNDO);
            g.fillRect(0, 0, largura, altura);
            raiz.paintAll(g);
            g.dispose();
            return img;
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && (args[0].equals("--help") || args[0].equals("-h"))) {
            System.out.println("uso: PreviewEditor [cidade.obj cidade.mtl]");
            System.out.println("     PreviewEditor cidade.obj cidade.mtl --png iso.png"
                    + " [zoom] [--angulo graus] [--centro x z] [--altura y] [--costas]");
            System.out.println("     PreviewEditor cidade.obj cidade.mtl"
                    + " --janela-png janela.png [largura altura]");
            return;
        }
        Path obj = Paths.get(args.length > 0 ? args[0] : "saida/cidade.obj");
        Path mtl = Paths.get(args.length > 1 ? args[1] : "saida/cidade.mtl");
        if (args.length > 2 && args[2].equals("--png")) {
            carregar(obj, mtl);
            if (args.length > 4 && !args[4].startsWith("--")) {
                zoom = Double.parseDouble(args[4]);
            }
            for (int i = 4; i < args.length; i++) {
                if (args[i].equals("--angulo")) angulo = Double.parseDouble(args[++i]);
                else if (args[i].equals("--centro")) {
                    centroX = Double.parseDouble(args[++i]);
                    centroZ = Double.parseDouble(args[++i]);
                } else if (args[i].equals("--altura")) {
                    centroY = Double.parseDouble(args[++i]);
                } else if (args[i].equals("--costas")) {
                    modoCostas = true;
                }
            }
            ImageIO.write(render(1400, 1050), "png", new File(args[3]));
            System.out.println("preview " + args[3] + " triangulos=" + tris.size());
            return;
        }
        if (args.length > 3 && args[2].equals("--janela-png")) {
            aplicarTema();
            int largura = args.length > 5 ? Integer.parseInt(args[4]) : 1280;
            int altura = args.length > 5 ? Integer.parseInt(args[5]) : 820;
            BufferedImage img = new Janela(obj, mtl).renderizarJanela(largura, altura);
            Path saida = Paths.get(args[3]);
            if (saida.getParent() != null) Files.createDirectories(saida.getParent());
            ImageIO.write(img, "png", saida.toFile());
            System.out.println("janela preview " + saida + " "
                    + largura + "x" + altura + " triangulos=" + tris.size());
            // A EDT acorda ao tocar no contexto acessivel e segura o JVM.
            System.exit(0);
        }
        aplicarTema();
        SwingUtilities.invokeLater(() -> {
            Janela janela = new Janela(obj, mtl);
            JFrame f = new JFrame("Marduk: preview e pesos");
            janela.frame = f;
            f.setContentPane(janela.montarPainel());
            f.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
            f.setMinimumSize(new Dimension(920, 620));
            f.setSize(1280, 820);
            f.setLocationRelativeTo(null);
            f.setVisible(true);
            janela.recarregar();
        });
    }
}
