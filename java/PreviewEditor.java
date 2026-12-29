import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import javax.imageio.ImageIO;
import javax.swing.*;

/** Marduk: preview isometrico e editor de pesos em Java. Nao gera geometria. */
public class PreviewEditor {
    record Tri(int a,int b,int c,Color cor,double profundidade){}
    static java.util.List<double[]> vertices=new ArrayList<>();
    static java.util.List<Tri> tris=new ArrayList<>();

    static void carregar(Path obj, Path mtl) throws Exception {
        vertices.clear(); tris.clear();
        Map<String,Color> mats=new HashMap<>(); String atual=null;
        for(String l:Files.readAllLines(mtl)){
            String[] p=l.trim().split("\\s+");
            if(p.length==2&&p[0].equals("newmtl")) atual=p[1];
            if(p.length==4&&p[0].equals("Kd")&&atual!=null)
                mats.put(atual,new Color((float)Double.parseDouble(p[1]),
                    (float)Double.parseDouble(p[2]),(float)Double.parseDouble(p[3])));
        }
        Color cor=Color.GRAY;
        for(String l:Files.readAllLines(obj)){
            String[] p=l.trim().split("\\s+");
            if(p.length==4&&p[0].equals("v")) vertices.add(new double[]{
                Double.parseDouble(p[1]),Double.parseDouble(p[2]),Double.parseDouble(p[3])});
            else if(p.length==2&&p[0].equals("usemtl")) cor=mats.getOrDefault(p[1],Color.GRAY);
            else if(p.length==4&&p[0].equals("f")){
                int a=Integer.parseInt(p[1].split("/")[0])-1,b=Integer.parseInt(p[2].split("/")[0])-1,c=Integer.parseInt(p[3].split("/")[0])-1;
                double prof=0; for(int i:new int[]{a,b,c}) prof+=vertices.get(i)[0]+vertices.get(i)[2];
                tris.add(new Tri(a,b,c,cor,prof/3));
            }
        }
        tris.sort(Comparator.comparingDouble(Tri::profundidade));
        // Auto-centro pelo bbox: cidade em coordenadas do mundo Enki, com
        // centro a quilometros da origem, cai no meio da tela igual a local.
        if(!vertices.isEmpty()){
            double minx=1e18,maxx=-1e18,miny=1e18,maxy=-1e18,minz=1e18,maxz=-1e18;
            for(double[] v:vertices){
                minx=Math.min(minx,v[0]); maxx=Math.max(maxx,v[0]);
                miny=Math.min(miny,v[1]); maxy=Math.max(maxy,v[1]);
                minz=Math.min(minz,v[2]); maxz=Math.max(maxz,v[2]);
            }
            centroX=(minx+maxx)/2; centroZ=(minz+maxz)/2; centroY=miny;
            extensaoX=Math.max(1,maxx-minx); extensaoZ=Math.max(1,maxz-minz);
            extensaoY=Math.max(1,maxy-miny);
        }
    }
    static double zoom=1.0;
    // Auditoria visual: azimute em graus, centro do mundo, modo costas pinta
    // face com normal virada para longe da camera de magenta.
    static double angulo=0, centroX=0, centroZ=0, centroY=0;
    static double extensaoX=320, extensaoZ=320, extensaoY=40;
    static boolean modoCostas=false;
    static double[] girar(double[] v){
        double a=Math.toRadians(angulo), c=Math.cos(a), s=Math.sin(a);
        double x=v[0]-centroX, z=v[2]-centroZ;
        return new double[]{x*c-z*s, v[1]-centroY, x*s+z*c};
    }
    static BufferedImage render(int largura,int altura){
        BufferedImage img=new BufferedImage(largura,altura,BufferedImage.TYPE_INT_RGB);
        double[] zbuf=new double[largura*altura];
        java.util.Arrays.fill(zbuf,-1e18);
        Graphics2D g0=img.createGraphics();
        g0.setColor(new Color(135,205,245)); g0.fillRect(0,0,largura,altura); g0.dispose();
        // Escala pela extensao real projetada, nao por tamanho fixo: a
        // cidade inteira cabe na tela em coordenada local ou do mundo.
        double projLargura=(extensaoX+extensaoZ)*0.866+16;
        double projAltura=(extensaoX+extensaoZ)*0.5+extensaoY+16;
        double escala=Math.min(largura/projLargura,altura/projAltura)*zoom;
        for(Tri t:tris){
            double[][] pts=new double[3][3];
            double[] a=girar(vertices.get(t.a)),b=girar(vertices.get(t.b)),c=girar(vertices.get(t.c));
            double[][] vs={a,b,c};
            for(int k=0;k<3;k++){
                double[] v=vs[k];
                pts[k][0]=largura/2+(v[0]-v[2])*0.866*escala;
                pts[k][1]=altura*0.5+extensaoY*0.5*escala-((v[0]+v[2])*0.5+v[1]*1.0)*escala;
                pts[k][2]=-v[0]-v[2]+v[1];
            }
            double ux=b[0]-a[0],uy=b[1]-a[1],uz=b[2]-a[2];
            double vx=c[0]-a[0],vy=c[1]-a[1],vz=c[2]-a[2];
            double nx=uy*vz-uz*vy,ny=uz*vx-ux*vz,nz=ux*vy-uy*vx;
            double norma=Math.sqrt(nx*nx+ny*ny+nz*nz)+1e-9;
            // Luz com sinal: normal invertida escurece em vez de fingir certa.
            double luz=0.38+0.62*Math.max(0.0,(nx*0.4+ny*0.85+nz*0.3)/norma);
            // Rumo do observador neste azimute: gradiente da profundidade.
            double costas=(-nx+ny-nz)/norma;
            int rgb;
            if(modoCostas&&costas<0.02) rgb=new Color(255,0,200).getRGB();
            else rgb=new Color(Math.min(255,(int)(t.cor.getRed()*luz)),
                Math.min(255,(int)(t.cor.getGreen()*luz)),
                Math.min(255,(int)(t.cor.getBlue()*luz))).getRGB();
            int minx=Math.max(0,(int)Math.floor(Math.min(pts[0][0],Math.min(pts[1][0],pts[2][0]))));
            int maxx=Math.min(largura-1,(int)Math.ceil(Math.max(pts[0][0],Math.max(pts[1][0],pts[2][0]))));
            int miny=Math.max(0,(int)Math.floor(Math.min(pts[0][1],Math.min(pts[1][1],pts[2][1]))));
            int maxy=Math.min(altura-1,(int)Math.ceil(Math.max(pts[0][1],Math.max(pts[1][1],pts[2][1]))));
            double den=(pts[1][1]-pts[2][1])*(pts[0][0]-pts[2][0])+(pts[2][0]-pts[1][0])*(pts[0][1]-pts[2][1]);
            if(Math.abs(den)<1e-9) continue;
            for(int y=miny;y<=maxy;y++) for(int x=minx;x<=maxx;x++){
                double w0=((pts[1][1]-pts[2][1])*(x-pts[2][0])+(pts[2][0]-pts[1][0])*(y-pts[2][1]))/den;
                double w1=((pts[2][1]-pts[0][1])*(x-pts[2][0])+(pts[0][0]-pts[2][0])*(y-pts[2][1]))/den;
                double w2=1-w0-w1;
                if(w0<-0.001||w1<-0.001||w2<-0.001) continue;
                double z=w0*pts[0][2]+w1*pts[1][2]+w2*pts[2][2];
                int idx=y*largura+x;
                if(z>zbuf[idx]){zbuf[idx]=z;img.setRGB(x,y,rgb);}
            }
        }
        return img;
    }
    public static void main(String[] args) throws Exception {
        Path obj=Paths.get(args.length>0?args[0]:"saida/cidade.obj");
        Path mtl=Paths.get(args.length>1?args[1]:"saida/cidade.mtl");
        carregar(obj,mtl);
        if(args.length>2&&args[2].equals("--png")){
            if(args.length>4&&!args[4].startsWith("--")) zoom=Double.parseDouble(args[4]);
            for(int i=4;i<args.length;i++){
                if(args[i].equals("--angulo")) angulo=Double.parseDouble(args[++i]);
                else if(args[i].equals("--centro")){centroX=Double.parseDouble(args[++i]);centroZ=Double.parseDouble(args[++i]);}
                else if(args[i].equals("--altura")) centroY=Double.parseDouble(args[++i]);
                else if(args[i].equals("--costas")) modoCostas=true;
            }
            ImageIO.write(render(1400,1050),"png",new File(args[3]));
            System.out.println("preview "+args[3]+" triangulos="+tris.size());
            return;
        }
        SwingUtilities.invokeLater(()->{
            JFrame f=new JFrame("Estruturas: preview e pesos");
            JTextArea pesos=new JTextArea();
            try{pesos.setText(Files.readString(Paths.get("dados/pesos.csv")));}catch(Exception e){}
            JButton salvar=new JButton("Salvar pesos versionados");
            salvar.addActionListener(e->{
                try{
                    String txt=pesos.getText();
                    txt=txt.replaceFirst("versao,(\\d+)", "versao,"+
                        (Integer.parseInt(txt.replaceAll("(?s).*versao,(\\d+).*","$1"))+1));
                    Files.writeString(Paths.get("dados/pesos.csv"),txt); pesos.setText(txt);
                }catch(Exception ex){JOptionPane.showMessageDialog(f,ex.toString());}
            });
            JLabel imagem=new JLabel(new ImageIcon(render(900,675)));
            JPanel lado=new JPanel(new BorderLayout());
            lado.add(new JScrollPane(pesos),BorderLayout.CENTER); lado.add(salvar,BorderLayout.SOUTH);
            f.setLayout(new BorderLayout()); f.add(imagem,BorderLayout.CENTER); f.add(lado,BorderLayout.EAST);
            f.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE); f.pack(); f.setVisible(true);
        });
    }
}
