// Marduk Open Structures Generator: Rust gera grafo, gramatica, geometria
// e serializacao das estruturas do Project Enuma Elish.
// Fortran calcula raster. Java edita pesos e mostra preview. Sem Python.
// Auditoria visual 2026-12-29: enrolamento, orientacao para a rua, portao,
// ponte, ameia, faixa, canal, ruas e LOD corrigidos apos rasterizar a cidade
// inteira em quatro azimutes, zooms e modo costas. Ver AUDITORIA.md.
// Primitiva geometrica recebe dimensoes explicitas de proposito: agrupar
// em struct so para calar o clippy esconderia a forma de quem le.
#![allow(clippy::too_many_arguments)]
mod hardware;
use hardware::PerfilHardware;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

extern "C" {
    fn raster_custo(n: i32, altura: *const f64, celula: f64,
                    declive: *mut f64, curvatura: *mut f64, custo: *mut f64);
    fn raster_fundacao(n: i32, altura: *const f64, x: i32, z: i32, raio: i32,
                       cota: *mut f64, profundidade: *mut f64);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mat { Parede, Parede2, Tijolo, Azul, Ouro, Madeira, Pedra, Escuro, Telhado, Tecido, Folha, Areia, Grama, Agua, Rua }
const MATS: [(Mat,&str,[u8;3]);15] = [
    (Mat::Parede,"parede",[232,190,128]),(Mat::Parede2,"parede2",[214,158,96]),
    (Mat::Tijolo,"tijolo",[188,96,58]),(Mat::Azul,"azul_lapis",[28,84,210]),
    (Mat::Ouro,"ouro",[250,188,40]),(Mat::Madeira,"madeira",[122,76,42]),
    (Mat::Pedra,"pedra",[152,140,118]),(Mat::Escuro,"vao_escuro",[38,30,42]),
    (Mat::Telhado,"telhado",[166,84,48]),(Mat::Tecido,"tecido",[214,44,66]),
    (Mat::Folha,"folha",[42,168,74]),(Mat::Areia,"areia",[198,166,112]),
    (Mat::Grama,"grama",[76,152,68]),(Mat::Agua,"agua",[36,150,220]),
    (Mat::Rua,"rua",[166,130,90])];
// A ordem do enum e a ordem de MATS, e o discriminante e o indice
// do material na malha e no MTL. Teste no fim do arquivo trava as
// duas ordens juntas: reordenar um lado sem o outro quebra o teste,
// nao a cidade em silencio. Sem busca linear a cada triangulo.
fn mat_id(m: Mat) -> usize { m as usize }

// Estilo muda paleta do MTL e a gramatica do telhado de verdade: peso de
// telhado plano, duas aguas e quatro aguas, chance de faixa e de parede
// quente. Nome de material nao muda, a Ishtar continua mapeando por nome.
#[derive(Clone)]
struct Estilo {
    nome: &'static str,
    paleta: [[u8; 3]; 15],
    telhados: [u32; 3],
    faixa: f32,
    parede2: f32,
}
fn estilo_por_nome(nome: &str) -> Option<Estilo> {
    let base: [[u8; 3]; 15] = [
        [232,190,128],[214,158,96],[188,96,58],[28,84,210],[250,188,40],
        [122,76,42],[152,140,118],[38,30,42],[166,84,48],[214,44,66],
        [42,168,74],[198,166,112],[76,152,68],[36,150,220],[166,130,90]];
    match nome {
        "mesopotamico" => Some(Estilo { nome: "mesopotamico", paleta: base,
            telhados: [1, 1, 1], faixa: 0.62, parede2: 0.5 }),
        "vila" => Some(Estilo { nome: "vila", paleta: [
            [238,214,170],[205,150,105],[170,82,52],[64,110,160],[220,170,70],
            [110,72,40],[150,138,118],[40,32,30],[150,62,42],[190,70,70],
            [58,150,70],[205,178,128],[80,148,70],[50,140,205],[158,124,88]],
            telhados: [1, 6, 3], faixa: 0.25, parede2: 0.45 }),
        "deserto" => Some(Estilo { nome: "deserto", paleta: [
            [240,214,160],[222,178,116],[196,130,78],[36,120,170],[245,190,60],
            [130,92,54],[178,160,130],[52,40,34],[205,160,100],[200,90,50],
            [90,150,80],[210,184,132],[140,152,92],[40,160,210],[184,150,104]],
            telhados: [8, 1, 1], faixa: 0.35, parede2: 0.6 }),
        "costeiro" => Some(Estilo { nome: "costeiro", paleta: [
            [246,242,230],[226,214,190],[180,105,75],[20,95,200],[240,190,70],
            [105,75,50],[164,162,154],[34,42,54],[90,130,170],[40,150,190],
            [50,165,95],[210,192,150],[78,160,92],[30,165,225],[172,148,116]],
            telhados: [1, 3, 6], faixa: 0.8, parede2: 0.25 }),
        _ => None,
    }
}

#[derive(Default, Clone)]
struct Mesh {
    v: Vec<[f32;3]>,
    t: Vec<([u32;3],usize)>,
    instancias: BTreeMap<&'static str,u64>,
    // Grupos OBJ por assentamento: nome e indice da primeira face.
    grupos: Vec<(String,usize)>,
}
impl Mesh {
    fn vert(&mut self, p:[f32;3]) -> u32 { self.v.push(p); (self.v.len()-1) as u32 }
    fn tri(&mut self, a:u32,b:u32,c:u32,m:Mat) { self.t.push(([a,b,c],mat_id(m))); }
    // Enrolamento anti-horario visto de fora. A auditoria em modo costas
    // mostrou a versao anterior invertida em quase toda primitiva.
    fn quad(&mut self, a:[f32;3],b:[f32;3],c:[f32;3],d:[f32;3],m:Mat) {
        let (a,b,c,d)=(self.vert(a),self.vert(b),self.vert(c),self.vert(d));
        self.tri(a,c,b,m); self.tri(a,d,c,m);
    }
    fn poly(&mut self, pts:&[[f32;3]], m:Mat) {
        if pts.len()<3 { return; }
        let ids:Vec<u32>=pts.iter().map(|p|self.vert(*p)).collect();
        for i in 1..ids.len()-1 { self.tri(ids[0],ids[i+1],ids[i],m); }
    }
    fn conta(&mut self, nome:&'static str) { *self.instancias.entry(nome).or_default()+=1; }
    // Junta malha temporaria de um lote, sem grupo OBJ.
    fn juntar(&mut self, outra:&Mesh) {
        let base=self.v.len() as u32;
        self.v.extend_from_slice(&outra.v);
        // Reserva exata: lote a lote, o vetor de faces realocava e
        // copiava a malha inteira a cada crescimento.
        self.t.reserve(outra.t.len());
        for (t,mat) in &outra.t {
            self.t.push(([t[0]+base,t[1]+base,t[2]+base],*mat));
        }
        for (nome,n) in &outra.instancias {
            *self.instancias.entry(nome).or_default()+=n;
        }
    }
    // Junta a malha de um assentamento na malha do mundo, com grupo OBJ.
    fn anexar(&mut self, outra:&Mesh, grupo:&str) {
        let base=self.v.len() as u32;
        self.grupos.push((grupo.to_string(),self.t.len()));
        self.v.extend_from_slice(&outra.v);
        self.t.reserve(outra.t.len());
        for (t,mat) in &outra.t {
            self.t.push(([t[0]+base,t[1]+base,t[2]+base],*mat));
        }
        for (nome,n) in &outra.instancias {
            *self.instancias.entry(nome).or_default()+=n;
        }
    }
}

// Transformacao local com rotacao de quartos de volta. Frente local e +z:
// rot 0 frente norte, 1 leste, 2 sul, 3 oeste. Porta nasce virada para a rua.
#[derive(Clone,Copy)]
struct Tr { x:f32, z:f32, y:f32, rot:u8 }
fn tr(x:f32,z:f32,y:f32)->Tr{Tr{x,z,y,rot:0}}
fn trr(x:f32,z:f32,y:f32,rot:u8)->Tr{Tr{x,z,y,rot:rot%4}}
impl Tr {
    fn p(&self,x:f32,y:f32,z:f32)->[f32;3]{
        let (rx,rz)=match self.rot%4 {0=>(x,z),1=>(z,-x),2=>(-x,-z),_=> (-z,x)};
        [self.x+rx,self.y+y,self.z+rz]
    }
    fn mover(&self,dx:f32,dy:f32,dz:f32)->Tr{
        let p=self.p(dx,dy,dz); Tr{x:p[0],z:p[2],y:p[1],rot:self.rot}
    }
    fn girar(&self,rot:u8)->Tr{Tr{rot:(self.rot+rot)%4,..*self}}
    fn frente(&self)->(f32,f32){match self.rot%4{0=>(0.0,1.0),1=>(1.0,0.0),2=>(0.0,-1.0),_=>(-1.0,0.0)}}
}

fn frustum(m:&mut Mesh,tr:Tr,w:f32,d:f32,y0:f32,y1:f32,recuo:f32,mat:Mat) {
    let (a,b)=(w/2.0,d/2.0); let (c,e)=((w/2.0-recuo).max(0.1),(d/2.0-recuo).max(0.1));
    let lo=[(-a,-b),(a,-b),(a,b),(-a,b)]; let hi=[(-c,-e),(c,-e),(c,e),(-c,e)];
    for i in 0..4 { let j=(i+1)%4;
        m.quad(tr.p(lo[i].0,y0,lo[i].1),tr.p(lo[j].0,y0,lo[j].1),
               tr.p(hi[j].0,y1,hi[j].1),tr.p(hi[i].0,y1,hi[i].1),mat); }
    m.quad(tr.p(hi[0].0,y1,hi[0].1),tr.p(hi[1].0,y1,hi[1].1),
           tr.p(hi[2].0,y1,hi[2].1),tr.p(hi[3].0,y1,hi[3].1),mat);
}
// Faixa decorativa como anel de verdade: lado, topo e fundo entre a parede
// interna e a face externa. Nada coplanar com terraco ou parede.
fn faixa(m:&mut Mesh,tr:Tr,w:f32,d:f32,y0:f32,y1:f32,mat:Mat) {
    let (a,b)=((w/2.0),(d/2.0)); let (c,e)=(a-0.34,b-0.34);
    let ext=[(-a,-b),(a,-b),(a,b),(-a,b)]; let int=[(-c,-e),(c,-e),(c,e),(-c,e)];
    for i in 0..4 { let j=(i+1)%4;
        m.quad(tr.p(ext[i].0,y0,ext[i].1),tr.p(ext[j].0,y0,ext[j].1),
               tr.p(ext[j].0,y1,ext[j].1),tr.p(ext[i].0,y1,ext[i].1),mat);
        m.quad(tr.p(ext[i].0,y1,ext[i].1),tr.p(ext[j].0,y1,ext[j].1),
               tr.p(int[j].0,y1,int[j].1),tr.p(int[i].0,y1,int[i].1),mat);
        m.quad(tr.p(int[i].0,y0,int[i].1),tr.p(int[j].0,y0,int[j].1),
               tr.p(ext[j].0,y0,ext[j].1),tr.p(ext[i].0,y0,ext[i].1),mat); }
}
// Beiral: fundo do telhado entre a borda e a parede, normal para baixo.
fn beiral(m:&mut Mesh,tr:Tr,w:f32,d:f32,wi:f32,di:f32,y:f32,mat:Mat) {
    let (a,b)=(w/2.0,d/2.0); let (c,e)=(wi/2.0,di/2.0);
    let ext=[(-a,-b),(a,-b),(a,b),(-a,b)]; let int=[(-c,-e),(c,-e),(c,e),(-c,e)];
    for i in 0..4 { let j=(i+1)%4;
        m.quad(tr.p(int[i].0,y,int[i].1),tr.p(int[j].0,y,int[j].1),
               tr.p(ext[j].0,y,ext[j].1),tr.p(ext[i].0,y,ext[i].1),mat); }
}
fn prisma_telhado(m:&mut Mesh,tr:Tr,w:f32,d:f32,y:f32,h:f32,mat:Mat) {
    let (a,b)=(w/2.0,d/2.0);
    m.quad(tr.p(-a,y,-b),tr.p(a,y,-b),tr.p(a,y+h,0.0),tr.p(-a,y+h,0.0),mat);
    m.quad(tr.p(a,y,b),tr.p(-a,y,b),tr.p(-a,y+h,0.0),tr.p(a,y+h,0.0),mat);
    // Empena recuada para dentro do beiral, na linha da parede.
    let g=a-0.62;
    m.poly(&[tr.p(-g,y,-b+0.35),tr.p(-g,y+h*0.92,0.0),tr.p(-g,y,b-0.35)],Mat::Parede);
    m.poly(&[tr.p(g,y,b-0.35),tr.p(g,y+h*0.92,0.0),tr.p(g,y,-b+0.35)],Mat::Parede);
    beiral(m,tr,w,d,w-1.1,d-0.7,y,Mat::Madeira);
}
fn telhado_quatro_aguas(m:&mut Mesh,tr:Tr,w:f32,d:f32,y:f32,h:f32,mat:Mat) {
    let (a,b)=(w/2.0,d/2.0); let r=(w*0.22).min(a*0.8);
    m.quad(tr.p(-a,y,-b),tr.p(a,y,-b),tr.p(r,y+h,0.0),tr.p(-r,y+h,0.0),mat);
    m.quad(tr.p(a,y,b),tr.p(-a,y,b),tr.p(-r,y+h,0.0),tr.p(r,y+h,0.0),mat);
    m.poly(&[tr.p(-a,y,b),tr.p(-a,y,-b),tr.p(-r,y+h,0.0)],mat);
    m.poly(&[tr.p(a,y,-b),tr.p(a,y,b),tr.p(r,y+h,0.0)],mat);
    beiral(m,tr,w,d,w-1.1,d-0.7,y,Mat::Madeira);
}
fn cilindro(m:&mut Mesh,tr:Tr,cx:f32,cz:f32,r0:f32,r1:f32,y0:f32,y1:f32,seg:usize,mat:Mat,tampa:bool) {
    for i in 0..seg {
        let a0=i as f32/seg as f32*std::f32::consts::TAU;
        let a1=(i+1) as f32/seg as f32*std::f32::consts::TAU;
        m.quad(tr.p(cx+r0*a0.cos(),y0,cz+r0*a0.sin()),tr.p(cx+r0*a1.cos(),y0,cz+r0*a1.sin()),
               tr.p(cx+r1*a1.cos(),y1,cz+r1*a1.sin()),tr.p(cx+r1*a0.cos(),y1,cz+r1*a0.sin()),mat);
    }
    if tampa {
        let c=m.vert(tr.p(cx,y1,cz));
        for i in 0..seg { let a0=i as f32/seg as f32*std::f32::consts::TAU;
            let a1=(i+1) as f32/seg as f32*std::f32::consts::TAU;
            let p=m.vert(tr.p(cx+r1*a0.cos(),y1,cz+r1*a0.sin()));
            let q=m.vert(tr.p(cx+r1*a1.cos(),y1,cz+r1*a1.sin())); m.tri(c,q,p,mat); }
    }
}
fn cone(m:&mut Mesh,tr:Tr,cx:f32,cz:f32,r:f32,y0:f32,y1:f32,seg:usize,mat:Mat) {
    cilindro(m,tr,cx,cz,r,0.02,y0,y1,seg,mat,false);
    // Fundo do beiral do cone, disco virado para baixo.
    let c=m.vert(tr.p(cx,y0,cz));
    for i in 0..seg { let a0=i as f32/seg as f32*std::f32::consts::TAU;
        let a1=(i+1) as f32/seg as f32*std::f32::consts::TAU;
        let p=m.vert(tr.p(cx+r*a0.cos(),y0,cz+r*a0.sin()));
        let q=m.vert(tr.p(cx+r*a1.cos(),y0,cz+r*a1.sin())); m.tri(c,p,q,mat); }
}
fn cupula(m:&mut Mesh,tr:Tr,cx:f32,cz:f32,r:f32,y:f32,seg:usize,aneis:usize,mat:Mat) {
    for j in 0..aneis {
        let t0=j as f32/aneis as f32*std::f32::consts::FRAC_PI_2;
        let t1=(j+1) as f32/aneis as f32*std::f32::consts::FRAC_PI_2;
        cilindro(m,tr,cx,cz,r*t0.cos(),(r*t1.cos()).max(0.02),
                 y+r*t0.sin(),y+r*t1.sin(),seg,mat,j+1==aneis);
    }
    m.conta("cupula");
}
fn coluna(m:&mut Mesh,tr:Tr,cx:f32,cz:f32,h:f32,r:f32,lod:u8,capitel:bool) {
    frustum(m,tr.mover(cx,0.0,cz),r*3.0,r*3.0,0.0,r*0.8,r*0.3,Mat::Pedra);
    let topo=if capitel{h-r*1.1}else{h};
    cilindro(m,tr,cx,cz,r,r*0.82,r*0.8,topo,if lod==0{10}else{6},Mat::Parede,!capitel);
    if capitel { frustum(m,tr.mover(cx,0.0,cz),r*2.6,r*2.6,h-r*1.1,h,-r*0.25,Mat::Pedra); }
    // Instancia logica, nao so geometria do LOD: coluna quebrada de
    // ruina conta como coluna, sem fingir capitel que ela nao tem.
    m.conta("coluna");
    if capitel { m.conta("coluna_com_capitel"); }
}
// Vao em arco encostado na parede inclinada: z da base e z do topo seguem o
// recuo da parede, sem flutuar nem afundar.
fn arco_vao(m:&mut Mesh,tr:Tr,cx:f32,z0:f32,z1:f32,w:f32,h:f32,mat:Mat) {
    let z=|y:f32| z0+(z1-z0)*(y/h);
    let mut pts=vec![tr.p(cx-w/2.0,0.0,z(0.0)),tr.p(cx+w/2.0,0.0,z(0.0)),
                     tr.p(cx+w/2.0,h-w/2.0,z(h-w/2.0))];
    for i in 1..6 { let a=i as f32/6.0*std::f32::consts::PI;
        let y=h-w/2.0+(w/2.0)*a.sin();
        pts.push(tr.p(cx+(w/2.0)*a.cos(),y,z(y))); }
    pts.push(tr.p(cx-w/2.0,h-w/2.0,z(h-w/2.0)));
    pts.reverse();
    m.poly(&pts,mat);
    m.conta("vao_em_arco");
}
fn janela(m:&mut Mesh,tr:Tr,cx:f32,y:f32,z0:f32,z1:f32,w:f32,h:f32) {
    arco_vao(m,tr.mover(0.0,y,0.0),cx,z0,z1,w,h,Mat::Escuro);
}
// Ameias distribuidas por igual, recuadas da borda, com vao opcional no meio
// de cada lado para escada ou portao. LOD1 vira parapeito continuo, sem pop.
fn ameias(m:&mut Mesh,tr:Tr,w:f32,d:f32,y:f32,mat:Mat,lod:u8,vao:f32) {
    let nx=((w/1.65).round() as i32).max(1); let nz=((d/1.65).round() as i32).max(1);
    if lod>0 {
        for (cx,cz,ww,dd) in [(0.0,-d/2.0+0.19,w,0.38),(0.0,d/2.0-0.19,w,0.38),
                              (-w/2.0+0.19,0.0,0.38,d),(w/2.0-0.19,0.0,0.38,d)] {
            frustum(m,tr.mover(cx,0.0,cz),ww,dd,y,y+0.38,0.04,mat);
        }
        // Parapeto continuo no LOD1, mas a contagem logica de ameias
        // e a mesma do LOD0: assentamento pequeno, que so gera LOD1,
        // nao pode sumir da contagem de instancias do manifesto.
        for i in 0..nx { let x=-w/2.0+(i as f32+0.5)*w/nx as f32;
            if x.abs()>=vao/2.0 { m.conta("ameia"); m.conta("ameia"); } }
        for i in 0..nz { let z=-d/2.0+(i as f32+0.5)*d/nz as f32;
            if z.abs()>=vao/2.0 { m.conta("ameia"); m.conta("ameia"); } }
        return;
    }
    for i in 0..nx { let x=-w/2.0+(i as f32+0.5)*w/nx as f32;
        if x.abs()<vao/2.0 { continue; }
        for z in [-d/2.0+0.19,d/2.0-0.19] {
            frustum(m,tr.mover(x,0.0,z),0.72,0.38,y,y+0.7,0.07,mat); m.conta("ameia"); } }
    for i in 0..nz { let z=-d/2.0+(i as f32+0.5)*d/nz as f32;
        if z.abs()<vao/2.0 { continue; }
        for x in [-w/2.0+0.19,w/2.0-0.19] {
            frustum(m,tr.mover(x,0.0,z),0.38,0.72,y,y+0.7,0.07,mat); m.conta("ameia"); } }
}
fn escada(m:&mut Mesh,tr:Tr,dir:u8,base:f32,topo_y:f32,topo_dist:f32,largura:f32,mat:Mat) {
    let degraus=((topo_y/0.34).ceil() as i32).clamp(4,54);
    for i in 0..degraus {
        let t0=i as f32/degraus as f32; let t1=(i+1) as f32/degraus as f32;
        let dist=base-(base-topo_dist)*t0; let dist1=base-(base-topo_dist)*t1;
        let y=topo_y*t1; let prof=(dist-dist1).abs()+0.08;
        let centro=(dist+dist1)/2.0;
        let (cx,cz,w,d)=match dir {
            0=>(0.0,centro,largura,prof),1=>(0.0,-centro,largura,prof),
            2=>(-centro,0.0,prof,largura),_=> (centro,0.0,prof,largura)};
        frustum(m,tr.mover(cx,0.0,cz),w,d,0.0,y,0.02,mat);
    }
    m.conta("escadaria");
}
fn abobada(m:&mut Mesh,tr:Tr,w:f32,d:f32,y:f32,mat:Mat,lod:u8) {
    let seg=if lod==0{12}else{7}; let r=d/2.0;
    for i in 0..seg { let a0=i as f32/seg as f32*std::f32::consts::PI;
        let a1=(i+1) as f32/seg as f32*std::f32::consts::PI;
        // Ordem trocada em relacao as outras primitivas: aqui o enrolamento
        // original ja apontava para fora, confirmado no modo costas.
        m.quad(tr.p(w/2.0,y+r*a0.sin(),r*a0.cos()),tr.p(-w/2.0,y+r*a0.sin(),r*a0.cos()),
               tr.p(-w/2.0,y+r*a1.sin(),r*a1.cos()),tr.p(w/2.0,y+r*a1.sin(),r*a1.cos()),mat); }
    for x in [-w/2.0,w/2.0] { let mut pts=Vec::new();
        for i in 0..=seg { let a=i as f32/seg as f32*std::f32::consts::PI;
            pts.push(tr.p(x,y+r*a.sin(),r*a.cos())); }
        if x<0.0 { pts.reverse(); }
        m.poly(&pts,Mat::Parede); }
    m.conta("abobada");
}
// Ponte com tabuleiro espesso, fascia, arco inferior, parapeito e encontros.
// Vao local ao longo de x; quem chama gira para atravessar o canal.
fn arco_ponte(m:&mut Mesh,tr:Tr,vao:f32,largura:f32,altura:f32,mat:Mat,lod:u8) {
    let seg=14;
    let ydeck=|t:f32| 0.15+altura*(1.0-(2.0*t-1.0).powi(2));
    for i in 0..seg { let t0=i as f32/seg as f32; let t1=(i+1) as f32/seg as f32;
        let x0=-vao/2.0+vao*t0; let x1=-vao/2.0+vao*t1;
        let (y0,y1)=(ydeck(t0),ydeck(t1));
        m.quad(tr.p(x0,y0,-largura/2.0),tr.p(x1,y1,-largura/2.0),
               tr.p(x1,y1,largura/2.0),tr.p(x0,y0,largura/2.0),mat);
        for lado in [-largura/2.0,largura/2.0] {
            let a0=std::f32::consts::PI*t0; let a1=std::f32::consts::PI*t1;
            let arco0=(altura+0.15)*0.78*a0.sin()-0.4;
            let arco1=(altura+0.15)*0.78*a1.sin()-0.4;
            // Fascia entre tabuleiro e arco, dos dois lados.
            if lado<0.0 {
                m.quad(tr.p(x0,arco0,lado),tr.p(x1,arco1,lado),
                       tr.p(x1,y1-0.12,lado),tr.p(x0,y0-0.12,lado),Mat::Pedra);
            } else {
                m.quad(tr.p(x1,arco1,lado),tr.p(x0,arco0,lado),
                       tr.p(x0,y0-0.12,lado),tr.p(x1,y1-0.12,lado),Mat::Pedra);
            }
            // Parapeito baixo seguindo o tabuleiro.
            if lado<0.0 {
                m.quad(tr.p(x0,y0,lado),tr.p(x1,y1,lado),
                       tr.p(x1,y1+0.55,lado),tr.p(x0,y0+0.55,lado),Mat::Tijolo);
            } else {
                m.quad(tr.p(x1,y1,lado),tr.p(x0,y0,lado),
                       tr.p(x0,y0+0.55,lado),tr.p(x1,y1+0.55,lado),Mat::Tijolo);
            }
        }
        // Intradorso do arco, normal para baixo.
        let a0=std::f32::consts::PI*t0; let a1=std::f32::consts::PI*t1;
        let arco0=(altura+0.15)*0.78*a0.sin()-0.4;
        let arco1=(altura+0.15)*0.78*a1.sin()-0.4;
        m.quad(tr.p(x1,arco1,-largura/2.0),tr.p(x0,arco0,-largura/2.0),
               tr.p(x0,arco0,largura/2.0),tr.p(x1,arco1,largura/2.0),Mat::Pedra);
    }
    for (x,t) in [(-vao/2.0,0.0f32),(vao/2.0,1.0f32)] {
        let y=ydeck(t);
        if t==0.0 {
            m.quad(tr.p(x,-0.4,-largura/2.0),tr.p(x,-0.4,largura/2.0),
                   tr.p(x,y,largura/2.0),tr.p(x,y,-largura/2.0),Mat::Pedra);
        } else {
            m.quad(tr.p(x,-0.4,largura/2.0),tr.p(x,-0.4,-largura/2.0),
                   tr.p(x,y,-largura/2.0),tr.p(x,y,largura/2.0),Mat::Pedra);
        }
    }
    for x in [-vao/2.0+1.2,vao/2.0-1.2] {
        frustum(m,tr.mover(x,0.0,0.0),2.6,largura+0.8,-1.6,0.35,0.3,Mat::Pedra);
    }
    // Estrutura calculada pelo vao livre entre encontros: altura de
    // viga perto de vao/18, duas longarinas sob o tabuleiro, travessas
    // a cada 3 m no maximo e guarda-corpo de 1,1 m com montante a
    // cada 2,5 m no maximo. LOD1 mantem viga e trilho, sem montante.
    let vao_livre=(vao-2.4).max(4.0);
    let altura_viga=(vao_livre/18.0).clamp(0.45,1.35);
    let largura_viga=(largura*0.09).clamp(0.34,0.72);
    for lado in [-largura/2.0+0.55,largura/2.0-0.55] {
        for i in 0..seg {
            let t0=i as f32/seg as f32; let t1=(i+1) as f32/seg as f32;
            let x0=-vao/2.0+vao*t0; let x1=-vao/2.0+vao*t1;
            let y0=ydeck(t0)-0.12; let y1=ydeck(t1)-0.12;
            m.quad(tr.p(x0,y0-altura_viga,lado-largura_viga/2.0),
                   tr.p(x1,y1-altura_viga,lado-largura_viga/2.0),
                   tr.p(x1,y1,lado-largura_viga/2.0),
                   tr.p(x0,y0,lado-largura_viga/2.0),Mat::Madeira);
            m.quad(tr.p(x1,y1-altura_viga,lado+largura_viga/2.0),
                   tr.p(x0,y0-altura_viga,lado+largura_viga/2.0),
                   tr.p(x0,y0,lado+largura_viga/2.0),
                   tr.p(x1,y1,lado+largura_viga/2.0),Mat::Madeira);
            m.quad(tr.p(x0,y0-altura_viga,lado+largura_viga/2.0),
                   tr.p(x1,y1-altura_viga,lado+largura_viga/2.0),
                   tr.p(x1,y1-altura_viga,lado-largura_viga/2.0),
                   tr.p(x0,y0-altura_viga,lado-largura_viga/2.0),Mat::Madeira);
        }
        m.conta("viga_longitudinal_ponte");
    }
    let travessas=((vao/3.0).ceil() as i32).clamp(4,24);
    for i in 0..=travessas {
        let t=i as f32/travessas as f32;
        let x=-vao/2.0+vao*t;
        frustum(m,tr.mover(x,0.0,0.0),0.34,largura-0.7,
                ydeck(t)-0.12-altura_viga*0.82,ydeck(t)-0.10,0.03,Mat::Madeira);
        m.conta("travessa_ponte");
    }
    let montantes=((vao/2.5).ceil() as i32).clamp(4,32);
    for lado in [-largura/2.0+0.18,largura/2.0-0.18] {
        for i in 0..seg {
            let t0=i as f32/seg as f32; let t1=(i+1) as f32/seg as f32;
            let x0=-vao/2.0+vao*t0; let x1=-vao/2.0+vao*t1;
            for altura_trilho in [0.58f32,1.08] {
                let y0=ydeck(t0)+altura_trilho; let y1=ydeck(t1)+altura_trilho;
                m.quad(tr.p(x0,y0-0.07,lado),tr.p(x1,y1-0.07,lado),
                       tr.p(x1,y1+0.07,lado),tr.p(x0,y0+0.07,lado),Mat::Madeira);
                m.quad(tr.p(x1,y1-0.07,lado+0.09),tr.p(x0,y0-0.07,lado+0.09),
                       tr.p(x0,y0+0.07,lado+0.09),tr.p(x1,y1+0.07,lado+0.09),Mat::Madeira);
            }
        }
        // Montante so vira geometria no LOD0, contagem logica vale
        // nos dois, igual a ameia.
        for i in 0..=montantes {
            if lod==0 {
                let t=i as f32/montantes as f32;
                let x=-vao/2.0+vao*t;
                frustum(m,tr.mover(x,0.0,lado),0.16,0.16,
                        ydeck(t),ydeck(t)+1.12,0.02,Mat::Madeira);
            }
            m.conta("montante_guarda_corpo");
        }
        m.conta("guarda_corpo_ponte");
    }
    m.conta("ponte_em_arco");
}


// Caixa orientada no plano, para viga, pilastra, montante e trilho de
// ponte de caminho sem depender da rotacao de quartos de volta da
// cidade. Centro, eixo longitudinal unitario, comprimento, largura e
// cotas absolutas de base e topo.
fn caixa_orientada(m:&mut Mesh,centro:(f32,f32),eixo:(f32,f32),
                   comprimento:f32,largura:f32,y0:f32,y1:f32,mat:Mat) {
    let (ux,uz)=eixo; let (px,pz)=(-uz,ux);
    let canto=|du:f32,dp:f32,y:f32| [
        centro.0+ux*du+px*dp,y,centro.1+uz*du+pz*dp];
    let (a,b)=(comprimento/2.0,largura/2.0);
    m.quad(canto(-a,-b,y1),canto(a,-b,y1),canto(a,b,y1),canto(-a,b,y1),mat);
    m.quad(canto(a,-b,y0),canto(-a,-b,y0),canto(-a,b,y0),canto(a,b,y0),mat);
    m.quad(canto(-a,-b,y0),canto(a,-b,y0),canto(a,-b,y1),canto(-a,-b,y1),mat);
    m.quad(canto(a,b,y0),canto(-a,b,y0),canto(-a,b,y1),canto(a,b,y1),mat);
    m.quad(canto(-a,b,y0),canto(-a,-b,y0),canto(-a,-b,y1),canto(-a,b,y1),mat);
    m.quad(canto(a,-b,y0),canto(a,b,y0),canto(a,b,y1),canto(a,-b,y1),mat);
}
#[derive(Clone, Copy)]
struct PonteEstrutural {
    vao_m:f32, largura_m:f32, altura_viga_m:f32,
    pilastras:usize, espacamento_pilastra_m:f32,
    largura_pilastra_m:f32, guarda_corpo_m:f32,
}
// Dimensionamento procedural declarado, nao norma de engenharia:
// vao entre encontros, largura do caminho mais margem de guarda,
// altura de viga vao/18 limitada, pilastra intermediaria para nenhum
// vao parcial passar de 18 m, largura da pilastra crescendo com o
// vao parcial e com a largura carregada, guarda-corpo humano 1,1 m.
fn dimensionar_ponte(vao_m:f32,largura_caminho_m:f32)->PonteEstrutural {
    let vao=vao_m.max(6.0);
    let largura=(largura_caminho_m+0.8).clamp(3.2,10.4);
    let intervalos=(vao/18.0).ceil().max(1.0) as usize;
    let parcial=vao/intervalos as f32;
    PonteEstrutural {
        vao_m:vao,largura_m:largura,
        altura_viga_m:(parcial/18.0).clamp(0.45,1.25),
        pilastras:intervalos-1,
        espacamento_pilastra_m:parcial,
        largura_pilastra_m:(0.9+parcial*0.045+largura*0.035).clamp(1.1,2.6),
        guarda_corpo_m:1.1,
    }
}
// Ponte reta de caminho sobre agua: tabuleiro com flecha leve,
// longarinas, travessas, encontros, pilastras com fundacao abaixo do
// leito amostrado e guarda-corpo dos dois lados. `leito` devolve a
// cota do terreno ou fundo em cada ponto da polilinha.
fn ponte_caminho(m:&mut Mesh,a:(f32,f32),b:(f32,f32),largura_caminho:f32,
                 cota_tabuleiro:f32,elaborada:bool,lod:u8,
                 leito:&dyn Fn(f32,f32)->f32)->PonteEstrutural {
    let dx=b.0-a.0; let dz=b.1-a.1;
    let vao=(dx*dx+dz*dz).sqrt().max(1.0);
    let eixo=(dx/vao,dz/vao); let perp=(-eixo.1,eixo.0);
    let dim=dimensionar_ponte(vao,largura_caminho);
    let flecha=(vao*0.018).clamp(0.25,1.15);
    let ponto=|t:f32,desloc:f32| (a.0+dx*t+perp.0*desloc,
                                  a.1+dz*t+perp.1*desloc);
    let cota=|t:f32| cota_tabuleiro+flecha*(1.0-(2.0*t-1.0).powi(2));
    let segmentos=if lod==0{((vao/4.0).ceil() as usize).clamp(6,36)}else{8};
    for i in 0..segmentos {
        let t0=i as f32/segmentos as f32; let t1=(i+1) as f32/segmentos as f32;
        let (y0,y1)=(cota(t0),cota(t1));
        let a0=ponto(t0,-dim.largura_m/2.0); let b0=ponto(t1,-dim.largura_m/2.0);
        let b1=ponto(t1,dim.largura_m/2.0); let a1=ponto(t0,dim.largura_m/2.0);
        m.quad([a0.0,y0,a0.1],[b0.0,y1,b0.1],[b1.0,y1,b1.1],[a1.0,y0,a1.1],
               if elaborada{Mat::Pedra}else{Mat::Madeira});
        for lado in [-dim.largura_m/2.0+0.42,dim.largura_m/2.0-0.42] {
            let centro=ponto((t0+t1)/2.0,lado);
            caixa_orientada(m,centro,eixo,vao/segmentos as f32+0.05,
                (dim.largura_m*0.085).clamp(0.32,0.68),
                (y0+y1)/2.0-0.18-dim.altura_viga_m,(y0+y1)/2.0-0.16,Mat::Madeira);
        }
        for lado in [-dim.largura_m/2.0+0.18,dim.largura_m/2.0-0.18] {
            for altura in [0.58f32,dim.guarda_corpo_m] {
                let centro=ponto((t0+t1)/2.0,lado);
                caixa_orientada(m,centro,eixo,vao/segmentos as f32+0.04,0.14,
                    (y0+y1)/2.0+altura-0.07,(y0+y1)/2.0+altura+0.07,Mat::Madeira);
            }
        }
    }
    m.conta("viga_longitudinal_ponte"); m.conta("viga_longitudinal_ponte");
    m.conta("guarda_corpo_ponte"); m.conta("guarda_corpo_ponte");
    let travessas_logicas=((vao/3.0).ceil() as usize).clamp(3,40);
    let travessas=if lod==0{travessas_logicas}else{4};
    for i in 0..=travessas {
        let t=i as f32/travessas as f32; let centro=ponto(t,0.0);
        caixa_orientada(m,centro,perp,dim.largura_m-0.55,0.32,
            cota(t)-0.16-dim.altura_viga_m*0.82,cota(t)-0.14,Mat::Madeira);
    }
    for _ in 0..=travessas_logicas { m.conta("travessa_ponte"); }
    let montantes=((vao/2.5).ceil() as usize).clamp(3,48);
    for lado in [-dim.largura_m/2.0+0.18,dim.largura_m/2.0-0.18] {
        for i in 0..=montantes {
            if lod==0 {
                let t=i as f32/montantes as f32;
                caixa_orientada(m,ponto(t,lado),eixo,0.16,0.16,
                    cota(t),cota(t)+dim.guarda_corpo_m+0.04,Mat::Madeira);
            }
            m.conta("montante_guarda_corpo");
        }
    }
    // Encontros nas margens e pilastras intermediarias. Fundacao
    // desce 1,6 m abaixo do leito amostrado, capitel espalha a carga
    // das longarinas e quebra-mar triangular aponta para montante.
    for t in [0.0f32,1.0] {
        let centro=ponto(t,0.0);
        let fundo=leito(centro.0,centro.1)-1.8;
        caixa_orientada(m,centro,eixo,2.4,dim.largura_m+0.9,
            fundo,cota(t)-0.12,Mat::Pedra);
        m.conta("encontro_ponte");
    }
    for i in 1..=dim.pilastras {
        let t=i as f32/(dim.pilastras+1) as f32;
        let centro=ponto(t,0.0);
        let fundo=leito(centro.0,centro.1)-1.6;
        let topo=cota(t)-0.16-dim.altura_viga_m;
        caixa_orientada(m,centro,eixo,dim.largura_pilastra_m,
            dim.largura_m-0.35,fundo,topo,Mat::Pedra);
        caixa_orientada(m,centro,eixo,dim.largura_pilastra_m+0.55,
            dim.largura_m+0.15,topo-0.42,topo+0.04,Mat::Pedra);
        caixa_orientada(m,centro,eixo,dim.largura_pilastra_m+0.8,
            dim.largura_m+0.35,fundo,fundo+0.55,Mat::Pedra);
        m.conta("pilastra_ponte");
    }
    m.conta("ponte_estrutural");
    dim
}

fn cilindro_deitado(m:&mut Mesh,tr:Tr,comprimento:f32,r:f32,mat:Mat) {
    let seg=8;
    for i in 0..seg {
        let a0=i as f32/seg as f32*std::f32::consts::TAU;
        let a1=(i+1) as f32/seg as f32*std::f32::consts::TAU;
        m.quad(tr.p(-comprimento/2.0,r*a0.sin(),r*a0.cos()),
               tr.p(comprimento/2.0,r*a0.sin(),r*a0.cos()),
               tr.p(comprimento/2.0,r*a1.sin(),r*a1.cos()),
               tr.p(-comprimento/2.0,r*a1.sin(),r*a1.cos()),mat);
    }
    for x in [-comprimento/2.0,comprimento/2.0] {
        let mut pts=Vec::new();
        for i in 0..seg { let a=i as f32/seg as f32*std::f32::consts::TAU;
            pts.push(tr.p(x,r*a.sin(),r*a.cos())); }
        if x>0.0 { pts.reverse(); }
        m.poly(&pts,mat);
    }
}
fn splitmix(mut x:u64)->u64 { x=x.wrapping_add(0x9e3779b97f4a7c15);
    x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb); x^(x>>31) }
struct Rng(u64);
impl Rng { fn next(&mut self)->u64{self.0=splitmix(self.0);self.0}
    fn f(&mut self)->f32{(self.next()>>40) as f32/(1u64<<24) as f32}
    fn faixa(&mut self,a:f32,b:f32)->f32{a+(b-a)*self.f()}
    fn inteiro(&mut self,a:i32,b:i32)->i32{a+(self.next()%((b-a+1) as u64)) as i32} }

#[derive(Clone)]
struct Arquetipo { nome:&'static str, base:u32, centro:u32, margem:u32, custo:u32 }
// Escala proporcional unica: quadra de 30 m, rua de 7 m, lote com
// casa de 9 a 12 m e cidade com raio na mesma proporcao. Porta fica
// humana, 2,4 m para olho a 1,75 m, sem virar portal monumental.
const PASSO_QUADRA: f32 = 30.0;
const LARGURA_RUA: f32 = 7.0;
// Centro do lote a pelo menos isto da muralha ou do recorte: com o
// centro na metade util da quadra, a fileira externa da capital fica
// a 40,75 m da muralha e a parede a cerca de 35 m dela.
const MARGEM_CASA_BORDA: f32 = 40.0;
const REGISTRO:[&str;8]=["casa","mercado","palacio","templo","torre","muro","ponte","ruina"];
// Peso e inteiro por contrato. Linha malformada, peso fracionario ou
// negativo, arquetipo desconhecido e duplicado sao erro limpo com
// numero da linha, nunca zero silencioso mudando a cidade. Arquetipo
// ausente continua valendo zero, tabela parcial e escolha de quem edita.
fn ler_pesos(path:&str)->Result<(u32,Vec<Arquetipo>,u64),String> {
    let txt=fs::read_to_string(path)
        .map_err(|e| format!("nao consegui ler os pesos em {path}: {e}"))?;
    let inteiro=|valor:&str,linha:usize,campo:&str|->Result<u32,String>{
        let n:u32=valor.trim().parse().map_err(|_|
            format!("pesos em {path} linha {linha}: {campo} nao e inteiro sem sinal: {}",valor.trim()))?;
        if n>1_000_000 {
            return Err(format!("pesos em {path} linha {linha}: {campo} acima de 1000000: {n}"));
        }
        Ok(n)
    };
    let mut versao=None; let mut mapa:BTreeMap<&'static str,Arquetipo>=BTreeMap::new();
    let mut cabecalho=false;
    for (indice,linha_bruta) in txt.lines().enumerate() {
        let linha=indice+1;
        let texto=linha_bruta.trim();
        if texto.is_empty() { continue; }
        let p:Vec<&str>=texto.split(',').collect();
        if p.len()==2 && p[0].trim()=="versao" {
            if versao.is_some() {
                return Err(format!("pesos em {path} linha {linha}: versao duplicada"));
            }
            versao=Some(inteiro(p[1],linha,"versao")?);
        } else if p.len()==5 && p[0].trim()=="arquetipo" {
            if cabecalho {
                return Err(format!("pesos em {path} linha {linha}: cabecalho duplicado"));
            }
            cabecalho=true;
        } else if p.len()==5 {
            let nome=p[0].trim();
            let Some(&registro)=REGISTRO.iter().find(|x|**x==nome) else {
                return Err(format!("pesos em {path} linha {linha}: arquetipo desconhecido: {nome}"));
            };
            if mapa.contains_key(registro) {
                return Err(format!("pesos em {path} linha {linha}: arquetipo duplicado: {nome}"));
            }
            mapa.insert(registro,Arquetipo{nome:registro,
                base:inteiro(p[1],linha,"peso_base")?,
                centro:inteiro(p[2],linha,"peso_centro")?,
                margem:inteiro(p[3],linha,"peso_margem")?,
                custo:inteiro(p[4],linha,"custo")?});
        } else {
            return Err(format!("pesos em {path} linha {linha}: esperado versao,N ou arquetipo,peso_base,peso_centro,peso_margem,custo"));
        }
    }
    let Some(versao)=versao else {
        return Err(format!("pesos em {path}: falta a linha versao,N"));
    };
    if !cabecalho {
        return Err(format!("pesos em {path}: falta o cabecalho arquetipo,peso_base,..."));
    }
    if mapa.is_empty() {
        return Err(format!("pesos em {path}: nenhum arquetipo na tabela"));
    }
    let mut hash=0xcbf29ce484222325u64;
    for b in txt.bytes() { hash^=b as u64; hash=hash.wrapping_mul(0x100000001b3); }
    Ok((versao,REGISTRO.iter().map(|n|mapa.get(*n).cloned().unwrap_or(
        Arquetipo{nome:n,base:0,centro:0,margem:0,custo:0})).collect(),hash))
}
fn escolher(pesos:&[Arquetipo],zona:&str,r:&mut Rng)->usize {
    let w:Vec<u64>=pesos.iter().map(|a|a.base as u64
        +match zona{"centro"=>a.centro,"margem"=>a.margem,_=>0} as u64).collect();
    let total:u64=w.iter().sum(); let mut sorteio=if total==0{0}else{r.next()%total};
    for (i,p) in w.iter().enumerate() { if sorteio<*p {return i;} sorteio-=p; } 0
}

#[derive(Clone)]
struct Objeto { tipo:&'static str, x:f32,z:f32,w:f32,d:f32,hash:u64,porta:(f32,f32) }

// Zona onde arvore do scatter do Enki nao pode ficar: rua, praca,
// canal, corrego, caminho, ponte e pegada de estrutura. O Marduk
// exporta a geometria em limpeza-arvores.csv e o EET apaga so arvore
// dentro dela, sem tocar no scatter nem nas outras especies.
#[derive(Clone, Copy)]
enum ZonaLimpeza {
    Circulo { x:f32, z:f32, raio:f32 },
    Segmento { x0:f32, z0:f32, x1:f32, z1:f32, largura:f32 },
}

// Plataforma da cidade: dentro da muralha o terreno assenta em cota unica,
// fora transiciona suave para o terreno real do Enki, ou para a ondulacao
// analitica local quando nao ha mundo. Fundacao, rua, muralha e canal
// param de brigar.
const PLATAFORMA:f32=1.0;
fn altura_analitica(x:f32,z:f32,perfil:&Perfil)->f64 {
    let (xd,zd)=(x as f64,z as f64);
    let fora=1.2+0.018*xd+0.010*zd+1.4*((xd*0.018).sin()*(zd*0.015).cos());
    let d=x.abs().max(z.abs()) as f64;
    let t=((d-(perfil.meia as f64+2.0))/44.0).clamp(0.0,1.0);
    let s=t*t*(3.0-2.0*t);
    PLATAFORMA as f64*(1.0-s)+fora*s
}

// Mundo do Enki, formato TMNKWRLD 2: cabecalho de 36 bytes com magia,
// formato u32, chave u64, grade u64, mundo_m f32 e mar_m f32, depois cinco
// campos f32 planares (altura, agua, rio, temperatura, umidade), cor RGB e
// mascara u8, tudo little-endian. Grade 8100 da arquivo de cerca de 1,5 GB:
// aqui so entra grade amostrada de no maximo 1024 por lado, lida por seek
// linha a linha, mais um retalho fino ao redor do sitio escolhido.
struct MundoInfo {
    arquivo: String,
    chave: u64,
    grade: usize,
    mundo_m: f32,
    mar_m: f32,
}
struct Amostra {
    sn: usize,
    celula: f32,
    altura: Vec<f32>,
    agua: Vec<f32>,
    rio: Vec<f32>,
    temp: Vec<f32>,
    umid: Vec<f32>,
    mascara: Vec<u8>,
}
struct Retalho {
    nx: usize,
    nz: usize,
    x0: f32,
    z0: f32,
    passo_m: f32,
    altura: Vec<f32>,
    agua: Vec<f32>,
    rio: Vec<f32>,
    mascara: Vec<u8>,
}
struct Sitio {
    centro_x: f32,
    centro_z: f32,
    cota: f32,
    mundo: std::sync::Arc<MundoInfo>,
    amostra: std::sync::Arc<Amostra>,
    retalho: Retalho,
}
// Perfil por tipo de assentamento: raio da pegada, transicao da
// plataforma para o terreno real e o que de monumental nasce. Capital e
// cidade tem muralha, canal e monumentos; vila guarda o zigurate;
// aldeia e povoado sao recorte menor, sem muralha, casa tamanho real.
#[derive(Clone, Copy)]
struct Perfil {
    raio: f32,
    meia: f32,
    trans_inicio: f32,
    trans_fim: f32,
    muralha: bool,
    monumental: bool,
    zigurate: bool,
    canal: bool,
    densidade: f32,
}
impl Perfil {
    fn por_tipo(tipo: &str) -> Perfil {
        match tipo {
            "capital" => Perfil { raio: 400.0, meia: 260.0, trans_inicio: 280.0,
                trans_fim: 380.0, muralha: true, monumental: true,
                zigurate: true, canal: true, densidade: 0.62 },
            "cidade" => Perfil { raio: 330.0, meia: 210.0, trans_inicio: 230.0,
                trans_fim: 310.0, muralha: true, monumental: true,
                zigurate: true, canal: true, densidade: 0.58 },
            "vila" => Perfil { raio: 230.0, meia: 160.0, trans_inicio: 175.0,
                trans_fim: 220.0, muralha: false, monumental: false,
                zigurate: true, canal: false, densidade: 0.52 },
            "aldeia" => Perfil { raio: 170.0, meia: 120.0, trans_inicio: 130.0,
                trans_fim: 160.0, muralha: false, monumental: false,
                zigurate: false, canal: false, densidade: 0.62 },
            _ => Perfil { raio: 130.0, meia: 90.0, trans_inicio: 100.0,
                trans_fim: 125.0, muralha: false, monumental: false,
                zigurate: false, canal: false, densidade: 0.85 },
        }
    }
    fn canal_z(&self) -> f32 { (self.meia * 0.69 / PASSO_QUADRA).round() * PASSO_QUADRA }
    // Canal segue curva de nivel: margem curva, nao reta de piscina.
    fn canal_curva(&self, x: f32, semente: u64) -> f32 {
        let fase = (splitmix(semente ^ 0x63616e616c) % 628) as f32 / 100.0;
        self.canal_z() + (x * 0.011 + fase).sin() * 17.0
            + (x * 0.0043 + fase * 0.7).sin() * 9.0
    }
    fn pontes(&self) -> [f32; 3] {
        let p = (self.meia / 2.0 / PASSO_QUADRA).round() * PASSO_QUADRA;
        [-p, 0.0, p]
    }
    fn grade(&self) -> i32 { (self.meia / PASSO_QUADRA).ceil() as i32 }
}
struct Contexto {
    estilo: Estilo,
    sitio: Option<Sitio>,
    perfil: Perfil,
    // Corregos do canal interno ate a fonte de agua do Enki, em
    // coordenadas locais pre-transformacao: polilinhas ligando as
    // duas pontas do canal a rio, lago ou mar de verdade.
    corregos: Vec<Vec<(f32, f32)>>,
    distancia_agua_m: f32,
    // Rio ou agua natural do Enki atravessando a pegada: ponte de
    // caminho cruza a agua de verdade e corrego artificial nao nasce.
    rio_natural: bool,
}
impl Contexto {
    fn base(&self) -> f32 {
        self.sitio.as_ref().map(|s| s.cota).unwrap_or(PLATAFORMA)
    }
}

fn bilinear(campo: &[f32], nx: usize, nz: usize, fx: f32, fz: f32) -> f32 {
    if nx == 0 || nz == 0 { return 0.0; }
    let fx = fx.clamp(0.0, (nx - 1) as f32);
    let fz = fz.clamp(0.0, (nz - 1) as f32);
    let (i0, j0) = (fx.floor() as usize, fz.floor() as usize);
    let (i1, j1) = ((i0 + 1).min(nx - 1), (j0 + 1).min(nz - 1));
    let (u, v) = (fx - i0 as f32, fz - j0 as f32);
    let a = campo[j0 * nx + i0] * (1.0 - u) + campo[j0 * nx + i1] * u;
    let b = campo[j1 * nx + i0] * (1.0 - u) + campo[j1 * nx + i1] * u;
    a * (1.0 - v) + b * v
}
impl Sitio {
    fn campo_amostra(&self, campo: &[f32], wx: f32, wz: f32) -> f32 {
        bilinear(campo, self.amostra.sn, self.amostra.sn,
                 wx / self.amostra.celula, wz / self.amostra.celula)
    }
    fn no_retalho(&self, wx: f32, wz: f32) -> bool {
        let r = &self.retalho;
        wx >= r.x0 && wz >= r.z0
            && wx <= r.x0 + (r.nx - 1) as f32 * r.passo_m
            && wz <= r.z0 + (r.nz - 1) as f32 * r.passo_m
    }
    fn campo(&self, retalho: &[f32], amostra: &[f32], wx: f32, wz: f32) -> f32 {
        if self.no_retalho(wx, wz) {
            let r = &self.retalho;
            bilinear(retalho, r.nx, r.nz,
                     (wx - r.x0) / r.passo_m, (wz - r.z0) / r.passo_m)
        } else {
            self.campo_amostra(amostra, wx, wz)
        }
    }
    fn altura_real(&self, wx: f32, wz: f32) -> f32 {
        self.campo(&self.retalho.altura, &self.amostra.altura, wx, wz)
    }
    fn agua_real(&self, wx: f32, wz: f32) -> f32 {
        self.campo(&self.retalho.agua, &self.amostra.agua, wx, wz)
    }
    fn rio_real(&self, wx: f32, wz: f32) -> f32 {
        self.campo(&self.retalho.rio, &self.amostra.rio, wx, wz)
    }
    fn mascara_real(&self, wx: f32, wz: f32) -> u8 {
        if self.no_retalho(wx, wz) {
            let r = &self.retalho;
            let i = (((wx - r.x0) / r.passo_m).round() as i64)
                .clamp(0, r.nx as i64 - 1) as usize;
            let j = (((wz - r.z0) / r.passo_m).round() as i64)
                .clamp(0, r.nz as i64 - 1) as usize;
            r.mascara[j * r.nx + i]
        } else {
            let sn = self.amostra.sn;
            let i = ((wx / self.amostra.celula).round() as i64)
                .clamp(0, sn as i64 - 1) as usize;
            let j = ((wz / self.amostra.celula).round() as i64)
                .clamp(0, sn as i64 - 1) as usize;
            self.amostra.mascara[j * sn + i]
        }
    }
}

fn transicao(x: f32, z: f32, perfil: &Perfil) -> f64 {
    let d = x.abs().max(z.abs()) as f64;
    let largura = (perfil.trans_fim - perfil.trans_inicio).max(1.0) as f64;
    let t = ((d - perfil.trans_inicio as f64) / largura).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
// Altura canonica do assentamento: plataforma e modificador
// do amostrador, nao achatamento so da malha. Casa, rua,
// muralha, chao desenhado e manifesto leem esta mesma
// funcao, entao cidade nao flutua nem afunda quando a
// regiao detalhada sai de cima dela. Plataformas vao no
// manifesto para o EET aplicar o mesmo modificador.
fn altura_terreno(x: f32, z: f32, ctx: &Contexto) -> f64 {
    match &ctx.sitio {
        None => altura_analitica(x, z, &ctx.perfil),
        Some(s) => {
            let real = s.altura_real(s.centro_x + x, s.centro_z + z) as f64;
            let t = transicao(x, z, &ctx.perfil);
            s.cota as f64 * (1.0 - t) + real * t
        }
    }
}
// Chao desenhado: fora da muralha, onde o terreno real esta sob a agua, a
// superficie sobe ate o nivel da agua do Enki em vez de afundar o quad.
fn altura_chao(x: f32, z: f32, ctx: &Contexto) -> f32 {
    let y = altura_terreno(x, z, ctx) as f32;
    if let Some(s) = &ctx.sitio {
        let t = transicao(x, z, &ctx.perfil) as f32;
        if t > 0.0 {
            let agua = s.agua_real(s.centro_x + x, s.centro_z + z);
            if agua > y {
                return y * (1.0 - t) + agua * t;
            }
        }
    }
    y
}

const CABECALHO_ENKI: u64 = 36;
fn ler_campo_amostrado(f: &mut File, campo: usize, n: usize, passo: usize,
                       sn: usize) -> Result<Vec<f32>, String> {
    let nn = (n as u64) * (n as u64);
    let base = CABECALHO_ENKI + campo as u64 * nn * 4;
    let mut linha = vec![0u8; n * 4];
    let mut saida = Vec::with_capacity(sn * sn);
    for sj in 0..sn {
        let jj = (sj * passo).min(n - 1);
        f.seek(SeekFrom::Start(base + jj as u64 * n as u64 * 4))
            .map_err(|e| format!("seek no mundo falhou: {e}"))?;
        f.read_exact(&mut linha)
            .map_err(|e| format!("leitura do mundo falhou: {e}"))?;
        for si in 0..sn {
            let ii = (si * passo).min(n - 1);
            let b = &linha[ii * 4..ii * 4 + 4];
            saida.push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        }
    }
    Ok(saida)
}
fn ler_mascara_amostrada(f: &mut File, n: usize, passo: usize,
                         sn: usize) -> Result<Vec<u8>, String> {
    let nn = (n as u64) * (n as u64);
    let base = CABECALHO_ENKI + 23 * nn;
    let mut linha = vec![0u8; n];
    let mut saida = Vec::with_capacity(sn * sn);
    for sj in 0..sn {
        let jj = (sj * passo).min(n - 1);
        f.seek(SeekFrom::Start(base + jj as u64 * n as u64))
            .map_err(|e| format!("seek no mundo falhou: {e}"))?;
        f.read_exact(&mut linha)
            .map_err(|e| format!("leitura do mundo falhou: {e}"))?;
        for si in 0..sn {
            saida.push(linha[(si * passo).min(n - 1)]);
        }
    }
    Ok(saida)
}
fn ler_mundo(path: &Path, amostra_lado: usize)
    -> Result<(MundoInfo, Amostra), String> {
    let mut f = File::open(path)
        .map_err(|e| format!("nao consegui abrir o mundo {}: {e}", path.display()))?;
    let tamanho = f.metadata()
        .map_err(|e| format!("nao consegui medir o mundo {}: {e}", path.display()))?
        .len();
    if tamanho < CABECALHO_ENKI {
        return Err(format!("{} menor que o cabecalho do Enki (36 bytes)",
                           path.display()));
    }
    let mut cab = [0u8; 36];
    f.read_exact(&mut cab)
        .map_err(|e| format!("leitura do cabecalho falhou: {e}"))?;
    if &cab[0..8] != b"TMNKWRLD" {
        return Err(format!("{} nao e um mundo do Enki (assinatura TMNKWRLD ausente)",
                           path.display()));
    }
    let formato = hardware::ler_u32_le(&cab[8..12]).unwrap();
    if formato != 2 {
        return Err(format!("formato {formato} do mundo nao suportado, esperado 2"));
    }
    let chave = hardware::ler_u64_le(&cab[12..20]).unwrap();
    let grade = hardware::ler_u64_le(&cab[20..28]).unwrap();
    if !(2..=65535).contains(&grade) {
        return Err(format!("grade invalida no cabecalho do mundo: {grade}"));
    }
    let n = grade as usize;
    let mundo_m = hardware::ler_f32_le(&cab[28..32]).unwrap();
    let mar_m = hardware::ler_f32_le(&cab[32..36]).unwrap();
    // Capital tem raio de pegada de 400 m: mundo menor que o dobro
    // mais margem nao cabe a capital dentro das coordenadas dele.
    if !mundo_m.is_finite() || mundo_m < 812.0 {
        return Err(format!(
            "mundo de {mundo_m:.0} m e pequeno demais para a capital de raio 400 m (minimo 812 m); gere a cidade local sem --bin"));
    }
    if !mar_m.is_finite() {
        return Err("nivel do mar nao finito no cabecalho do mundo".into());
    }
    let esperado = CABECALHO_ENKI + (grade * grade) * 24;
    if tamanho != esperado {
        return Err(format!(
            "tamanho do mundo nao confere com a grade {n}x{n}: {tamanho} bytes, esperado {esperado} (truncado ou de outra versao)"));
    }
    let passo = ((n + amostra_lado - 1) / amostra_lado).max(1);
    let sn = (n - 1) / passo + 1;
    let celula_real = mundo_m / (n as f32 - 1.0);
    let altura = ler_campo_amostrado(&mut f, 0, n, passo, sn)?;
    let agua = ler_campo_amostrado(&mut f, 1, n, passo, sn)?;
    let rio = ler_campo_amostrado(&mut f, 2, n, passo, sn)?;
    let temp = ler_campo_amostrado(&mut f, 3, n, passo, sn)?;
    let umid = ler_campo_amostrado(&mut f, 4, n, passo, sn)?;
    let mascara = ler_mascara_amostrada(&mut f, n, passo, sn)?;
    for (nome, campo) in [("altura", &altura), ("agua", &agua), ("rio", &rio),
                          ("temperatura", &temp), ("umidade", &umid)] {
        if campo.iter().any(|v| !v.is_finite()) {
            return Err(format!("campo {nome} do mundo tem valor nao finito"));
        }
    }
    let arquivo = path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok((MundoInfo { arquivo, chave, grade: n, mundo_m, mar_m },
        Amostra { sn, celula: celula_real * passo as f32,
                  altura, agua, rio, temp, umid, mascara }))
}

// Retalho fino ao redor do sitio: leitura por seek de segmentos de linha,
// passo de pelo menos 1,5 m, janela cobrindo a pegada inteira do
// assentamento (no minimo 384 m de lado). E ele que assenta fundacao,
// transicao e rejeicao de lote no terreno de verdade, inclusive o lote
// perto da borda, que antes caia na amostra grossa.
fn ler_retalho(path: &Path, info: &MundoInfo, centro_x: f32, centro_z: f32,
               raio_m: f32, passo_min_m: f32)
    -> Result<Retalho, String> {
    let n = info.grade;
    let celula = info.mundo_m / (n as f32 - 1.0);
    let passo_cel = ((passo_min_m / celula).round() as usize).max(1);
    let passo_m = celula * passo_cel as f32;
    let meia = (raio_m.max(192.0) / passo_m).ceil() as i64;
    let ic = (centro_x / celula).round() as i64;
    let jc = (centro_z / celula).round() as i64;
    let i0 = (ic - meia * passo_cel as i64).clamp(0, n as i64 - 1);
    let i1 = (ic + meia * passo_cel as i64).clamp(0, n as i64 - 1);
    let j0 = (jc - meia * passo_cel as i64).clamp(0, n as i64 - 1);
    let j1 = (jc + meia * passo_cel as i64).clamp(0, n as i64 - 1);
    let nx = ((i1 - i0) as usize) / passo_cel + 1;
    let nz = ((j1 - j0) as usize) / passo_cel + 1;
    let mut f = File::open(path)
        .map_err(|e| format!("nao consegui reabrir o mundo {}: {e}", path.display()))?;
    let nn = (n as u64) * (n as u64);
    let largura = (i1 - i0 + 1) as usize;
    let ler_campo = |f: &mut File, campo: usize| -> Result<Vec<f32>, String> {
        let base = CABECALHO_ENKI + campo as u64 * nn * 4;
        let mut seg = vec![0u8; largura * 4];
        let mut saida = Vec::with_capacity(nx * nz);
        for rj in 0..nz {
            let jj = (j0 as usize + rj * passo_cel).min(n - 1);
            f.seek(SeekFrom::Start(base + jj as u64 * n as u64 * 4 + i0 as u64 * 4))
                .map_err(|e| format!("seek no retalho falhou: {e}"))?;
            f.read_exact(&mut seg)
                .map_err(|e| format!("leitura do retalho falhou: {e}"))?;
            for ri in 0..nx {
                let ii = ri * passo_cel;
                let b = &seg[ii * 4..ii * 4 + 4];
                saida.push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            }
        }
        Ok(saida)
    };
    let altura = ler_campo(&mut f, 0)?;
    let agua = ler_campo(&mut f, 1)?;
    let rio = ler_campo(&mut f, 2)?;
    let base_mascara = CABECALHO_ENKI + 23 * nn;
    let mut seg = vec![0u8; largura];
    let mut mascara = Vec::with_capacity(nx * nz);
    for rj in 0..nz {
        let jj = (j0 as usize + rj * passo_cel).min(n - 1);
        f.seek(SeekFrom::Start(base_mascara + jj as u64 * n as u64 + i0 as u64))
            .map_err(|e| format!("seek no retalho falhou: {e}"))?;
        f.read_exact(&mut seg)
            .map_err(|e| format!("leitura do retalho falhou: {e}"))?;
        for ri in 0..nx {
            mascara.push(seg[ri * passo_cel]);
        }
    }
    Ok(Retalho { nx, nz, x0: i0 as f32 * celula, z0: j0 as f32 * celula,
                 passo_m, altura, agua, rio, mascara })
}

// Escolha de sitios sobre a grade amostrada: janela do tamanho da
// cidade, estatistica por imagem integral, custo de declive do Fortran
// raster_custo na grade amostrada inteira. Candidato bom e plano, seco,
// rio baixo, temperatura e umidade de gente morando, com agua por perto
// sem estar dentro dela. O terreno de cada candidato sai das mesmas
// estatisticas e manda na forma do assentamento. Deterministico: mesmo
// mundo e mesma semente, mesmos assentamentos.
struct Candidato {
    nota: f64,
    cx: f32,
    cz: f32,
    fracao_seca: f64,
    distancia_agua_m: f32,
    terreno: &'static str,
    orientacao: f32,
}
// Transformada chamfer de distancia em duas passadas, oito
// vizinhos: a passada para frente olha oeste, norte e as duas
// diagonais do norte, a passada para tras olha leste, sul e as
// duas diagonais do sul. Com uma diagonal so por passada, o
// vizinho nordeste e o sudoeste de uma fonte saiam a duas celulas
// em vez de raiz de duas, 41 por cento longe demais, e a nota de
// sitio perto de agua dependia da direcao da margem. Deterministica:
// mesma grade, mesma distancia, sem ordem de mapa nem relogio.
fn distancia_chamfer(sn: usize, celula: f32,
                     fonte: &dyn Fn(usize) -> bool) -> Vec<f32> {
    let diagonal = celula * std::f32::consts::SQRT_2;
    let mut dist = vec![f32::INFINITY; sn * sn];
    for k in 0..sn * sn {
        if fonte(k) {
            dist[k] = 0.0;
        }
    }
    for j in 0..sn { for i in 0..sn {
        let k = j * sn + i;
        if i > 0 { dist[k] = dist[k].min(dist[k - 1] + celula); }
        if j > 0 {
            dist[k] = dist[k].min(dist[k - sn] + celula);
            if i > 0 { dist[k] = dist[k].min(dist[k - sn - 1] + diagonal); }
            if i + 1 < sn { dist[k] = dist[k].min(dist[k - sn + 1] + diagonal); }
        }
    }}
    for j in (0..sn).rev() { for i in (0..sn).rev() {
        let k = j * sn + i;
        if i + 1 < sn { dist[k] = dist[k].min(dist[k + 1] + celula); }
        if j + 1 < sn {
            dist[k] = dist[k].min(dist[k + sn] + celula);
            if i + 1 < sn { dist[k] = dist[k].min(dist[k + sn + 1] + diagonal); }
            if i > 0 { dist[k] = dist[k].min(dist[k + sn - 1] + diagonal); }
        }
    }}
    dist
}
fn candidatos_sitio(info: &MundoInfo, amostra: &Amostra, semente: u64)
    -> (Vec<Candidato>, Vec<f32>) {
    let sn = amostra.sn;
    let alt64: Vec<f64> = amostra.altura.iter().map(|v| *v as f64).collect();
    let (mut decl, mut curv, mut custo) =
        (vec![0f64; sn * sn], vec![0f64; sn * sn], vec![0f64; sn * sn]);
    unsafe {
        raster_custo(sn as i32, alt64.as_ptr(), amostra.celula as f64,
                     decl.as_mut_ptr(), curv.as_mut_ptr(), custo.as_mut_ptr());
    }
    // Declive e curvatura ja viraram custo; altura f64 ja foi lida.
    // Soltar antes das oito imagens integrais corta o pico de RAM.
    drop(alt64);
    drop(decl);
    drop(curv);
    // Imagens integrais dos campos que a janela soma.
    let integral = |valores: &dyn Fn(usize) -> f64| -> Vec<f64> {
        let mut ii = vec![0f64; (sn + 1) * (sn + 1)];
        for j in 0..sn {
            let mut linha = 0.0;
            for i in 0..sn {
                linha += valores(j * sn + i);
                ii[(j + 1) * (sn + 1) + i + 1] =
                    ii[j * (sn + 1) + i + 1] + linha;
            }
        }
        ii
    };
    let seco = |k: usize| amostra.mascara[k] == 1
        && amostra.altura[k] > info.mar_m + 0.5
        && amostra.agua[k] <= amostra.altura[k] + 0.05;
    let ii_seco = integral(&|k| if seco(k) { 1.0 } else { 0.0 });
    let ii_alt = integral(&|k| amostra.altura[k] as f64);
    let ii_alt2 = integral(&|k| (amostra.altura[k] as f64).powi(2));
    let ii_rio = integral(&|k| amostra.rio[k] as f64);
    let ii_temp = integral(&|k| amostra.temp[k] as f64);
    let ii_umid = integral(&|k| amostra.umid[k] as f64);
    let ii_custo = integral(&|k| custo[k]);
    let ii_agua = integral(&|k| {
        if amostra.agua[k] > amostra.altura[k] + 0.05
            || amostra.altura[k] < info.mar_m { 1.0 } else { 0.0 }
    });
    let soma = |ii: &[f64], i0: usize, j0: usize, i1: usize, j1: usize| -> f64 {
        ii[j1 * (sn + 1) + i1] - ii[j0 * (sn + 1) + i1]
            - ii[j1 * (sn + 1) + i0] + ii[j0 * (sn + 1) + i0]
    };
    // Distancia ate a fonte de agua do Enki (agua sobre o terreno ou
    // rio forte) por transformada chamfer em duas passadas: cidade
    // nasce perto de agua, nao onde a nota de planicie mandar.
    let dist_agua = distancia_chamfer(sn, amostra.celula, &|k| {
        amostra.agua[k] > amostra.altura[k] + 0.05
            || amostra.altura[k] < info.mar_m || amostra.rio[k] > 0.30
    });
    let r = ((120.0 / amostra.celula).ceil() as usize).max(2);
    let r_agua = ((450.0 / amostra.celula).ceil() as usize).max(r + 1);
    // Margem minima de candidato e a do povoado; tipo maior cobra a sua
    // margem na selecao, rebaixando ou descartando quem nao cabe.
    let margem_m = 48.0f32.min(info.mundo_m / 4.0);
    let mut candidatos: Vec<Candidato> = Vec::new();
    for j in 0..sn {
        for i in 0..sn {
            let (cx, cz) = (i as f32 * amostra.celula, j as f32 * amostra.celula);
            if cx < margem_m || cz < margem_m
                || cx > info.mundo_m - margem_m || cz > info.mundo_m - margem_m {
                continue;
            }
            let k = j * sn + i;
            if !seco(k) || amostra.rio[k] > 0.35 {
                continue;
            }
            let i0 = i.saturating_sub(r); let i1 = (i + r + 1).min(sn);
            let j0 = j.saturating_sub(r); let j1 = (j + r + 1).min(sn);
            let area = ((i1 - i0) * (j1 - j0)) as f64;
            let fracao_seca = soma(&ii_seco, i0, j0, i1, j1) / area;
            let media = soma(&ii_alt, i0, j0, i1, j1) / area;
            let variancia = (soma(&ii_alt2, i0, j0, i1, j1) / area
                - media * media).max(0.0);
            let desvio = variancia.sqrt();
            let rio_medio = soma(&ii_rio, i0, j0, i1, j1) / area;
            let temp = soma(&ii_temp, i0, j0, i1, j1) / area;
            let umid = soma(&ii_umid, i0, j0, i1, j1) / area;
            let custo_medio = soma(&ii_custo, i0, j0, i1, j1) / area;
            let ai0 = i.saturating_sub(r_agua); let ai1 = (i + r_agua + 1).min(sn);
            let aj0 = j.saturating_sub(r_agua); let aj1 = (j + r_agua + 1).min(sn);
            let area_agua = ((ai1 - ai0) * (aj1 - aj0)) as f64;
            let fracao_agua = soma(&ii_agua, ai0, aj0, ai1, aj1) / area_agua;
            let mut nota = fracao_seca * 3.0;
            nota -= (desvio / 6.0).min(4.0) * 1.4;
            nota -= (custo_medio - 1.0).max(0.0) * 1.2;
            nota -= rio_medio * 18.0;
            if temp < 0.40 { nota -= (0.40 - temp) * 4.0; }
            if temp > 0.80 { nota -= (temp - 0.80) * 4.0; }
            if umid < 0.30 { nota -= (0.30 - umid) * 3.0; }
            if umid > 0.85 { nota -= (umid - 0.85) * 3.0; }
            if media < info.mar_m as f64 + 1.5 {
                nota -= (info.mar_m as f64 + 1.5 - media) * 0.8;
            }
            if media > 120.0 { nota -= (media - 120.0) / 60.0; }
            // Perto de agua manda: bonus ate 300 m, penalidade forte
            // alem disso. Corrego de cidade maior precisa de fonte.
            let d_agua = dist_agua[k];
            if d_agua <= 300.0 {
                nota += 2.2 * (1.0 - d_agua as f64 / 300.0);
            } else {
                nota -= (((d_agua - 300.0) / 120.0) as f64).min(6.0);
            }
            if (0.005..=0.45).contains(&fracao_agua) {
                nota += 0.9 * (1.0 - (fracao_agua - 0.12).abs() / 0.45);
            } else if fracao_agua > 0.45 {
                nota -= (fracao_agua - 0.45) * 2.0;
            }
            // Desempate minusculo pela semente, sem trocar sitio bom por ruim.
            nota += 0.002 * ((splitmix(semente ^ (i as u64) << 20 ^ j as u64)
                >> 40) as f64 / (1u64 << 24) as f64);
            // Terreno: montanha alta ou acidentada, rio com campo de rio
            // na janela, costa com agua de verdade perto (janela curta,
            // para rio longe nao virar costa) e cota baixa, vale com
            // desvio moderado, planicie no resto.
            let r_perto = ((200.0 / amostra.celula).ceil() as usize).max(2);
            let pi0 = i.saturating_sub(r_perto);
            let pi1 = (i + r_perto + 1).min(sn);
            let pj0 = j.saturating_sub(r_perto);
            let pj1 = (j + r_perto + 1).min(sn);
            let fracao_agua_perto = soma(&ii_agua, pi0, pj0, pi1, pj1)
                / ((pi1 - pi0) * (pj1 - pj0)) as f64;
            let terreno = if media > info.mar_m as f64 + 65.0 || desvio > 9.0 {
                "montanha"
            } else if rio_medio > 0.020 || amostra.rio[k] > 0.08 {
                "rio"
            } else if fracao_agua_perto > 0.04
                && media < info.mar_m as f64 + 14.0 {
                "costa"
            } else if desvio > 3.0 {
                "vale"
            } else {
                "planicie"
            };
            // Orientacao ao longo da curva de nivel: perpendicular ao
            // gradiente da altura, que e a direcao da costa, do rio e
            // do vale. Gradiente fraco cai no angulo da semente.
            let passo = 2usize;
            let gx = (amostra.altura[j * sn + (i + passo).min(sn - 1)]
                - amostra.altura[j * sn + i.saturating_sub(passo)]) as f64;
            let gz = (amostra.altura[(j + passo).min(sn - 1) * sn + i]
                - amostra.altura[j.saturating_sub(passo) * sn + i]) as f64;
            let orientacao = if gx * gx + gz * gz > 0.25 {
                gx.atan2(-gz) as f32
            } else {
                let mut rng = Rng(splitmix(semente ^ (i as u64) << 20 ^ j as u64));
                rng.f() * std::f32::consts::TAU
            };
            candidatos.push(Candidato { nota, cx, cz, fracao_seca,
                                        distancia_agua_m: d_agua,
                                        terreno, orientacao });
        }
    }
    candidatos.sort_by(|a, b| b.nota.partial_cmp(&a.nota)
        .unwrap_or(std::cmp::Ordering::Equal));
    // Grade de distancia da agua volta junto: centro manual mede a
    // distancia no centro pedido, nao no candidato seco mais perto.
    (candidatos, dist_agua)
}

// Plano de assentamentos do mundo: capital no melhor sitio, ou no centro
// manual, e os demais espalhados por grade sobre o mundo inteiro, um por
// celula quando da, com espacamento minimo sem transposicao. Quantidade
// escala com o lado do mundo e tem teto por desempenho. Tipo maior vai
// para sitio de nota maior; conflito de espacamento ou de margem
// rebaixa o tipo ate caber, ou descarta o assentamento.
struct Plano {
    nome: String,
    tipo: &'static str,
    terreno: &'static str,
    cx: f32,
    cz: f32,
    raio: f32,
    orientacao: f32,
    distancia_agua_m: f32,
    // Depth na rede de caminhos: -1 fora da rede, 0 capital,
    // pai mais um ao ligar pelo tronco.
    depth: i32,
    pai: Option<usize>,
}
fn nome_assentamento(semente: u64, indice: usize, usados: &mut BTreeSet<String>)
    -> String {
    const INICIOS: [&str; 20] = ["Ur", "Eri", "Nip", "Lag", "Kish", "Aka",
        "Bab", "Sip", "Mar", "Isin", "Um", "Gir", "Adab", "Shur", "Esh",
        "Dil", "Mag", "Mel", "Awa", "Kut"];
    const FINS: [&str; 20] = ["uk", "du", "pur", "ash", "kad", "lon",
        "par", "ri", "sin", "ma", "su", "dab", "pak", "nun", "mun",
        "ha", "an", "ta", "ki", "ra"];
    let mut sal = 0u64;
    loop {
        let h = splitmix(semente ^ (indice as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ sal.wrapping_mul(0xbf58476d1ce4e5b9));
        let nome = format!("{}{}", INICIOS[(h % 20) as usize],
                           FINS[((h >> 8) % 20) as usize]);
        if usados.insert(nome.clone()) {
            return nome;
        }
        sal += 1;
    }
}
fn tipos_do_mundo(alvo: usize) -> Vec<&'static str> {
    let mut tipos = vec!["capital"];
    if alvo <= 1 {
        return tipos;
    }
    let cidades = if alvo >= 6 { (alvo / 8).max(1) } else { 0 };
    let vilas = (alvo / 4).max(if alvo >= 4 { 1 } else { 0 });
    let aldeias = alvo / 3;
    let povoados = alvo - 1 - cidades - vilas - aldeias;
    tipos.extend(std::iter::repeat("cidade").take(cidades));
    tipos.extend(std::iter::repeat("vila").take(vilas));
    tipos.extend(std::iter::repeat("aldeia").take(aldeias));
    tipos.extend(std::iter::repeat("povoado").take(povoados));
    tipos
}
fn rebaixar(tipo: &str) -> Option<&'static str> {
    match tipo {
        "cidade" => Some("vila"),
        "vila" => Some("aldeia"),
        "aldeia" => Some("povoado"),
        _ => None,
    }
}
fn plano_assentamentos(info: &MundoInfo, amostra: &Amostra, semente: u64,
                       manual: Option<(f32, f32)>,
                       hw: &PerfilHardware)
    -> Result<Vec<Plano>, String> {
    let alvo_mundo = ((info.mundo_m / 640.0).round() as usize).clamp(1, 24);
    let tipos_mundo = tipos_do_mundo(alvo_mundo);
    let alvo = hardware::assentamentos_no_orcamento(
        &tipos_mundo, hw.max_assentamentos, hw.max_objetos);
    if alvo < alvo_mundo {
        eprintln!("perfil {}: assentamentos planejados {alvo} de {alvo_mundo} pelo orcamento de hardware",
                  hw.nivel.nome());
    }
    let tipos = tipos_do_mundo(alvo);
    let (candidatos, dist_agua) = candidatos_sitio(info, amostra, semente);
    let distancia_agua_no = |x: f32, z: f32| -> f32 {
        bilinear(&dist_agua, amostra.sn, amostra.sn,
                 x / amostra.celula, z / amostra.celula)
    };
    if candidatos.is_empty() && manual.is_none() {
        return Err("nenhum sitio seco encontrado no mundo; tente --centro manual".into());
    }
    // Capital: centro manual forcado, ou melhor nota com fracao seca alta
    // e margem para a pegada inteira dentro do mundo.
    let (capital, resto): (Plano, Vec<&Candidato>) = if let Some((x, z)) = manual {
        // Mesma margem da capital automatica: pegada inteira dentro
        // das coordenadas do mundo, centro manual nao fura a borda.
        let margem = Perfil::por_tipo("capital").raio + 6.0;
        if x < margem || z < margem
            || x > info.mundo_m - margem || z > info.mundo_m - margem {
            return Err(format!(
                "centro manual {x:.0},{z:.0} fora da faixa util do mundo de {:.0} m (margem de {margem:.0} m para a pegada da capital)",
                info.mundo_m));
        }
        let perto = candidatos.iter()
            .min_by(|a, b| {
                let da = (a.cx - x).powi(2) + (a.cz - z).powi(2);
                let db = (b.cx - x).powi(2) + (b.cz - z).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });
        let (terreno, orientacao) = perto
            .map(|c| (c.terreno, c.orientacao))
            .unwrap_or(("planicie", 0.0));
        (Plano { nome: String::new(), tipo: "capital", terreno,
                 cx: x, cz: z, raio: Perfil::por_tipo("capital").raio,
                 orientacao,
                 distancia_agua_m: distancia_agua_no(x, z),
                 depth: -1, pai: None },
         candidatos.iter().collect())
    } else {
        let margem = (Perfil::por_tipo("capital").raio + 6.0).min(info.mundo_m / 2.0 - 4.0);
        let mut escolhido = None;
        for (limiar, dmax) in [(0.98, 450.0), (0.95, 650.0), (0.90, 900.0),
                                (0.85, 1400.0), (0.75, f32::INFINITY)] {
            escolhido = candidatos.iter().find(|c| {
                c.fracao_seca >= limiar && c.distancia_agua_m <= dmax
                    && c.cx >= margem && c.cz >= margem
                    && c.cx <= info.mundo_m - margem
                    && c.cz <= info.mundo_m - margem
            });
            if escolhido.is_some() {
                break;
            }
        }
        let Some(c) = escolhido else {
            return Err("nenhum sitio seco o bastante no mundo; tente --centro manual".into());
        };
        eprintln!("sitio da capital: centro {:.0},{:.0} nota {:.3} fracao seca {:.3} terreno {}",
                  c.cx, c.cz, c.nota, c.fracao_seca, c.terreno);
        (Plano { nome: String::new(), tipo: "capital", terreno: c.terreno,
                 cx: c.cx, cz: c.cz, raio: Perfil::por_tipo("capital").raio,
                 orientacao: c.orientacao,
                 distancia_agua_m: c.distancia_agua_m, depth: -1, pai: None },
         candidatos.iter().collect())
    };
    // Demais assentamentos: grade sobre o mundo, melhor candidato de cada
    // celula respeitando espacamento da capital e dos ja escolhidos.
    // Sem candidato na celula, o preenchimento global completa a conta
    // com espacamento relaxado, nunca com transposicao.
    let distancia = |a: (f32, f32), b: (f32, f32)| {
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    };
    let espacamento = (info.mundo_m / 14.0).clamp(440.0, 560.0);
    let mut escolhidos: Vec<&Candidato> = Vec::new();
    let aceita = |c: &Candidato, escolhidos: &[&Candidato],
                  da_capital: f32, entre: f32, fracao_min: f64,
                  dist_agua_max: f32| -> bool {
        c.fracao_seca >= fracao_min && c.distancia_agua_m <= dist_agua_max
            && distancia((c.cx, c.cz), (capital.cx, capital.cz)) >= da_capital
            && escolhidos.iter().all(|o| {
                distancia((c.cx, c.cz), (o.cx, o.cz)) >= entre
            })
    };
    let lado_grade = (alvo as f32).sqrt().ceil() as usize;
    let celula_grade = info.mundo_m / lado_grade.max(1) as f32;
    // Candidatos separados por celula uma vez so, na ordem de nota
    // que ja traziam. Antes cada rodada varria a lista inteira para
    // cada celula: em mundo grande era o custo dominante do plano.
    let mut baldes: Vec<Vec<&Candidato>> =
        vec![Vec::new(); lado_grade * lado_grade];
    for c in &resto {
        let gi = (c.cx / celula_grade) as usize;
        let gj = (c.cz / celula_grade) as usize;
        if gi < lado_grade && gj < lado_grade {
            baldes[gj * lado_grade + gi].push(c);
        }
    }
    // Uma celula por vez, sempre a que fica mais longe do que ja foi
    // escolhido, com a nota desempatando: assentamento no mundo inteiro,
    // nao so na regiao de nota alta.
    let mut celulas_usadas: BTreeSet<(usize, usize)> = BTreeSet::new();
    while escolhidos.len() + 1 < alvo {
        let mut melhor: Option<(f64, (usize, usize), &Candidato)> = None;
        for gj in 0..lado_grade {
            for gi in 0..lado_grade {
                if celulas_usadas.contains(&(gi, gj)) {
                    continue;
                }
                // Entre os melhores da celula, vence quem combina nota,
                // distancia do que ja foi escolhido e terreno novo:
                // costa, rio, vale e montanha tambem ganham assentamento.
                let mut examinados = 0;
                for c in baldes[gj * lado_grade + gi].iter()
                    .filter(|c| aceita(c, &escolhidos, 640.0, espacamento,
                                       0.75, 800.0))
                {
                    examinados += 1;
                    if examinados > 40 {
                        break;
                    }
                    let longe = escolhidos.iter()
                        .map(|o| distancia((c.cx, c.cz), (o.cx, o.cz)))
                        .fold(distancia((c.cx, c.cz),
                                        (capital.cx, capital.cz)),
                              f32::min) as f64;
                    let terreno_novo = c.terreno != capital.terreno
                        && escolhidos.iter().all(|o| o.terreno != c.terreno);
                    let pontuacao = longe * 1.6 + c.nota * 18.0
                        + if terreno_novo { 150.0 } else { 0.0 };
                    if melhor.map(|(p, _, _)| pontuacao > p).unwrap_or(true) {
                        melhor = Some((pontuacao, (gi, gj), c));
                    }
                }
            }
        }
        let Some((_, celula, c)) = melhor else {
            break;
        };
        celulas_usadas.insert(celula);
        escolhidos.push(c);
    }
    for (da_capital, entre, fracao_min, dmax) in
        [(640.0, espacamento, 0.75, 800.0), (560.0, 400.0, 0.70, 1300.0),
         (480.0, 340.0, 0.65, f32::INFINITY)] {
        if escolhidos.len() + 1 >= alvo {
            break;
        }
        for c in &resto {
            if escolhidos.len() + 1 >= alvo {
                break;
            }
            if aceita(c, &escolhidos, da_capital, entre, fracao_min, dmax) {
                escolhidos.push(c);
            }
        }
    }
    // Tipo por nota: quem tem sitio melhor ganha assentamento maior,
    // com penalidade para sitio colado na capital.
    let nota_tipo = |c: &Candidato| {
        let d = distancia((c.cx, c.cz), (capital.cx, capital.cz)) as f64;
        c.nota - ((900.0 - d).max(0.0) / 900.0) * 0.8
    };
    escolhidos.sort_by(|a, b| nota_tipo(b).partial_cmp(&nota_tipo(a))
        .unwrap_or(std::cmp::Ordering::Equal));
    let mut planos: Vec<Plano> = vec![capital];
    for (i, c) in escolhidos.iter().enumerate() {
        let tipo = tipos.get(i + 1).copied().unwrap_or("povoado");
        planos.push(Plano { nome: String::new(), tipo, terreno: c.terreno,
                            cx: c.cx, cz: c.cz,
                            raio: Perfil::por_tipo(tipo).raio,
                            orientacao: c.orientacao,
                            distancia_agua_m: c.distancia_agua_m,
                            depth: -1, pai: None });
    }
    // Margem e espacamento final com o raio de verdade de cada tipo:
    // rebaixa quem nao cabe, descarta povoado que ainda conflita. A
    // capital manual fica onde foi forcada, mesmo perto da borda.
    let mut i = 1;
    while i < planos.len() {
        let margem = planos[i].raio + 6.0;
        let dentro = planos[i].cx >= margem && planos[i].cz >= margem
            && planos[i].cx <= info.mundo_m - margem
            && planos[i].cz <= info.mundo_m - margem;
        let conflita = planos.iter().enumerate().any(|(j, o)| {
            j != i && distancia((planos[i].cx, planos[i].cz), (o.cx, o.cz))
                < planos[i].raio + o.raio + 40.0
        });
        if dentro && !conflita {
            i += 1;
        } else if let Some(menor) = rebaixar(planos[i].tipo) {
            planos[i].tipo = menor;
            planos[i].raio = Perfil::por_tipo(menor).raio;
        } else {
            planos.remove(i);
        }
    }
    let mut usados = BTreeSet::new();
    for (i, plano) in planos.iter_mut().enumerate() {
        plano.nome = nome_assentamento(semente, i, &mut usados);
    }
    Ok(planos)
}

// Sitio de um assentamento: retalho fino e cota base mediana do terreno
// seco dentro do raio, nunca abaixo de mar mais 1,2 m.
fn montar_sitio(path: &Path, info: &std::sync::Arc<MundoInfo>,
                amostra: &std::sync::Arc<Amostra>, plano: &Plano,
                passo_min_m: f32)
    -> Result<Sitio, String> {
    let retalho = ler_retalho(path, info, plano.cx, plano.cz, plano.raio,
                              passo_min_m)?;
    let alcance = plano.raio.min(160.0);
    let mut alturas: Vec<f32> = Vec::new();
    for rj in 0..retalho.nz {
        for ri in 0..retalho.nx {
            let wx = retalho.x0 + ri as f32 * retalho.passo_m;
            let wz = retalho.z0 + rj as f32 * retalho.passo_m;
            if (wx - plano.cx).abs() > alcance
                || (wz - plano.cz).abs() > alcance {
                continue;
            }
            let k = rj * retalho.nx + ri;
            if retalho.mascara[k] == 1 && retalho.altura[k] > info.mar_m
                && retalho.agua[k] <= retalho.altura[k] + 0.05 {
                alturas.push(retalho.altura[k]);
            }
        }
    }
    alturas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mediana = if alturas.is_empty() {
        info.mar_m + 2.0
    } else {
        alturas[alturas.len() / 2]
    };
    let cota = mediana.max(info.mar_m + 1.2);
    Ok(Sitio { centro_x: plano.cx, centro_z: plano.cz, cota,
               mundo: info.clone(), amostra: amostra.clone(), retalho })
}


// Caminho do corrego ate a fonte do Enki: Dijkstra na grade amostrada
// do fim do canal ate agua de verdade (agua sobre o terreno, mar ou
// rio forte), custo por distancia, subida e rio atravessado. Devolve
// polilinha em coordenadas do mundo, simplificada, ou vazio se a
// fonte esta longe demais para um corrego honesto.
fn caminho_agua(info: &MundoInfo, amostra: &Amostra,
                inicio: (f32, f32), plano: &Plano) -> Vec<(f32, f32)> {
    let sn = amostra.sn;
    let cel = amostra.celula;
    let fonte = |k: usize| amostra.agua[k] > amostra.altura[k] + 0.05
        || amostra.altura[k] < info.mar_m || amostra.rio[k] > 0.30;
    let si = ((inicio.0 / cel).round() as i64).clamp(0, sn as i64 - 1) as usize;
    let sj = ((inicio.1 / cel).round() as i64).clamp(0, sn as i64 - 1) as usize;
    let origem = sj * sn + si;
    if fonte(origem) {
        return vec![inicio];
    }
    let limite = 1600.0f32;
    let mut custo = vec![f32::INFINITY; sn * sn];
    let mut pai = vec![usize::MAX; sn * sn];
    custo[origem] = 0.0;
    // Heap binario com desempate pelo indice do no: a varredura do
    // minimo na fila inteira era quadratica no raio de busca e
    // dominava o corrego em grade amostrada grande.
    let mut fila: BinaryHeap<ItemFila> = BinaryHeap::new();
    fila.push(ItemFila { custo: 0.0, no: origem });
    let mut destino = usize::MAX;
    while let Some(item) = fila.pop() {
        let k = item.no;
        if item.custo > custo[k] + 0.001 {
            continue;
        }
        if fonte(k) {
            destino = k;
            break;
        }
        if custo[k] > limite {
            continue;
        }
        let (i, j) = (k % sn, k / sn);
        for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1),
                         (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (ni, nj) = (i as i64 + di, j as i64 + dj);
            if ni < 0 || nj < 0 || ni >= sn as i64 || nj >= sn as i64 {
                continue;
            }
            let nk = nj as usize * sn + ni as usize;
            let passo = cel * if di != 0 && dj != 0 {
                std::f32::consts::SQRT_2
            } else { 1.0 };
            let subida = (amostra.altura[nk] - amostra.altura[k]).max(0.0);
            // Nao atravessa a propria cidade para achar o rio do
            // outro lado: dentro do raio o custo explode, o corrego
            // sai para fora e contorna.
            let (wx, wz) = ((nk % sn) as f32 * cel,
                            (nk / sn) as f32 * cel);
            let dentro = (wx - plano.cx).hypot(wz - plano.cz)
                < plano.raio + 16.0;
            let novo = custo[k] + passo * (1.0 + subida * 0.35)
                + amostra.rio[nk] * 6.0
                + if dentro { 60.0 } else { 0.0 };
            if novo < custo[nk] && novo <= limite {
                custo[nk] = novo;
                pai[nk] = k;
                fila.push(ItemFila { custo: novo, no: nk });
            }
        }
    }
    if destino == usize::MAX {
        return Vec::new();
    }
    let mut caminho = vec![destino];
    let mut k = destino;
    while k != origem {
        k = pai[k];
        if k == usize::MAX {
            return Vec::new();
        }
        caminho.push(k);
    }
    caminho.reverse();
    let mut pontos: Vec<(f32, f32)> = vec![inicio];
    for (n, &k) in caminho.iter().enumerate() {
        let pt = ((k % sn) as f32 * cel, (k / sn) as f32 * cel);
        let ultimo = *pontos.last().unwrap();
        if n + 1 == caminho.len()
            || (pt.0 - ultimo.0).hypot(pt.1 - ultimo.1) >= 28.0 {
            pontos.push(pt);
        }
    }
    pontos
}
// Corregos de um assentamento com canal: das duas pontas do canal
// interno ate a fonte do Enki, convertidos para coordenadas locais
// pre-transformacao invertendo escala e rotacao da forma.
fn corregos_do_plano(info: &MundoInfo, amostra: &Amostra, plano: &Plano,
                     forma: (f32, f32, f32, f32)) -> Vec<Vec<(f32, f32)>> {
    if !Perfil::por_tipo(plano.tipo).canal {
        return Vec::new();
    }
    let (sx, sz, rot, _) = forma;
    let (cos, sin) = (rot.cos(), rot.sin());
    let para_mundo = |x: f32, z: f32| {
        let (x, z) = (x * sx, z * sz);
        (plano.cx + cos * x - sin * z, plano.cz + sin * x + cos * z)
    };
    let para_local = |wx: f32, wz: f32| {
        let (dx, dz) = (wx - plano.cx, wz - plano.cz);
        ((cos * dx + sin * dz) / sx, (-sin * dx + cos * dz) / sz)
    };
    let mut saida = Vec::new();
    let perfil = Perfil::por_tipo(plano.tipo);
    for ponta in [-perfil.meia - 24.0, perfil.meia + 24.0] {
        let inicio_mundo = para_mundo(ponta, perfil.canal_z());
        let caminho = caminho_agua(info, amostra, inicio_mundo, plano);
        if caminho.len() >= 2 {
            let mut local: Vec<(f32, f32)> = vec![(ponta, perfil.canal_z())];
            for pt in caminho.into_iter().skip(1) {
                local.push(para_local(pt.0, pt.1));
            }
            saida.push(local);
        }
    }
    saida
}

// Forma do assentamento pelo terreno: costa, rio e vale alongam ao longo
// da curva de nivel, montanha compacta e mais alta, planicie redonda com
// rotacao da semente. Capital fica redonda e sem rotacao, como sempre.
fn forma_assentamento(plano: &Plano, semente: u64, indice: usize)
    -> (f32, f32, f32, f32) {
    if plano.tipo == "capital" && !matches!(plano.terreno, "costa" | "rio" | "vale") {
        return (1.0, 1.0, 0.0, 1.0);
    }
    let mut rng = Rng(splitmix(semente
        ^ (indice as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ 0x666f726d61));
    match plano.terreno {
        "costa" | "rio" => (1.32, 0.80, plano.orientacao, 1.0),
        "vale" => (1.28, 0.85, plano.orientacao, 1.0),
        "montanha" => (0.84, 0.84, rng.f() * std::f32::consts::TAU, 1.28),
        _ => (1.0, 1.0, rng.f() * std::f32::consts::TAU, 1.0),
    }
}
fn transformar(mesh: &mut Mesh, plano: &Plano, cota: f32,
               forma: (f32, f32, f32, f32)) {
    let (sx, sz, rot, altura) = forma;
    let (cos, sin) = (rot.cos(), rot.sin());
    for v in &mut mesh.v {
        let (x, z) = (v[0] * sx, v[2] * sz);
        v[0] = plano.cx + cos * x - sin * z;
        v[2] = plano.cz + sin * x + cos * z;
        if v[1] > cota {
            v[1] = cota + (v[1] - cota) * altura;
        }
    }
}

// Rede de caminhos entre assentamentos: crescimento em raiz a partir
// da capital. Depth comeca -1 em todo assentamento fora da rede e so
// quem esta em -1 pode ser ligado; ao ligar, depth vira o do tronco
// pai mais um. Cada rodada roda Dijkstra multissource a partir de
// todos os nos ja na rede, entao ramal novo nasce do tronco existente
// onde sair mais barato, nao de uma reta cidade a cidade. Custo sobe
// com declive, rio e agua, e ruido deterministico pequeno quebra a
// reta de grade sem virar labirinto. Ligacao extra so entre vilas e
// menores proximas, caminho simples, sem mudar depth.
#[derive(Clone)]
struct PonteRede {
    centro:(f32,f32), dimensao:PonteEstrutural,
}
#[derive(Clone)]
struct CaminhoRede {
    de:usize, para:usize, depth:i32, classe:&'static str,
    largura:f32, elaborado:bool, extra:bool,
    pontos:Vec<(f32,f32)>, comprimento_m:f32,
    pontes:Vec<PonteRede>,
}
impl Amostra {
    fn campo_mundo(&self,campo:&[f32],wx:f32,wz:f32)->f32 {
        bilinear(campo,self.sn,self.sn,wx/self.celula,wz/self.celula)
    }
    fn altura_mundo(&self,wx:f32,wz:f32)->f32 { self.campo_mundo(&self.altura,wx,wz) }
    fn agua_mundo(&self,wx:f32,wz:f32)->f32 { self.campo_mundo(&self.agua,wx,wz) }
    fn mascara_mundo(&self,wx:f32,wz:f32)->u8 {
        let i=((wx/self.celula).round() as i64).clamp(0,self.sn as i64-1) as usize;
        let j=((wz/self.celula).round() as i64).clamp(0,self.sn as i64-1) as usize;
        self.mascara[j*self.sn+i]
    }
    // Superficie de agua de verdade para ponte: campo de rio sozinho
    // e varzea e margem, caminho passa em fita; ponte nasce onde ha
    // agua sobre o terreno, mar ou fora da forma do mundo.
    fn agua_superficie(&self,info:&MundoInfo,wx:f32,wz:f32)->bool {
        self.mascara_mundo(wx,wz)==0
            || self.altura_mundo(wx,wz)<info.mar_m+0.05
            || self.agua_mundo(wx,wz)>self.altura_mundo(wx,wz)+0.12
    }
}
fn posto_assentamento(tipo:&str)->i32 {
    match tipo {"capital"=>0,"cidade"=>1,"vila"=>2,"aldeia"=>3,_=>4}
}
struct GradeCaminho {
    n:usize, celula:f32,
    // Campos amostrados nos nos da grade uma vez so: cada Dijkstra
    // da rede lia altura, agua, rio e mascara por vizinho expandido,
    // e a mascara ainda era convertida inteira a cada ligacao.
    altura:Vec<f32>, agua:Vec<f32>, rio:Vec<f32>, mascara:Vec<f32>,
}
impl GradeCaminho {
    fn nova(info:&MundoInfo,amostra:&Amostra,lado:usize)->GradeCaminho {
        let passo=((amostra.sn+lado-1)/lado).max(1);
        let n=(amostra.sn-1)/passo+1;
        let amostrar=|campo:&[f32]|->Vec<f32>{
            let mut saida=Vec::with_capacity(n*n);
            for j in 0..n { for i in 0..n {
                saida.push(campo[(j*passo).min(amostra.sn-1)*amostra.sn
                    +(i*passo).min(amostra.sn-1)]);
            }}
            saida
        };
        let mascara_f32:Vec<f32>=amostra.mascara.iter()
            .map(|v|*v as f32).collect();
        GradeCaminho{n,celula:info.mundo_m/(n-1).max(1) as f32,
            altura:amostrar(&amostra.altura),agua:amostrar(&amostra.agua),
            rio:amostrar(&amostra.rio),mascara:amostrar(&mascara_f32)}
    }
    fn no(&self,wx:f32,wz:f32)->usize {
        let i=((wx/self.celula).round() as i64).clamp(0,self.n as i64-1) as usize;
        let j=((wz/self.celula).round() as i64).clamp(0,self.n as i64-1) as usize;
        j*self.n+i
    }
    fn ponto(&self,k:usize)->(f32,f32) {
        ((k%self.n) as f32*self.celula,(k/self.n) as f32*self.celula)
    }
    // Mascara de pegada por no: bit do assentamento cuja pegada
    // cobre o no. Calculada uma vez para a rede inteira, no lugar
    // de varrer todos os planos a cada vizinho expandido.
    fn mascara_pegadas(&self,planos:&[Plano])->Vec<u32> {
        let mut mascara=vec![0u32;self.n*self.n];
        for (idx,p) in planos.iter().enumerate().take(32) {
            let raio=p.raio*0.86;
            let i0=(((p.cx-raio)/self.celula).floor() as i64)
                .clamp(0,self.n as i64-1) as usize;
            let i1=(((p.cx+raio)/self.celula).ceil() as i64)
                .clamp(0,self.n as i64-1) as usize;
            let j0=(((p.cz-raio)/self.celula).floor() as i64)
                .clamp(0,self.n as i64-1) as usize;
            let j1=(((p.cz+raio)/self.celula).ceil() as i64)
                .clamp(0,self.n as i64-1) as usize;
            for j in j0..=j1 { for i in i0..=i1 {
                let (wx,wz)=self.ponto(j*self.n+i);
                if (wx-p.cx).hypot(wz-p.cz)<raio {
                    mascara[j*self.n+i]|=1u32<<idx;
                }
            }}
        }
        mascara
    }
}
#[derive(Clone, Copy)]
struct ItemFila { custo:f32, no:usize }
impl PartialEq for ItemFila { fn eq(&self,outro:&Self)->bool { self.no==outro.no } }
impl Eq for ItemFila {}
impl PartialOrd for ItemFila {
    fn partial_cmp(&self,outro:&Self)->Option<Ordering> { Some(self.cmp(outro)) }
}
impl Ord for ItemFila {
    fn cmp(&self,outro:&Self)->Ordering {
        outro.custo.partial_cmp(&self.custo).unwrap_or(Ordering::Equal)
            .then_with(|| outro.no.cmp(&self.no))
    }
}
// Dijkstra de varias fontes ate qualquer alvo. Fontes carregam depth
// e dono do tronco. Devolve alvo, custo, nos do caminho da fonte ao
// alvo e a fonte vencedora.
fn dijkstra_rede(info:&MundoInfo,grade:&GradeCaminho,
                 fontes:&[(usize,i32,usize)],alvos:&BTreeSet<usize>,
                 planos:&[Plano],pegadas:&[u32],semente:u64,
                 rede:&BTreeSet<usize>)
    -> Option<(usize,f32,Vec<usize>,usize,i32,usize)> {
    let total=grade.n*grade.n;
    let mut custo=vec![f32::INFINITY;total];
    let mut pai=vec![usize::MAX;total];
    let mut fonte_de=vec![usize::MAX;total];
    let mut depth_de=vec![-1i32;total];
    let mut dono_de=vec![usize::MAX;total];
    // Pegada de alvo nao penaliza: caminho tem que entrar nela.
    let mut permitidos=0u32;
    for (idx,p) in planos.iter().enumerate().take(32) {
        if alvos.contains(&grade.no(p.cx,p.cz)) {
            permitidos|=1u32<<idx;
        }
    }
    let mut fila=BinaryHeap::new();
    for &(no,depth,dono) in fontes {
        if 0.0<custo[no] {
            custo[no]=0.0; fonte_de[no]=no; depth_de[no]=depth; dono_de[no]=dono;
            fila.push(ItemFila{custo:0.0,no});
        }
    }
    let mut alvo_final=usize::MAX;
    while let Some(item)=fila.pop() {
        let k=item.no;
        if item.custo>custo[k]+0.001 { continue; }
        if alvos.contains(&k) && pai[k]!=usize::MAX {
            alvo_final=k; break;
        }
        let (i,j)=((k%grade.n) as i64,(k/grade.n) as i64);
        let h0=grade.altura[k];
        for (di,dj) in [(1i64,0i64),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)] {
            let (ni,nj)=(i+di,j+dj);
            if ni<0||nj<0||ni>=grade.n as i64||nj>=grade.n as i64 { continue; }
            let nk=nj as usize*grade.n+ni as usize;
            let passo=grade.celula*if di!=0&&dj!=0{std::f32::consts::SQRT_2}else{1.0};
            let h1=grade.altura[nk];
            let declive=((h1-h0).abs()/passo).min(2.0);
            let agua=grade.agua[nk];
            let rio=grade.rio[nk];
            let mascara=grade.mascara[nk];
            let molhado=mascara<0.5||h1<info.mar_m+0.15||agua>h1+0.12||rio>0.30;
            // Atravessar outro assentamento custa caro: caminho
            // contorna pegada alheia em vez de cortar rua e casa.
            let dono=dono_de[k];
            let dentro_outro=pegadas[nk] & !permitidos
                & !(if dono<32 {1u32<<dono} else {0}) != 0;
            let ruido=((splitmix(semente^(nk as u64).wrapping_mul(0x9e3779b97f4a7c15))>>40) as f32
                /(1u64<<24) as f32)*0.10;
            let mut multiplicador=1.0+ruido+declive*7.0+rio*2.5;
            if molhado { multiplicador+=17.0; }
            if mascara<0.5 { multiplicador+=55.0; }
            if dentro_outro { multiplicador+=24.0; }
            if rede.contains(&nk) { multiplicador*=0.30; }
            let novo=custo[k]+passo*multiplicador;
            if novo+0.001<custo[nk] {
                custo[nk]=novo; pai[nk]=k;
                fonte_de[nk]=fonte_de[k]; depth_de[nk]=depth_de[k]; dono_de[nk]=dono_de[k];
                fila.push(ItemFila{custo:novo,no:nk});
            }
        }
    }
    if alvo_final==usize::MAX { return None; }
    let mut nos=vec![alvo_final]; let mut k=alvo_final;
    while pai[k]!=usize::MAX { k=pai[k]; nos.push(k); }
    nos.reverse();
    Some((alvo_final,custo[alvo_final],nos,fonte_de[alvo_final],
          depth_de[alvo_final],dono_de[alvo_final]))
}
fn simplificar_pontos(pontos:&[(f32,f32)],epsilon:f32)->Vec<(f32,f32)> {
    if pontos.len()<=2 { return pontos.to_vec(); }
    let (a,b)=(pontos[0],pontos[pontos.len()-1]);
    let (vx,vz)=(b.0-a.0,b.1-a.1);
    let comp=(vx*vx+vz*vz).sqrt().max(1.0);
    let mut maior=0.0f32; let mut indice=0usize;
    for (i,p) in pontos.iter().enumerate().skip(1).take(pontos.len()-2) {
        let d=((p.0-a.0)*vz-(p.1-a.1)*vx).abs()/comp;
        if d>maior { maior=d; indice=i; }
    }
    if maior<=epsilon { return vec![a,b]; }
    let mut esquerda=simplificar_pontos(&pontos[..=indice],epsilon);
    let direita=simplificar_pontos(&pontos[indice..],epsilon);
    esquerda.extend(direita.into_iter().skip(1));
    esquerda
}
fn classe_caminho(de:&Plano,para:&Plano,depth:i32,extra:bool)
    -> (&'static str,f32,bool) {
    let posto=posto_assentamento(de.tipo).min(posto_assentamento(para.tipo));
    if extra {
        ("trilha_vilas",4.2,false)
    } else if posto<=1||depth<=1 {
        ("estrada_central",8.6,true)
    } else if posto==2 {
        ("caminho_vila",5.6,false)
    } else {
        ("trilha",3.8,false)
    }
}
fn rede_caminhos(info:&MundoInfo,amostra:&Amostra,planos:&mut [Plano],
                 semente:u64,grade_lado:usize)->Vec<CaminhoRede> {
    if planos.len()<=1 {
        if !planos.is_empty() { planos[0].depth=0; }
        return Vec::new();
    }
    let grade=GradeCaminho::nova(info,amostra,grade_lado);
    let pegadas=grade.mascara_pegadas(planos);
    for p in planos.iter_mut() { p.depth = -1; p.pai=None; }
    planos[0].depth=0;
    // Rede nasce no centro da capital e cresce como raiz.
    let mut rede:BTreeSet<usize>=BTreeSet::new();
    let mut fontes:Vec<(usize,i32,usize)>=Vec::new();
    let centro_capital=grade.no(planos[0].cx,planos[0].cz);
    rede.insert(centro_capital); fontes.push((centro_capital,0,0));
    let mut caminhos:Vec<CaminhoRede>=Vec::new();
    while planos.iter().any(|p|p.depth==-1) {
        // Tronco que ja passou pelo centro de um depth -1 liga ele
        // direto. Sem isto o Dijkstra via o alvo como fonte de custo
        // zero sem pai, nunca aceitava e o assentamento ficava fora
        // da rede para sempre.
        let ja_no_tronco=planos.iter().enumerate()
            .find(|(_,p)|p.depth==-1
                && rede.contains(&grade.no(p.cx,p.cz)))
            .map(|(indice,p)|{
                let no=grade.no(p.cx,p.cz);
                let (_,depth,dono)=fontes.iter()
                    .find(|(fonte,_,_)|*fonte==no).copied()
                    .unwrap_or((no,0,0));
                (indice,no,depth,dono)
            });
        if let Some((indice,no,depth_pai,dono))=ja_no_tronco {
            planos[indice].depth=depth_pai+1;
            planos[indice].pai=Some(dono);
            let (classe,largura,elaborado)=classe_caminho(
                &planos[dono],&planos[indice],planos[indice].depth,false);
            let pontos=vec![grade.ponto(no),
                            (planos[indice].cx,planos[indice].cz)];
            let comprimento=pontos.windows(2)
                .map(|w|(w[1].0-w[0].0).hypot(w[1].1-w[0].1)).sum();
            caminhos.push(CaminhoRede{de:dono,para:indice,
                depth:planos[indice].depth,classe,largura,elaborado,
                extra:false,pontos,comprimento_m:comprimento,
                pontes:Vec::new()});
            continue;
        }
        // So depth -1 entra: quem ja ligou vira tronco, nao alvo.
        let alvos:BTreeSet<usize>=planos.iter().filter(|p|p.depth==-1)
            .map(|p|grade.no(p.cx,p.cz)).collect();
        let Some((alvo,_custo,nos,_fonte,depth_pai,dono))=
            dijkstra_rede(info,&grade,&fontes,&alvos,planos,&pegadas,
                          semente,&rede)
        else { break; };
        let Some(indice)=planos.iter().position(|p|p.depth==-1
            && grade.no(p.cx,p.cz)==alvo) else { break; };
        planos[indice].depth=depth_pai+1;
        planos[indice].pai=Some(dono);
        let (classe,largura,elaborado)=classe_caminho(
            &planos[dono],&planos[indice],planos[indice].depth,false);
        let brutos:Vec<(f32,f32)>=nos.iter().map(|k|grade.ponto(*k)).collect();
        let mut pontos=simplificar_pontos(&brutos,grade.celula*0.72);
        // Pontas exatas nos centros: geometria recorta a pegada,
        // manifesto e mapa mostram a ligacao inteira.
        if let Some(p)=pontos.first_mut() { *p=(planos[dono].cx,planos[dono].cz); }
        // Se a fonte foi um no do tronco, a primeira ponta e esse no,
        // nao o centro do dono: ramal nasce da raiz, nao da praca.
        if brutos.len()>1 {
            let fonte_ponto=brutos[0];
            if (fonte_ponto.0-planos[dono].cx).hypot(fonte_ponto.1-planos[dono].cz)
                > planos[dono].raio {
                pontos[0]=fonte_ponto;
            }
        }
        if let Some(p)=pontos.last_mut() { *p=(planos[indice].cx,planos[indice].cz); }
        let comprimento=pontos.windows(2)
            .map(|w|(w[1].0-w[0].0).hypot(w[1].1-w[0].1)).sum();
        caminhos.push(CaminhoRede{de:dono,para:indice,depth:planos[indice].depth,
            classe,largura,elaborado,extra:false,pontos,
            comprimento_m:comprimento,pontes:Vec::new()});
        for &no in &nos {
            if rede.insert(no) {
                fontes.push((no,planos[indice].depth,indice));
            }
        }
    }
    // Ramal simples entre vilas e menores proximas: no maximo um
    // extra por assentamento, sem trocar depth nem virar malha.
    let espacamento=(info.mundo_m/14.0).clamp(440.0,560.0);
    let mut pares:Vec<(f32,usize,usize)>=Vec::new();
    for i in 0..planos.len() { for j in i+1..planos.len() {
        if posto_assentamento(planos[i].tipo)<2
            || posto_assentamento(planos[j].tipo)<2 { continue; }
        if caminhos.iter().any(|c|(c.de==i&&c.para==j)||(c.de==j&&c.para==i)) {
            continue;
        }
        let d=(planos[i].cx-planos[j].cx).hypot(planos[i].cz-planos[j].cz);
        if d<espacamento*1.55 { pares.push((d,i,j)); }
    }}
    pares.sort_by(|a,b|a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    let mut extras_por=vec![0usize;planos.len()];
    for (_d,i,j) in pares {
        if extras_por[i]>=1||extras_por[j]>=1 { continue; }
        let fonte=grade.no(planos[i].cx,planos[i].cz);
        let alvo=grade.no(planos[j].cx,planos[j].cz);
        let alvos:BTreeSet<usize>=[alvo].into_iter().collect();
        let Some((_a,_c,nos,_f,_depth,_dono))=dijkstra_rede(
            info,&grade,&[(fonte,planos[i].depth,i)],&alvos,
            planos,&pegadas,semente^0x6578747261,&rede) else { continue; };
        let sobre_rede=nos.iter().filter(|k|rede.contains(k)).count();
        if sobre_rede*100>nos.len()*55 { continue; }
        let brutos:Vec<(f32,f32)>=nos.iter().map(|k|grade.ponto(*k)).collect();
        let mut pontos=simplificar_pontos(&brutos,grade.celula*0.72);
        if let Some(p)=pontos.first_mut() { *p=(planos[i].cx,planos[i].cz); }
        if let Some(p)=pontos.last_mut() { *p=(planos[j].cx,planos[j].cz); }
        let (classe,largura,elaborado)=classe_caminho(&planos[i],&planos[j],planos[j].depth,true);
        let comprimento=pontos.windows(2)
            .map(|w|(w[1].0-w[0].0).hypot(w[1].1-w[0].1)).sum();
        caminhos.push(CaminhoRede{de:i,para:j,depth:planos[j].depth,
            classe,largura,elaborado,extra:true,pontos,
            comprimento_m:comprimento,pontes:Vec::new()});
        extras_por[i]+=1; extras_por[j]+=1;
        for &no in &nos { rede.insert(no); }
    }
    caminhos
}
// Geometria da rede: fita seguindo o terreno, meio-fio e poste no
// trecho central elaborado, ponte estrutural onde a polilinha cruza
// agua. Dentro da pegada de assentamento a rua interna ja existe,
// entao o trecho recorta e nao cobre casa nem praca.
fn desenhar_rede(info:&MundoInfo,amostra:&Amostra,planos:&[Plano],
                 caminhos:&mut [CaminhoRede],lod:u8)
    -> (Vec<(String,Mesh)>,Vec<ZonaLimpeza>) {
    let mut grupos=Vec::new(); let mut zonas=Vec::new();
    let dentro_pegada=|x:f32,z:f32| planos.iter().any(|p| {
        let perfil=Perfil::por_tipo(p.tipo);
        let limite=if perfil.muralha{perfil.meia+26.0}else{p.raio*0.84};
        (x-p.cx).hypot(z-p.cz)<limite
    });
    for caminho in caminhos.iter_mut() {
        let mut m=Mesh::default();
        // Reamostra a polilinha a cada 16 m para a fita seguir o
        // terreno e a deteccao de agua nao pular rio estreito.
        let mut amostras:Vec<(f32,f32)>=Vec::new();
        for trecho in caminho.pontos.windows(2) {
            let (a,b)=(trecho[0],trecho[1]);
            let comp=(b.0-a.0).hypot(b.1-a.1);
            let passos=(comp/16.0).ceil().max(1.0) as usize;
            for i in 0..passos {
                let t=i as f32/passos as f32;
                amostras.push((a.0+(b.0-a.0)*t,a.1+(b.1-a.1)*t));
            }
        }
        if let Some(p)=caminho.pontos.last() { amostras.push(*p); }
        if amostras.len()<2 { continue; }
        for trecho in amostras.windows(2) {
            zonas.push(ZonaLimpeza::Segmento{x0:trecho[0].0,z0:trecho[0].1,
                x1:trecho[1].0,z1:trecho[1].1,largura:caminho.largura+5.0});
        }
        let molhado:Vec<bool>=amostras.iter()
            .map(|p|amostra.agua_superficie(info,p.0,p.1)).collect();
        let mut i=0usize;
        while i+1<amostras.len() {
            if molhado[i]||molhado[i+1] {
                // Trecho molhado inteiro vira uma ponte entre margens
                // secas, expandindo um passo para cada lado.
                let inicio=i.saturating_sub(1);
                let mut fim=i+1;
                while fim+1<amostras.len()&&(molhado[fim]||molhado[fim+1]) {
                    fim+=1;
                }
                let fim=(fim+1).min(amostras.len()-1);
                let (a,b)=(amostras[inicio],amostras[fim]);
                if !dentro_pegada((a.0+b.0)/2.0,(a.1+b.1)/2.0)
                    || caminho.elaborado {
                    let agua_max=amostras[inicio..=fim].iter()
                        .map(|p|amostra.agua_mundo(p.0,p.1)
                            .max(info.mar_m)).fold(f32::MIN,f32::max);
                    let cota=(amostra.altura_mundo(a.0,a.1)+0.25)
                        .max(amostra.altura_mundo(b.0,b.1)+0.25)
                        .max(agua_max+2.1);
                    let leito=|x:f32,z:f32| amostra.altura_mundo(x,z);
                    let dim=ponte_caminho(&mut m,a,b,caminho.largura,cota,
                        caminho.elaborado,lod,&leito);
                    if lod==0 {
                        caminho.pontes.push(PonteRede{
                            centro:((a.0+b.0)/2.0,(a.1+b.1)/2.0),dimensao:dim});
                    }
                }
                i=fim;
                continue;
            }
            let (a,b)=(amostras[i],amostras[i+1]);
            let meio=((a.0+b.0)/2.0,(a.1+b.1)/2.0);
            if !dentro_pegada(meio.0,meio.1) {
                let dx=b.0-a.0; let dz=b.1-a.1;
                let comp=(dx*dx+dz*dz).sqrt().max(0.001);
                let eixo=(dx/comp,dz/comp); let perp=(-eixo.1,eixo.0);
                let meia=caminho.largura/2.0;
                let canto=|p:(f32,f32),desloc:f32,extra:f32| {
                    let x=p.0+perp.0*desloc; let z=p.1+perp.1*desloc;
                    [x,amostra.altura_mundo(x,z)+extra,z]
                };
                m.quad(canto(a,-meia,0.22),canto(b,-meia,0.22),
                       canto(b,meia,0.22),canto(a,meia,0.22),
                       if caminho.elaborado{Mat::Pedra}else{Mat::Rua});
                if caminho.elaborado&&lod==0 {
                    for lado in [-meia-0.28,meia+0.28] {
                        m.quad(canto(a,lado-0.24,0.34),canto(b,lado-0.24,0.34),
                               canto(b,lado+0.24,0.34),canto(a,lado+0.24,0.34),
                               Mat::Pedra);
                    }
                    // Poste elaborado perto do centro da rede.
                    let capital=&planos[0];
                    if i%3==0&&(meio.0-capital.cx).hypot(meio.1-capital.cz)<950.0 {
                        for lado in [-meia-1.1,meia+1.1] {
                            let x=meio.0+perp.0*lado; let z=meio.1+perp.1*lado;
                            let y=amostra.altura_mundo(x,z);
                            caixa_orientada(&mut m,(x,z),eixo,0.34,0.34,y,y+2.9,Mat::Madeira);
                            caixa_orientada(&mut m,(x,z),eixo,0.72,0.72,y+2.9,y+3.45,Mat::Ouro);
                            m.conta("poste_estrada_central");
                        }
                    }
                }
            }
            i+=1;
        }
        let grupo=format!("caminho_{}_{}_depth{}{}",caminho.de,caminho.para,
            caminho.depth,if caminho.extra{"_extra"}else{""});
        grupos.push((grupo,m));
    }
    (grupos,zonas)
}

// Mundo fixture pequeno no formato real, para validar sem depender de um
// enki.bin de verdade: planicie, morro, lago, mar ao sul e rio atravessando.
// Quem gera e o proprio binario, sem Python no motor.
fn gerar_fixture(path: &Path) -> Result<(), String> {
    let n = 513usize;
    let mundo_m = 4096.0f32;
    let mar_m = 0.0f32;
    let celula = mundo_m / (n as f32 - 1.0);
    let nn = n * n;
    let (mut altura, mut agua, mut rio, mut temp, mut umid) = (
        vec![0f32; nn], vec![0f32; nn], vec![0f32; nn],
        vec![0f32; nn], vec![0f32; nn]);
    let mut cor = vec![0u8; nn * 3];
    let mut mascara = vec![0u8; nn];
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (i as f32 * celula, j as f32 * celula);
            let (nx, nz) = (x / mundo_m, z / mundo_m);
            let mut h = 16.0 + 3.0 * (x * 0.0011).sin() * (z * 0.0009).cos()
                + 2.0 * (x * 0.0004 + z * 0.0006).sin();
            let morro = |cx: f32, cz: f32, amp: f32, sigma: f32| {
                let d2 = (x - cx).powi(2) + (z - cz).powi(2);
                amp * (-d2 / (2.0 * sigma * sigma)).exp()
            };
            h += morro(0.24 * mundo_m, 0.76 * mundo_m, 95.0, 620.0);
            h += morro(0.86 * mundo_m, 0.88 * mundo_m, 55.0, 480.0);
            h += morro(0.78 * mundo_m, 0.22 * mundo_m, -30.0, 560.0);
            if nz < 0.10 {
                let t = (nz / 0.10).clamp(0.0, 1.0);
                h = -7.0 * (1.0 - t) + h * t;
            }
            let x_rio = mundo_m * (0.62 + 0.07 * (z * 0.0016).sin());
            let d_rio = (x - x_rio).abs();
            let r = (-(d_rio / 46.0).powi(2)).exp().clamp(0.0, 1.0);
            if h > 2.0 { h -= r * 5.0; }
            let k = j * n + i;
            altura[k] = h;
            rio[k] = r;
            agua[k] = if h < mar_m {
                mar_m
            } else if r > 0.25 {
                h + 0.5
            } else {
                mar_m
            };
            temp[k] = (0.74 - 0.34 * nz - h.max(0.0) / 650.0).clamp(0.0, 1.0);
            umid[k] = (0.42 + 0.35 * r
                + 0.25 * (-(((x - 0.78 * mundo_m).powi(2)
                    + (z - 0.22 * mundo_m).powi(2)) / (2.0 * 700.0f32.powi(2)))).exp())
                .clamp(0.0, 1.0);
            let elipse = ((nx - 0.5) / 0.495).powi(2) + ((nz - 0.5) / 0.495).powi(2);
            mascara[k] = if elipse <= 1.0 { 1 } else { 0 };
            let c: [u8; 3] = if mascara[k] == 0 {
                [30, 40, 60]
            } else if agua[k] > h + 0.05 || h < mar_m {
                [36, 120, 200]
            } else if h > 80.0 {
                [150, 145, 140]
            } else if h > 40.0 {
                [120, 140, 80]
            } else {
                [92, 170, 82]
            };
            cor[k * 3..k * 3 + 3].copy_from_slice(&c);
        }
    }
    if let Some(pai) = path.parent() {
        if !pai.as_os_str().is_empty() {
            fs::create_dir_all(pai)
                .map_err(|e| format!("nao consegui criar {}: {e}", pai.display()))?;
        }
    }
    let mut f = BufWriter::new(File::create(path)
        .map_err(|e| format!("nao consegui criar {}: {e}", path.display()))?);
    let escrever = |f: &mut BufWriter<File>, bytes: &[u8]| -> Result<(), String> {
        f.write_all(bytes).map_err(|e| format!("escrita da fixture falhou: {e}"))
    };
    escrever(&mut f, b"TMNKWRLD")?;
    escrever(&mut f, &2u32.to_le_bytes())?;
    escrever(&mut f, &splitmix(0x6d617264756b).to_le_bytes())?;
    escrever(&mut f, &(n as u64).to_le_bytes())?;
    escrever(&mut f, &mundo_m.to_le_bytes())?;
    escrever(&mut f, &mar_m.to_le_bytes())?;
    for campo in [&altura, &agua, &rio, &temp, &umid] {
        for v in campo {
            escrever(&mut f, &v.to_le_bytes())?;
        }
    }
    escrever(&mut f, &cor)?;
    escrever(&mut f, &mascara)?;
    f.flush().map_err(|e| format!("escrita da fixture falhou: {e}"))?;
    eprintln!("fixture do Enki em {} grade {n} lado {mundo_m:.0} m", path.display());
    Ok(())
}
fn faixa_rua_y(m:&mut Mesh,x0:f32,z0:f32,x1:f32,z1:f32,largura:f32,mat:Mat,extra:f32,ctx:&Contexto) {
    // Fita de rua segmentada seguindo o terreno, um palmo acima do chao.
    let comprimento=((x1-x0).powi(2)+(z1-z0).powi(2)).sqrt();
    let passos=(comprimento/8.0).ceil() as i32;
    let (dx,dz)=((x1-x0)/comprimento,(z1-z0)/comprimento);
    let (px,pz)=(-dz*largura/2.0,dx*largura/2.0);
    for i in 0..passos {
        let t0=i as f32/passos as f32; let t1=(i+1) as f32/passos as f32;
        let (ax,az)=(x0+(x1-x0)*t0,z0+(z1-z0)*t0);
        let (bx,bz)=(x0+(x1-x0)*t1,z0+(z1-z0)*t1);
        let y=|x:f32,z:f32| altura_terreno(x,z,ctx) as f32+extra;
        m.quad([ax-px,y(ax-px,az-pz),az-pz],[bx-px,y(bx-px,bz-pz),bz-pz],
               [bx+px,y(bx+px,bz+pz),bz+pz],[ax+px,y(ax+px,az+pz),az+pz],mat);
    }
}
struct Geracao {
    mesh: Mesh,
    objs: Vec<Objeto>,
    zonas_limpeza: Vec<ZonaLimpeza>,
    custo_medio: f64,
    lotes_rejeitados_terreno: usize,
    hashes: BTreeSet<u64>,
}
// Gera um assentamento em coordenadas locais, origem no centro. Quem
// chama transforma para o mundo. hashes_iniciais traz as casas dos
// assentamentos anteriores: nenhuma casa igual no mundo inteiro, e o
// LOD1 do mesmo assentamento recebe os mesmos iniciais do LOD0.
fn gerar(lod:u8,semente:u64,pesos:&[Arquetipo],ctx:&Contexto,
         hashes_iniciais:&BTreeSet<u64>)->Geracao {
    let mut m=Mesh::default(); let mut objs=Vec::new();
    let mut zonas_limpeza:Vec<ZonaLimpeza>=Vec::new();
    let base=ctx.base();
    let perfil=ctx.perfil;
    let ext=(perfil.raio/8.0).ceil()*8.0;
    let canal_z=perfil.canal_z();
    let pontes=perfil.pontes();
    let passo=4.0f32;
    let n=(ext*2.0/passo) as usize+1; let mut alt=vec![0f64;n*n];
    for j in 0..n { for i in 0..n {
        alt[j*n+i]=altura_terreno(-ext+i as f32*passo,-ext+j as f32*passo,ctx); } }
    let (mut decl,mut curv,mut custo)=(vec![0f64;n*n],vec![0f64;n*n],vec![0f64;n*n]);
    unsafe { raster_custo(n as i32,alt.as_ptr(),passo as f64,decl.as_mut_ptr(),curv.as_mut_ptr(),custo.as_mut_ptr()); }
    let custo_medio=custo.iter().sum::<f64>()/custo.len() as f64;
    drop(decl); drop(curv); drop(custo);
    let fundacao=|x:f32,z:f32|->f32{
        let ix=(((x+ext)/passo).round() as i32).clamp(1,n as i32-2);
        let iz=(((z+ext)/passo).round() as i32).clamp(1,n as i32-2);
        let (mut cota,mut prof)=(0f64,0f64);
        unsafe { raster_fundacao(n as i32,alt.as_ptr(),ix+1,iz+1,3,&mut cota,&mut prof); }
        (cota-0.3) as f32 };
    // Chao sem xadrez: grama com mancha de areia esparsa e deterministica.
    // Com sitio, o chao vai ate 160 m e a transicao da plataforma entrega
    // o terreno real do Enki; quad sob a agua vira agua, margem vira areia.
    // Com sitio do Enki nao ha disco de chao proprio: o terreno dela
    // e o chao, e quad de grama por cima virava disco verde claro
    // piscando de longe por briga de profundidade. Chao desenhado so
    // na cidade local sem mundo, onde nao ha terreno embaixo.
    let celulas=if ctx.sitio.is_some(){0}else{(ext*2.0/8.0) as i32};
    for j in 0..celulas { for i in 0..celulas {
        let x=-ext+i as f32*8.0; let z=-ext+j as f32*8.0;
        if perfil.canal && (z+4.0-canal_z).abs()<8.0 && x.abs()<perfil.meia+28.0 { continue; }
        let mut mat=if splitmix((i as u64)*131+(j as u64)*17+semente)%11==0 {Mat::Areia} else {Mat::Grama};
        if ctx.estilo.nome=="deserto" && mat==Mat::Grama
            && splitmix((i as u64)*71+(j as u64)*37+semente)%3!=0 { mat=Mat::Areia; }
        if let Some(s)=&ctx.sitio {
            let (cx,cz)=(x+4.0,z+4.0);
            if cx.abs().max(cz.abs())>perfil.trans_inicio {
                let h=s.altura_real(s.centro_x+cx,s.centro_z+cz);
                let a=s.agua_real(s.centro_x+cx,s.centro_z+cz);
                if a>h+0.05 { mat=Mat::Agua; }
                else if h<s.mundo.mar_m+0.5 { mat=Mat::Areia; }
            }
        }
        m.quad([x,altura_chao(x,z,ctx)-0.05,z],[x+8.0,altura_chao(x+8.0,z,ctx)-0.05,z],
               [x+8.0,altura_chao(x+8.0,z+8.0,ctx)-0.05,z+8.0],
               [x,altura_chao(x,z+8.0,ctx)-0.05,z+8.0],mat); } }
    // Canal interno continua, assentado na cota base: leito, agua plana e
    // cais de pedra dos dois lados, sempre relativos a plataforma. So
    // capital e cidade tem canal; assentamento menor nao.
    let canal_passos=if perfil.canal{((perfil.meia+24.0)*2.0/8.0) as i32}else{0};
    for i in 0..canal_passos { let x=-(perfil.meia+24.0)+i as f32*8.0;
        let (z0,z1)=(perfil.canal_curva(x,semente),perfil.canal_curva(x+8.0,semente));
        // Declive suave para as pontas, comporta segura a cota da cidade.
        let queda=|xx:f32| base-0.42-(xx.abs()/perfil.meia.max(1.0))*0.35;
        m.quad([x,queda(x)-0.26,z0-8.8],[x+8.0,queda(x+8.0)-0.26,z1-8.8],
               [x+8.0,queda(x+8.0)-0.26,z1+8.8],[x,queda(x)-0.26,z0+8.8],Mat::Pedra);
        m.quad([x,queda(x),z0-8.0],[x+8.0,queda(x+8.0),z1-8.0],
               [x+8.0,queda(x+8.0),z1+8.0],[x,queda(x),z0+8.0],Mat::Agua);
        for lado in [-8.8f32,8.8] {
            frustum(&mut m,tr(x+4.0,(z0+z1)/2.0+lado,base-0.7),8.05,1.4,0.0,0.82,0.12,Mat::Pedra);
        }
        m.quad([x,base+0.10,z0-10.3],[x+8.0,base+0.10,z1-10.3],
               [x+8.0,base+0.10,z1-8.3],[x,base+0.10,z0-8.3],Mat::Pedra);
        m.quad([x,base+0.10,z0+8.3],[x+8.0,base+0.10,z1+8.3],
               [x+8.0,base+0.10,z1+10.3],[x,base+0.10,z0+10.3],Mat::Pedra);
    }
    if perfil.canal {
        let mut x=-(perfil.meia+24.0);
        while x<perfil.meia+24.0 {
            let x1=(x+32.0).min(perfil.meia+24.0);
            zonas_limpeza.push(ZonaLimpeza::Segmento {
                x0:x,z0:perfil.canal_curva(x,semente),
                x1,z1:perfil.canal_curva(x1,semente),largura:27.0 });
            x=x1;
        }
        // Porto e cais na margem curva, comporta nas duas pontas.
        for px in [-perfil.meia*0.62,-perfil.meia*0.2,perfil.meia*0.24,perfil.meia*0.66] {
            let pz=perfil.canal_curva(px,semente);
            frustum(&mut m,tr(px,pz-13.5,base),22.0,5.0,0.0,0.55,0.2,Mat::Pedra);
            for dx in [-8.0,0.0,8.0] {
                cilindro(&mut m,tr(px,pz,base),dx,-10.8,0.22,0.22,0.0,1.7,7,Mat::Madeira,false);
                frustum(&mut m,tr(px+dx,pz-14.5,base+0.55),2.2,2.2,0.0,1.25,0.12,Mat::Madeira);
            }
        }
        for px in [-perfil.meia-18.0,perfil.meia+18.0] {
            let pz=perfil.canal_curva(px,semente);
            for dz in [-8.6,8.6] { frustum(&mut m,tr(px,pz+dz,base-0.5),3.0,3.0,0.0,5.2,0.25,Mat::Pedra); }
            frustum(&mut m,tr(px,pz,base+4.2),2.4,20.0,0.0,0.8,0.1,Mat::Madeira);
            frustum(&mut m,tr(px,pz,base-0.3),0.7,16.4,0.0,2.0,0.05,Mat::Madeira);
        }
    }
    // Corrego ate a fonte do Enki: leito de pedra, agua por cima e
    // margem de areia seguindo o terreno real, descendo do canal ate
    // rio, lago ou mar. Sem fonte alcancavel, nao nasce corrego falso.
    for caminho in &ctx.corregos {
        for trecho in caminho.windows(2) {
            zonas_limpeza.push(ZonaLimpeza::Segmento {
                x0:trecho[0].0,z0:trecho[0].1,x1:trecho[1].0,z1:trecho[1].1,
                largura:13.0 });
            let (x0,z0)=trecho[0]; let (x1,z1)=trecho[1];
            let comp=(x1-x0).hypot(z1-z0);
            if comp<1.0 { continue; }
            let passos=(comp/10.0).ceil() as i32;
            let (dx,dz)=((x1-x0)/comp,(z1-z0)/comp);
            let (px,pz)=(-dz,dx);
            for i in 0..passos {
                let t0=i as f32/passos as f32; let t1=(i+1) as f32/passos as f32;
                let (ax,az)=(x0+(x1-x0)*t0,z0+(z1-z0)*t0);
                let (bx,bz)=(x0+(x1-x0)*t1,z0+(z1-z0)*t1);
                // Largura afina longe da cidade; altura segue o chao
                // real com leito escavado e agua um palmo acima dele.
                let largura=|x:f32,z:f32| {
                    let d=(x*x+z*z).sqrt();
                    (5.2-(d-128.0).max(0.0)*0.004).clamp(2.2,5.2)
                };
                let y=|x:f32,z:f32| altura_chao(x,z,ctx);
                for (meia,dy,mat) in [(1.45f32,-0.55f32,Mat::Areia),
                                      (1.0,-0.38,Mat::Pedra),
                                      (0.72,-0.16,Mat::Agua)] {
                    let (wa,wb)=(largura(ax,az)*meia,largura(bx,bz)*meia);
                    m.quad([ax-px*wa,y(ax-px*wa,az-pz*wa)+dy,az-pz*wa],
                           [bx-px*wb,y(bx-px*wb,bz-pz*wb)+dy,bz-pz*wb],
                           [bx+px*wb,y(bx+px*wb,bz+pz*wb)+dy,bz+pz*wb],
                           [ax+px*wa,y(ax+px*wa,az+pz*wa)+dy,az+pz*wa],mat);
                }
            }
        }
    }
    // Ruas: avenidas a cada 30 m, 7 m de largura em terra batida, sem avenida dentro do canal. Passeio do
    // cais dos dois lados e estrada saindo pelos quatro portoes.
    let limite=if perfil.muralha{perfil.meia}else{ext};
    for k in -perfil.grade()..=perfil.grade() { let c=k as f32*PASSO_QUADRA;
        if c.abs()>ext-4.0 { continue; }
        let ponte=perfil.canal && pontes.contains(&c);
        let sul=if c==0.0{-ext}else{-limite};
        let norte=if c==0.0{ext}else{limite};
        if perfil.canal {
            let czc=perfil.canal_curva(c,semente);
            faixa_rua_y(&mut m,c,sul,c,if ponte{czc-15.6}else{czc-8.8},LARGURA_RUA,Mat::Rua,0.14,ctx);
            faixa_rua_y(&mut m,c,if ponte{czc+15.6}else{czc+8.8},c,norte,LARGURA_RUA,Mat::Rua,0.14,ctx);
        } else {
            faixa_rua_y(&mut m,c,sul,c,norte,LARGURA_RUA,Mat::Rua,0.14,ctx);
        }
        if !perfil.canal || (c-canal_z).abs()>30.0 {
            let oeste=if c==0.0{-ext}else{-limite};
            let leste=if c==0.0{ext}else{limite};
            faixa_rua_y(&mut m,oeste,c,leste,c,LARGURA_RUA,Mat::Rua,0.11,ctx);
        }
    }
    for k in -perfil.grade()..=perfil.grade() { let c=k as f32*PASSO_QUADRA;
        if c.abs()>ext-4.0 { continue; }
        let sul=if c==0.0{-ext}else{-limite};
        let norte=if c==0.0{ext}else{limite};
        zonas_limpeza.push(ZonaLimpeza::Segmento{x0:c,z0:sul,x1:c,z1:norte,largura:LARGURA_RUA+5.0});
        if !perfil.canal || (c-canal_z).abs()>30.0 {
            let oeste=if c==0.0{-ext}else{-limite};
            let leste=if c==0.0{ext}else{limite};
            zonas_limpeza.push(ZonaLimpeza::Segmento{x0:oeste,z0:c,x1:leste,z1:c,largura:LARGURA_RUA+5.0});
        }
    }
    if perfil.canal {
        // Avenida da margem acompanha a curva do canal.
        let mut x=-perfil.meia;
        while x<perfil.meia {
            let x1=(x+16.0).min(perfil.meia);
            faixa_rua_y(&mut m,x,perfil.canal_curva(x,semente)-13.1,x1,perfil.canal_curva(x1,semente)-13.1,6.0,Mat::Pedra,0.18,ctx);
            faixa_rua_y(&mut m,x,perfil.canal_curva(x,semente)+15.0,x1,perfil.canal_curva(x1,semente)+15.0,6.0,Mat::Pedra,0.18,ctx);
            x=x1;
        }
    }
    // Praca do zigurate, ou pracinha do assentamento menor, e adro do
    // palacio onde ha palacio.
    let praca=if perfil.zigurate{(perfil.meia*0.17).max(38.0)}else{perfil.raio*0.32};
    m.quad([-praca,base+0.16,-praca],[praca,base+0.16,-praca],
           [praca,base+0.16,praca],[-praca,base+0.16,praca],Mat::Pedra);
    zonas_limpeza.push(ZonaLimpeza::Circulo{x:0.0,z:0.0,raio:praca+4.0});
    if perfil.monumental {
        let pa=perfil.meia*0.58;
        m.quad([-pa-18.0,base+0.16,-pa-18.0],[-pa+18.0,base+0.16,-pa-18.0],
               [-pa+18.0,base+0.16,-pa+18.0],[-pa-18.0,base+0.16,-pa+18.0],Mat::Pedra);
    }
    let mut hashes=hashes_iniciais.clone();
    let mut id=0u64;
    let mut lotes_rejeitados_terreno=0usize;
    let lote=|m:&mut Mesh,objs:&mut Vec<Objeto>,hashes:&mut BTreeSet<u64>,
                  id:&mut u64,rejeitados:&mut usize,cx:f32,cz:f32,rot:u8| {
        *id+=1;
        let dist_centro=(cx*cx+cz*cz).sqrt();
        let exclusao=if perfil.zigurate{praca+8.0}else{perfil.raio*0.34};
        if dist_centro<exclusao || (perfil.zigurate && cx.abs().max(cz.abs())<praca+9.0) { return; }
        if perfil.monumental
            && ((cx+perfil.meia*0.58).powi(2)+(cz+perfil.meia*0.58).powi(2)).sqrt()<27.0 { return; }
        // Casa longe da borda: centro do lote a pelo menos
        // MARGEM_CASA_BORDA da muralha ou do recorte circular. A
        // faixa da borda vira quintal, horta e caminho de ronda,
        // nao parede colada no limite do assentamento.
        if perfil.muralha {
            if cx.abs()>perfil.meia-MARGEM_CASA_BORDA
                || cz.abs()>perfil.meia-MARGEM_CASA_BORDA { return; }
        } else if dist_centro>perfil.raio-MARGEM_CASA_BORDA { return; }
        if perfil.monumental
            && { let t=perfil.meia-20.0; [(-t,-t),(t,-t),(-t,t),(t,t),(0.0,-t),(0.0,t)] }
            .iter().any(|(tx,tz)| (cx-tx).powi(2)+(cz-tz).powi(2) < 17.0f32.powi(2)) { return; }
        // Densidade do perfil: assentamento menor e mais ralo, casa
        // continua tamanho real e o vazio vira quintal e praca.
        if perfil.densidade<1.0
            && (splitmix(semente^(*id).wrapping_mul(0x517cc1b727220a95))%1000)
                as f32>=perfil.densidade*1000.0 { return; }
        // Corredor das pontes livre de lote.
        if perfil.canal && cz>perfil.canal_curva(cx,semente)-25.0
            && pontes.iter().any(|bx| (cx-bx).abs()<9.0) { return; }
        // Lote no terreno real do Enki: agua, rio, mascara fora ou declive
        // forte nao nasce, mesmo com a plataforma por cima. Contado a parte
        // das exclusoes geometricas, para o manifesto dizer o preco do sitio.
        if let Some(s)=&ctx.sitio {
            let (wx,wz)=(s.centro_x+cx,s.centro_z+cz);
            let h=s.altura_real(wx,wz);
            let declive_x=(s.altura_real(wx+6.0,wz)-s.altura_real(wx-6.0,wz))/12.0;
            let declive_z=(s.altura_real(wx,wz+6.0)-s.altura_real(wx,wz-6.0))/12.0;
            let declive=(declive_x*declive_x+declive_z*declive_z).sqrt();
            let varzea=[(0.0,0.0),(-7.0,-7.0),(7.0,-7.0),(-7.0,7.0),(7.0,7.0)]
                .iter().any(|(dx,dz)| {
                    let hh=s.altura_real(wx+dx,wz+dz);
                    s.agua_real(wx+dx,wz+dz)>hh-1.15 || s.rio_real(wx+dx,wz+dz)>0.12
                });
            if s.mascara_real(wx,wz)==0 || h<=s.mundo.mar_m+0.4
                || varzea || declive>0.55 {
                *rejeitados+=1;
                return;
            }
        }
        let dist=(cx*cx+cz*cz).sqrt();
        // Zona escala com o assentamento menor, senao aldeia inteira
        // cai em zona de centro e vira so mercado.
        let (z_centro,z_margem)=(perfil.meia*0.34,perfil.meia*0.72);
        let zona=if dist<z_centro{"centro"}
            else if dist>z_margem{"margem"}else{"residencial"};
        let mut r=Rng(splitmix(semente^(*id).wrapping_mul(0x9e3779b9)));
        let mut tipo=escolher(pesos,zona,&mut r);
        if (2..=5).contains(&tipo) { tipo=if r.f()<0.72{0}else{1}; }
        if tipo==6 { tipo=0; }
        let y=fundacao(cx,cz); let t=trr(cx,cz,y,rot);
        // Lote nasce em malha temporaria e so entra se a pegada
        // declarada nao transpoe objeto ja posto. Banca de mercado
        // e portico avancam para a frente e, em sitio onde o lote
        // vizinho nao foi rejeitado pelo terreno, encostavam no
        // vizinho: garantia de transposicao zero nao pode depender
        // da rejeicao do terreno nem do perfil de hardware.
        let mut temporaria=Mesh::default();
        let (w,d,hash,desloc)=match tipo {
            1=>mercado(&mut temporaria,t,&mut r,lod),
            7=>ruina(&mut temporaria,t,&mut r,lod),
            _=>casa(&mut temporaria,t,&mut r,lod,hashes,&ctx.estilo),
        };
        let (fx,fz)=t.frente();
        let (ow,od)=if rot%2==1{(d,w)}else{(w,d)};
        let (ox,oz)=(cx+fx*desloc,cz+fz*desloc);
        let transpoe=objs.iter().any(|o| {
            o.tipo!="muro" && o.tipo!="ponte"
                && (ow+o.w)/2.0-(ox-o.x).abs()>0.0
                && (od+o.d)/2.0-(oz-o.z).abs()>0.0
        });
        if transpoe { return; }
        m.juntar(&temporaria);
        objs.push(Objeto{tipo:REGISTRO[tipo],x:ox,z:oz,w:ow,d:od,hash,
            porta:(cx+fx*(d/2.0+1.6),cz+fz*(d/2.0+1.6))});
    };
    for gz in -perfil.grade()..perfil.grade() { for gx in -perfil.grade()..perfil.grade() {
        for sub in 0..4 {
            // Centro do lote na metade util da quadra: passo de
            // 30 m com rua de 7 m deixa 23 m entre bordas de rua,
            // metade de 11,5 m com centro a 9,25 m do eixo da rua.
            // Centro a 7,5 m do eixo punha parede e telhado sobre
            // a fita da rua e a rua livre caia para cerca de 5 m.
            let cx=gx as f32*PASSO_QUADRA+15.0+if sub%2==0{-5.75}else{5.75};
            let cz=gz as f32*PASSO_QUADRA+15.0+if sub<2{-5.75}else{5.75};
            if perfil.canal && (cz-perfil.canal_curva(cx,semente)).abs()<19.0 { continue; }
            // Frente para a avenida mais proxima, alternando eixo por quadra.
            let rot=if cz>perfil.meia-20.0 {2} else if (gx+gz+sub)%2==0 {
                if sub<2{2}else{0}
            } else if sub%2==0{3}else{1};
            lote(&mut m,&mut objs,&mut hashes,&mut id,&mut lotes_rejeitados_terreno,cx,cz,rot);
        }
    }}
    let mut r=Rng(splitmix(semente^0x7a69677572617465));
    if perfil.zigurate {
        let (w,d,h,_)=zigurate(&mut m,tr(0.0,0.0,fundacao(0.0,0.0)),&mut r,lod);
        objs.push(Objeto{tipo:"templo",x:0.0,z:0.0,w,d,hash:h,porta:(0.0,-d/2.0-2.0)});
    }
    if perfil.monumental {
        let pa=perfil.meia*0.58;
        let (w,d,h,desloc)=palacio(&mut m,trr(-pa,-pa,fundacao(-pa,-pa),2),&mut r,lod);
        objs.push(Objeto{tipo:"palacio",x:-pa,z:-pa-desloc,w,d,hash:h,porta:(-pa,-pa-d/2.0-1.6)});
        let t=perfil.meia-20.0;
        for (x,z,rot) in [(-t,-t,0u8),(t,-t,3),(-t,t,1),(t,t,2),
                          (0.0,-t,0),(0.0,t,2)] {
            let (w,d,h,_)=torre(&mut m,trr(x,z,fundacao(x,z),rot),&mut r,lod);
            let (fx,fz)=trr(x,z,0.0,rot).frente();
            objs.push(Objeto{tipo:"torre",x,z,w,d,hash:h,
                porta:(x+fx*(w/2.0+1.4),z+fz*(d/2.0+1.4))});
        }
    }
    if perfil.muralha {
        muralha(&mut m,&fundacao,lod,base,&perfil,semente);
        objs.push(Objeto{tipo:"muro",x:0.0,z:-perfil.meia,w:perfil.meia*2.0,d:3.0,hash:splitmix(semente^99),porta:(0.0,-perfil.meia+4.0)});
    }
    if perfil.canal {
        for bx in pontes {
            let bz=perfil.canal_curva(bx,semente);
            arco_ponte(&mut m,trr(bx,bz,base,1),31.0,8.8,2.1,Mat::Tijolo,lod);
            objs.push(Objeto{tipo:"ponte",x:bx,z:bz,w:8.8,d:31.0,
                hash:splitmix(semente^100^(bx as i64) as u64),porta:(bx,bz-18.0)});
        }
    }
    for o in &objs {
        zonas_limpeza.push(ZonaLimpeza::Circulo {
            x:o.x,z:o.z,raio:(o.w.max(o.d)/2.0+3.5).max(6.0) });
    }
    if perfil.muralha {
        let meia=perfil.meia;
        for (x0,z0,x1,z1) in [(-meia,-meia,meia,-meia),(meia,-meia,meia,meia),
                              (meia,meia,-meia,meia),(-meia,meia,-meia,-meia)] {
            zonas_limpeza.push(ZonaLimpeza::Segmento{x0,z0,x1,z1,largura:11.0});
        }
    }
    // Recorte circular do assentamento menor que a capital: chao e rua
    // param no raio da pegada, sem canto quadrado sobrando no terreno.
    if ctx.sitio.is_some() && !perfil.muralha {
        // Recorte circular sem cortar o corrego que sai da cidade
        // ate a fonte: face perto da polilinha fica.
        let limite=perfil.raio+2.0;
        let perto_corrego=|cx:f32,cz:f32| ctx.corregos.iter().any(|c|
            c.windows(2).any(|w| {
                let (ax,az)=w[0]; let (bx,bz)=w[1];
                let (vx,vz)=(bx-ax,bz-az);
                let t=(((cx-ax)*vx+(cz-az)*vz)/(vx*vx+vz*vz).max(1.0))
                    .clamp(0.0,1.0);
                (cx-(ax+vx*t)).hypot(cz-(az+vz*t))<14.0
            }));
        m.t.retain(|(t,_)| {
            let cx=(m.v[t[0] as usize][0]+m.v[t[1] as usize][0]
                +m.v[t[2] as usize][0])/3.0;
            let cz=(m.v[t[0] as usize][2]+m.v[t[1] as usize][2]
                +m.v[t[2] as usize][2])/3.0;
            cx*cx+cz*cz<=limite*limite || perto_corrego(cx,cz)
        });
    }
    Geracao{mesh:m,objs,zonas_limpeza,custo_medio,lotes_rejeitados_terreno,hashes}
}

fn casa(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8,hashes:&mut BTreeSet<u64>,estilo:&Estilo)->(f32,f32,u64,f32) {
    let mut sal=0u64;
    loop {
        let mut q=Rng(splitmix(r.next()^sal));
        // Escala humana do player (olho a 1,75 m): pe direito de
        // 3,4 m por andar. Um andar tem 3,8 a 4,6 m de parede, dois
        // andares tem 7,4 a 8,6 m, nunca casa de dois andares com
        // tamanho teorico de um.
        // Casa cabe na metade util da quadra, 11,5 m, com beiral:
        // largura e profundidade ate 10,7 m, parede fora da rua.
        let w=q.faixa(9.0,10.7); let d=q.faixa(8.6,10.4);
        let andares=if q.f()<0.45{2}else{1};
        let h=if andares==2{q.faixa(8.0,9.4)}else{q.faixa(4.2,5.2)};
        // Mesopotamico mantem o sorteio historico; os outros estilos pesam
        // o telhado de verdade, deserto plano, costeiro quatro aguas.
        let telhado=if estilo.nome=="mesopotamico" { q.inteiro(0,2) } else {
            let total:u32=estilo.telhados.iter().sum();
            let mut sorteio=(q.next()%(total as u64)) as u32;
            let mut escolhido=0i32;
            for (i,peso) in estilo.telhados.iter().enumerate() {
                if sorteio<*peso { escolhido=i as i32; break; }
                sorteio-=peso;
            }
            escolhido
        };
        let faixa_azul=q.f()<estilo.faixa;
        let janelas=q.inteiro(1,4); let anexo=q.f()<0.45; let portico=!anexo&&q.f()<0.4;
        let hash=splitmix(((w*100.0) as u64)<<42 ^ ((d*100.0) as u64)<<21
            ^ ((h*100.0) as u64) ^ ((telhado as u64)<<8)
            ^ ((andares as u64)<<16) ^ sal);
        if !hashes.insert(hash) { sal+=1; continue; }
        let parede=if q.f()<1.0-estilo.parede2{Mat::Parede}else{Mat::Parede2};
        frustum(m,tr,w,d,0.0,h,0.28,parede);
        if faixa_azul || andares==2 {
            let y=if andares==2{h*0.5}else{h*0.62};
            let recuo=0.28*(y/h);
            faixa(m,tr,w-2.0*recuo+0.3,d-2.0*recuo+0.3,y,y+0.42,Mat::Azul);
        }
        match telhado {
            0=>{ frustum(m,tr,w+0.5,d+0.5,h,h+0.45,0.12,Mat::Tijolo);
                 ameias(m,tr,w+0.26,d+0.26,h+0.45,Mat::Tijolo,lod,0.0); }
            1=>prisma_telhado(m,tr,w+0.7,d+0.7,h,q.faixa(1.2,2.4),Mat::Telhado),
            _=>telhado_quatro_aguas(m,tr,w+0.7,d+0.7,h,q.faixa(1.1,2.2),Mat::Telhado) }
        // Porta e janelas na frente, seguindo a inclinacao da parede.
        let porta_x=q.faixa(-w/4.0,w/4.0);
        let z_parede=|y:f32| d/2.0-0.28*(y/h)+0.03;
        arco_vao(m,tr,porta_x,z_parede(0.0),z_parede(2.4),1.25,2.4,Mat::Madeira);
        for i in 0..janelas {
            let mut x=-w/2.0+(i as f32+0.5)*w/janelas as f32;
            if (x-porta_x).abs()<1.15 { x+=if x<porta_x{-1.3}else{1.3}; }
            x=x.clamp(-w/2.0+0.6,w/2.0-0.6);
            let y=1.55;
            janela(m,tr,x,y,z_parede(y),z_parede(y+1.25),0.85,1.25);
            if andares==2 {
                let y2=h*0.5+1.45;
                janela(m,tr,x,y2,z_parede(y2),z_parede(y2+1.15),0.8,1.15);
            }
        }
        for lado in [1u8,3] {
            for y in if andares==2{vec![1.6,h*0.5+1.5]}else{vec![1.6]} {
                janela(m,tr.girar(lado),0.0,y,w/2.0-0.28*(y/h)+0.03,
                       w/2.0-0.28*((y+1.1)/h)+0.03,0.75,1.1);
            }
        }
        let mut largura_total=w+0.7;
        if anexo {
            let aw=w*0.42; let ax=w/2.0-aw/2.0-0.2;
            let at=tr.mover(ax,0.0,-0.4);
            frustum(m,at,aw,d*0.62,0.0,h*0.52,0.15,Mat::Parede2);
            prisma_telhado(m,at,aw+0.3,d*0.62+0.3,h*0.52,0.8,Mat::Telhado);
            largura_total=w+0.7;
        }
        if portico {
            // Portico raso, coluna na borda do lote e fora da rua.
            let pz=d/2.0+0.45; let ph=h*0.66;
            for px in [-w*0.28,w*0.28] {
                coluna(m,tr.mover(px,0.0,pz),0.0,0.0,ph,0.22,lod,true);
            }
            frustum(m,tr.mover(0.0,0.0,pz),w*0.72,0.5,ph,ph+0.32,0.05,Mat::Pedra);
            m.quad(tr.p(-w*0.38,ph+0.62,d/2.0-0.1),tr.p(w*0.38,ph+0.62,d/2.0-0.1),
                   tr.p(w*0.38,ph+0.32,pz+0.3),tr.p(-w*0.38,ph+0.32,pz+0.3),Mat::Tecido);
            m.quad(tr.p(w*0.38,ph+0.56,d/2.0-0.1),tr.p(-w*0.38,ph+0.56,d/2.0-0.1),
                   tr.p(-w*0.38,ph+0.26,pz+0.3),tr.p(w*0.38,ph+0.26,pz+0.3),Mat::Tecido);
        }
        let frente=if portico{d/2.0+0.75}else{d/2.0+0.35};
        // Pegada declarada e a extensao real, beiral incluido:
        // inflar para 11,4 fazia a auditoria acusar transposicao
        // entre lotes vizinhos que nao se tocam.
        return (largura_total, frente+d/2.0+0.35, hash, (frente-d/2.0-0.35)/2.0);
    }
}
fn mercado(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8)->(f32,f32,u64,f32) {
    // Mercado ocupa o lote inteiro sem invadir a rua: largura ate
    // 11 m na metade util de 11,5 m da quadra, altura e abobada
    // e que dao o porte, nao a pegada sobre a fita da rua.
    let w=r.faixa(10.2,11.0); let d=r.faixa(9.4,10.2); let h=r.faixa(6.0,7.4);
    frustum(m,tr,w,d,0.0,h*0.55,0.2,Mat::Parede2);
    // Cornija onde a abobada assenta, sem borda flutuando fora da parede.
    frustum(m,tr,w+0.35,d+0.35,h*0.55-0.3,h*0.55,0.05,Mat::Pedra);
    abobada(m,tr,w+0.3,d+0.3,h*0.55,Mat::Tijolo,lod);
    let pz=d/2.0+0.4;
    for i in 0..4 { let x=-w/2.0+(i as f32+0.5)*w/4.0;
        coluna(m,tr.mover(x,0.0,pz),0.0,0.0,h,0.24,lod,true);
        arco_vao(m,tr,x,d/2.0+0.03,d/2.0-0.15,1.25,2.0,Mat::Escuro); }
    frustum(m,tr.mover(0.0,0.0,pz),w+0.3,0.55,h,h+0.34,0.05,Mat::Pedra);
    m.quad(tr.p(-w/2.0-0.15,h+0.72,d/2.0-0.1),tr.p(w/2.0+0.15,h+0.72,d/2.0-0.1),
           tr.p(w/2.0+0.15,h+0.34,pz+0.35),tr.p(-w/2.0-0.15,h+0.34,pz+0.35),Mat::Tecido);
    m.quad(tr.p(w/2.0+0.15,h+0.66,d/2.0-0.1),tr.p(-w/2.0-0.15,h+0.66,d/2.0-0.1),
           tr.p(-w/2.0-0.15,h+0.28,pz+0.35),tr.p(w/2.0+0.15,h+0.28,pz+0.35),Mat::Tecido);
    // Bancas laterais, sem bloquear os arcos da frente.
    for lado in [-1.0f32,1.0] {
        let bx=lado*(w/2.0-1.1);
        frustum(m,tr.mover(bx,0.0,pz+0.5),1.9,1.0,0.0,0.9,0.12,Mat::Madeira);
        for px in [-0.8,0.8] { cilindro(m,tr,bx+px,pz+0.5,0.06,0.06,0.9,2.1,6,Mat::Madeira,false); }
        prisma_telhado(m,tr.mover(bx,0.0,pz+0.5),2.3,1.2,2.1,0.45,Mat::Tecido);
    }
    (w+0.3,d+1.2,splitmix((w*1000.0) as u64 ^ (d*100.0) as u64),0.45)
}
fn ruina(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8)->(f32,f32,u64,f32) {
    let w=r.faixa(9.2,10.8); let d=r.faixa(9.2,10.8);
    // Podio baixo, parede de fundo quebrada em trechos e colunas na frente.
    frustum(m,tr,w,d,0.0,0.55,0.35,Mat::Pedra);
    for i in 0..3 { let x=-w/3.0+i as f32*w/3.0;
        frustum(m,tr.mover(x,0.0,-d/2.0+0.55),w/3.0-0.25,1.1,0.55,r.faixa(1.1,3.0),0.3,Mat::Parede2); }
    for i in 0..5 { let x=-w/2.0+0.9+i as f32*(w-1.8)/4.0;
        let altura=r.faixa(1.4,4.6);
        coluna(m,tr.mover(x,0.55,d/2.0-0.9),0.0,0.0,altura,0.3,lod,altura>3.6); }
    // Coluna caida deitada no podio e entulho.
    cilindro_deitado(m,tr.mover(0.6,0.9,-0.6),3.0,0.32,Mat::Pedra);
    for _i in 0..4 { let x=r.faixa(-w/2.0+1.0,w/2.0-1.0); let z=r.faixa(-d/2.0+1.6,d/2.0-1.8);
        cone(m,tr,x,z,r.faixa(0.5,0.95),0.55,r.faixa(1.0,1.6),7,Mat::Pedra); }
    (w,d,splitmix((w*777.0) as u64 ^ (d*131.0) as u64),0.0)
}
fn zigurate(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8)->(f32,f32,u64,f32) {
    let base=r.faixa(44.0,50.0); let andares=r.inteiro(4,6);
    let altura_andar=r.faixa(4.8,5.6); let mut largura=base; let mut y=0.0;
    let mut topo_largura=base;
    for i in 0..andares {
        let recuo=if i==0{1.1}else{1.7};
        frustum(m,tr,largura,largura,y,y+altura_andar,recuo,
                if i%2==0{Mat::Parede}else{Mat::Parede2});
        let topo=largura-2.0*recuo;
        // Faixa abaixo do terraco, anel sem coplanaridade.
        faixa(m,tr,topo+0.78,topo+0.78,y+altura_andar-0.52,y+altura_andar-0.1,Mat::Azul);
        ameias(m,tr,topo,topo,y+altura_andar,Mat::Tijolo,lod,5.4);
        topo_largura=topo;
        y+=altura_andar; largura*=r.faixa(0.76,0.82);
    }
    for dir in 0..4 { escada(m,tr,dir,base/2.0+8.0,y,topo_largura/2.0-0.3,5.6,Mat::Tijolo); }
    let sw=(topo_largura*0.52).max(5.0);
    frustum(m,tr,sw,sw,y,y+4.2,0.35,Mat::Azul);
    faixa(m,tr,sw-0.2,sw-0.2,y+3.55,y+3.95,Mat::Ouro);
    cilindro(m,tr,0.0,0.0,sw*0.4,sw*0.4,y+4.2,y+4.85,if lod==0{14}else{9},Mat::Parede,true);
    cupula(m,tr,0.0,0.0,sw*0.42,y+4.85,if lod==0{14}else{9},if lod==0{5}else{3},Mat::Ouro);
    for dir in 0..4 {
        let t=tr.girar(dir).mover(0.0,y,0.0);
        arco_vao(m,t,0.0,sw/2.0+0.03,sw/2.0-0.22,1.7,3.0,Mat::Ouro);
    }
    (base+15.0,base+15.0,splitmix((base*100.0) as u64 ^ andares as u64),0.0)
}
fn palacio(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8)->(f32,f32,u64,f32) {
    let w=r.faixa(25.0,29.0); let d=r.faixa(21.0,25.0); let h=r.faixa(10.4,13.2);
    frustum(m,tr,w,d,0.0,h,0.55,Mat::Parede);
    let yf=h*0.66; let recuo=0.55*(yf/h);
    faixa(m,tr,w-2.0*recuo+0.34,d-2.0*recuo+0.34,yf,yf+0.55,Mat::Azul);
    telhado_quatro_aguas(m,tr,w+0.8,d+0.8,h,2.4,Mat::Telhado);
    cilindro(m,tr,0.0,0.0,4.0,4.0,h+1.55,h+2.5,if lod==0{16}else{10},Mat::Parede,true);
    cupula(m,tr,0.0,0.0,4.2,h+2.5,if lod==0{16}else{10},5,Mat::Azul);
    cone(m,tr,0.0,0.0,0.45,h+6.55,h+8.3,8,Mat::Ouro);
    let pz=d/2.0+1.15; let ph=h*0.82;
    for i in 0..6 { let x=-w/2.0+(i as f32+0.5)*w/6.0;
        coluna(m,tr.mover(x,0.0,pz),0.0,0.0,ph,0.34,lod,true);
        let yj=h*0.42;
        janela(m,tr,x,yj,d/2.0-0.55*(yj/h)+0.04,d/2.0-0.55*((yj+1.7)/h)+0.04,1.0,1.7); }
    frustum(m,tr.mover(0.0,0.0,pz),w+0.2,0.6,ph,ph+0.45,0.05,Mat::Pedra);
    arco_vao(m,tr,0.0,d/2.0+0.04,d/2.0-0.2,2.4,3.8,Mat::Madeira);
    (w+2.0,d+1.85,splitmix((w*100.0) as u64 ^ (d*37.0) as u64),0.52)
}
fn torre(m:&mut Mesh,tr:Tr,r:&mut Rng,lod:u8)->(f32,f32,u64,f32) {
    let h=r.faixa(18.0,26.0); let raio=r.faixa(3.6,4.8);
    let seg=if lod==0{14}else{9};
    cilindro(m,tr,0.0,0.0,raio,raio*0.78,0.0,h,seg,Mat::Tijolo,false);
    // Anel encostado no raio real da torre naquela altura.
    let yanel=h*0.62; let ranel=raio*(1.0-0.22*(yanel/h))+0.12;
    cilindro(m,tr,0.0,0.0,ranel,ranel,yanel,yanel+0.55,seg,Mat::Azul,true);
    cilindro(m,tr,0.0,0.0,raio*0.92,raio*0.92,h-0.5,h,seg,Mat::Pedra,true);
    cone(m,tr,0.0,0.0,raio*1.15,h,h+raio*1.5,seg,Mat::Azul);
    for i in 0..4 {
        let y=h*(0.3+0.16*i as f32); let rr=raio*(1.0-0.22*(y/h));
        janela(m,tr.girar(i as u8),0.0,y,rr+0.02,rr-0.05,0.7,1.15);
    }
    arco_vao(m,tr,0.0,raio+0.02,raio-0.12,1.25,2.5,Mat::Madeira);
    (raio*2.6,raio*2.6,splitmix((h*100.0) as u64 ^ (raio*100.0) as u64),0.0)
}
fn muralha(m:&mut Mesh,fundacao:&dyn Fn(f32,f32)->f32,lod:u8,base:f32,perfil:&Perfil,semente:u64) {
    let meia=perfil.meia;
    // Quatro lados continuos ate o portao, sem ilha nem vao sobrando.
    for lado in 0..4 {
        // Trechos de 30 m entre o portao (meio vao 5.5) e o canto.
        let mut inicio=5.5f32;
        while inicio<meia-0.1 {
            let fim=(inicio+PASSO_QUADRA).min(meia);
            let centro=(inicio+fim)/2.0; let comprimento=fim-inicio+0.04;
            for sinal in [-1.0f32,1.0] {
                let c=sinal*centro;
                // Leste e oeste tem passagem de agua do canal com
                // grade, so onde o perfil tem canal de verdade.
                let cz=perfil.canal_curva(if lado==2{-meia}else{meia},semente);
                if perfil.canal && lado>=2 && c>cz-15.0 && c<cz+15.0 { continue; }
                let (x,z,w,d)=match lado{0=>(c,-meia,comprimento,3.0),1=>(c,meia,comprimento,3.0),
                    2=>(-meia,c,3.0,comprimento),_=>(meia,c,3.0,comprimento)};
                let t=tr(x,z,fundacao(x,z));
                frustum(m,t,w,d,0.0,10.8,0.8,Mat::Tijolo);
                ameias(m,t,w-1.6,d-1.6,10.8,Mat::Parede2,lod,0.0);
            }
            inicio=fim;
        }
        if perfil.canal && lado>=2 {
            // Passagem do canal: pilares nas margens, verga por cima e grade.
            let x=if lado==2{-meia}else{meia};
            let canal_z=perfil.canal_curva(x,semente);
            for dz in [-9.5f32,9.5] {
                frustum(m,tr(x,canal_z+dz,fundacao(x,canal_z+dz)),3.4,3.0,0.0,7.3,0.5,Mat::Tijolo);
            }
            let t=tr(x,canal_z,fundacao(x,canal_z));
            frustum(m,t,3.4,22.0,3.4,7.3,0.5,Mat::Tijolo);
            ameias(m,t,2.1,20.7,7.3,Mat::Parede2,lod,0.0);
            // Grade de agua na base da muralha: soleira submersa,
            // montantes verticais densos, tres travessas horizontais
            // e marco lateral. Agua passa, barco e tronco nao.
            frustum(m,tr(x,canal_z,base-1.25),1.15,17.4,0.0,0.55,0.08,Mat::Pedra);
            for i in 0..17 { let z=canal_z-8.0+i as f32;
                cilindro(m,tr(x,z,base-1.15),0.0,0.0,0.10,0.10,0.0,4.55,6,Mat::Madeira,false);
                m.conta("barra_grade_agua"); }
            for y in [0.15f32,1.35,2.55] {
                frustum(m,tr(x,canal_z,base+y),0.28,16.8,0.0,0.24,0.03,Mat::Madeira);
            }
            for dz in [-8.45f32,8.45] {
                frustum(m,tr(x,canal_z+dz,base-1.15),0.65,0.65,0.0,4.55,0.08,Mat::Madeira);
            }
            m.conta("grade_agua_muralha");
        }
        // Portao: pilares de tijolo, verga, faixa azul, arco dos dois lados
        // e folhas de madeira abertas. Passagem livre, sem plano escuro.
        let (x,z)=match lado{0=>(0.0,-meia),1=>(0.0,meia),2=>(-meia,0.0),_=>(meia,0.0)};
        let rot=match lado{0=>2,1=>0,2=>3,_=>1};
        let t=trr(x,z,fundacao(x,z),rot);
        for dx in [-4.2,4.2] {
            cilindro(m,t,dx,0.0,1.7,1.45,0.0,9.0,10,Mat::Tijolo,true);
        }
        frustum(m,t,11.0,3.6,6.4,8.8,0.25,Mat::Tijolo);
        faixa(m,t,10.85,3.45,7.9,8.35,Mat::Azul);
        ameias(m,t,10.5,3.1,8.8,Mat::Parede2,lod,0.0);
        for face in [1.83f32,-1.83] {
            // Moldura do arco: anel segmentado entre raio externo e interno.
            let seg=10;
            for i in 0..seg {
                let a0=i as f32/seg as f32*std::f32::consts::PI;
                let a1=(i+1) as f32/seg as f32*std::f32::consts::PI;
                let (ri,re)=(2.3f32,2.95f32); let cy=4.1;
                let p=|r:f32,a:f32| t.p(r*a.cos(),cy+r*a.sin(),face);
                if face>0.0 { m.quad(p(re,a1),p(re,a0),p(ri,a0),p(ri,a1),Mat::Azul); }
                else { m.quad(p(re,a0),p(re,a1),p(ri,a1),p(ri,a0),Mat::Azul); }
            }
            for dx in [-2.62,2.62] {
                frustum(m,t.mover(dx,0.0,face-0.18*face.signum()),0.9,0.36,0.0,4.1,0.05,Mat::Azul);
            }
        }
        for dx in [-3.05,3.05] {
            frustum(m,t.mover(dx,0.0,0.0),1.1,3.6,0.0,6.4,0.18,Mat::Tijolo);
        }
        for sinal in [-1.0f32,1.0] {
            // Folha aberta encostada no pilar, plano vertical em angulo.
            let (x0,z0)=(sinal*2.3,0.0); let (x1,z1)=(sinal*4.05,1.55);
            let (nx,nz)=(-(z1-z0)*0.035,(x1-x0)*0.035);
            m.quad(t.p(x0,0.15,z0),t.p(x1,0.15,z1),t.p(x1,4.0,z1),t.p(x0,4.0,z0),Mat::Madeira);
            m.quad(t.p(x1+nx,0.15,z1+nz),t.p(x0+nx,0.15,z0+nz),
                   t.p(x0+nx,4.0,z0+nz),t.p(x1+nx,4.0,z1+nz),Mat::Madeira);
        }
    }
    // Postes de canto fechando o encontro dos lados.
    for (x,z) in [(-meia,-meia),(meia,-meia),(-meia,meia),(meia,meia)] {
        let t=tr(x,z,fundacao(x,z));
        frustum(m,t,4.2,4.2,0.0,8.2,0.6,Mat::Tijolo);
        ameias(m,t,3.0,3.0,8.2,Mat::Parede2,lod,0.0);
    }
}

fn conectividade(objs:&[Objeto],perfil:&Perfil)->(usize,usize) {
    let canal=perfil.canal; let canal_z=perfil.canal_z();
    let pontes=perfil.pontes(); let grade=perfil.grade();
    // Grafo de ruas de verdade: avenidas a cada 30 m, canal sem avenida,
    // travessia so pelas tres pontes, passeio do cais ligando as margens.
    let mut nos:Vec<(f32,f32)>=Vec::new();
    let mut indice=BTreeMap::new();
    let no=|nos:&mut Vec<(f32,f32)>,indice:&mut BTreeMap<(i32,i32),usize>,x:f32,z:f32|->usize{
        let chave=((x*2.0) as i32,(z*2.0) as i32);
        *indice.entry(chave).or_insert_with(||{nos.push((x,z));nos.len()-1})
    };
    let mut adj:Vec<Vec<usize>>=Vec::new();
    let liga=|adj:&mut Vec<Vec<usize>>,a:usize,b:usize|{
        while adj.len()<=a.max(b) { adj.push(Vec::new()); }
        adj[a].push(b); adj[b].push(a);
    };
    for k in -grade..=grade { let c=k as f32*PASSO_QUADRA;
        let mut anterior:Option<usize>=None;
        for j in -grade..=grade { let z=j as f32*PASSO_QUADRA;
            if (z-canal_z).abs()<1.0 { continue; }
            let i=no(&mut nos,&mut indice,c,z);
            if let Some(a)=anterior {
                let z_ant=nos[a].1;
                // Cruzar o canal so onde tem ponte; sem canal, cruza livre.
                if !(canal && z_ant<canal_z && z>canal_z
                    && !pontes.contains(&c)) {
                    liga(&mut adj,a,i);
                }
            }
            anterior=Some(i);
        }
        // Passeios do cais entram no grafo nas avenidas.
        for z in [canal_z-13.1,canal_z+15.0] {
            let i=no(&mut nos,&mut indice,c,z);
            let alvo=no(&mut nos,&mut indice,c,if z<canal_z{canal_z-PASSO_QUADRA}else{canal_z+PASSO_QUADRA});
            liga(&mut adj,i,alvo);
            if pontes.contains(&c) {
                let outro=no(&mut nos,&mut indice,c,
                    if z<canal_z{canal_z+15.0}else{canal_z-13.1});
                liga(&mut adj,i,outro);
            }
        }
    }
    for j in -grade..=grade { let z=j as f32*PASSO_QUADRA;
        if (z-canal_z).abs()<1.0 { continue; }
        let mut anterior:Option<usize>=None;
        for k in -grade..=grade { let c=k as f32*PASSO_QUADRA;
            let i=no(&mut nos,&mut indice,c,z);
            if let Some(a)=anterior { liga(&mut adj,a,i); }
            anterior=Some(i);
        }
    }
    for z in [canal_z-13.1,canal_z+15.0] {
        let mut anterior:Option<usize>=None;
        for k in -grade..=grade { let c=k as f32*PASSO_QUADRA;
            let i=no(&mut nos,&mut indice,c,z);
            if let Some(a)=anterior { liga(&mut adj,a,i); }
            anterior=Some(i);
        }
    }
    let base=nos.len();
    for o in objs { nos.push(o.porta); }
    while adj.len()<nos.len() { adj.push(Vec::new()); }
    for (k,o) in objs.iter().enumerate() {
        let mut melhor=0; let mut dist=f32::MAX;
        for (i,no) in nos.iter().enumerate().take(base) {
            let d=(no.0-o.porta.0).powi(2)+(no.1-o.porta.1).powi(2);
            if d<dist {dist=d;melhor=i;} }
        liga(&mut adj,base+k,melhor);
    }
    let inicio=indice[&(0,(-grade as f32*PASSO_QUADRA*2.0) as i32)];
    let mut visto=vec![false;nos.len()]; let mut fila=VecDeque::from([inicio]); visto[inicio]=true;
    while let Some(i)=fila.pop_front() { for j in &adj[i] { if !visto[*j]{visto[*j]=true;fila.push_back(*j);} } }
    (objs.iter().enumerate().filter(|(k,_)|visto[base+k]).count(),objs.len())
}
fn transposicao(objs:&[Objeto])->(usize,f32) {
    let mut pares=0; let mut maior=0f32;
    for i in 0..objs.len() { for j in i+1..objs.len() {
        if objs[i].tipo=="muro"||objs[j].tipo=="muro"||objs[i].tipo=="ponte"||objs[j].tipo=="ponte" {continue;}
        pares+=1;
        let ox=(objs[i].w+objs[j].w)/2.0-(objs[i].x-objs[j].x).abs();
        let oz=(objs[i].d+objs[j].d)/2.0-(objs[i].z-objs[j].z).abs();
        if ox>0.0&&oz>0.0 { maior=maior.max(ox*oz);
            eprintln!("transposicao {} ({},{},{},{}) x {} ({},{},{},{}) = {}",
                objs[i].tipo,objs[i].x,objs[i].z,objs[i].w,objs[i].d,
                objs[j].tipo,objs[j].x,objs[j].z,objs[j].w,objs[j].d,ox*oz); }
    }}
    (pares,maior)
}
// Auditoria geometrica da malha: degenerada, normal para baixo e
// face duplicada com os mesmos tres vertices quantizados a 1 cm,
// candidata a cintilacao. Uma passada so, sem mapa de planos
// calculado e descartado como na versao anterior.
fn auditar(m:&Mesh)->(usize,usize,usize) {
    let mut degeneradas=0; let mut para_baixo=0;
    for (t,_) in &m.t {
        let (a,b,c)=(m.v[t[0] as usize],m.v[t[1] as usize],m.v[t[2] as usize]);
        let u=[b[0]-a[0],b[1]-a[1],b[2]-a[2]]; let v=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];
        let n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
        let area2=(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]).sqrt();
        if area2<1e-7 { degeneradas+=1; continue; }
        if n[1]/area2< -0.92 { para_baixo+=1; }
    }
    // Vetor de chaves ordenado: BTreeSet por triangulo custava
    // no de arvore e alocacao por face, pico de RAM a toa em
    // maquina pequena. Ordenar e contar repetida da o mesmo numero.
    // Coordenada quantizada a 1 cm cabe em i32 ate 21474 km, folga
    // de sobra para mundo de 12 km: chave de 36 bytes em vez de 72,
    // metade do pico da auditoria. Fora dessa faixa, a mesma conta
    // roda em i64, sem truncar coordenada nenhuma.
    fn contar_duplicadas<T: Ord + Copy + Default>(m:&Mesh,
            quantizar:&dyn Fn(f32)->Option<T>) -> Option<usize> {
        let mut chaves:Vec<[(T,T,T);3]>=Vec::with_capacity(m.t.len());
        for (t,_) in &m.t {
            let mut chave=[(T::default(),T::default(),T::default());3];
            for k in 0..3 { let v=m.v[t[k] as usize];
                chave[k]=(quantizar(v[0])?,quantizar(v[1])?,quantizar(v[2])?); }
            chave.sort();
            chaves.push(chave);
        }
        chaves.sort_unstable();
        Some(chaves.windows(2).filter(|w|w[0]==w[1]).count())
    }
    let coplanares=contar_duplicadas(m,&|v:f32|
            i32::try_from((v*100.0).round() as i64).ok())
        .unwrap_or_else(|| contar_duplicadas(m,&|v:f32|
            Some((v*100.0).round() as i64)).unwrap_or(0));
    (degeneradas,para_baixo,coplanares)
}
// Numero com 4 casas decimais direto no buffer, sem passar pela
// maquinaria de formatacao a cada vertice: OBJ de mundo tem mais de
// um milhao de linhas e formatar era fatia grande do tempo total.
// Mesmo texto que {:.4} para a faixa de coordenadas do gerador.
fn empurrar_fixo4(buf:&mut Vec<u8>,valor:f32) {
    if !valor.is_finite() || valor.abs()>1.0e12 {
        buf.extend_from_slice(format!("{valor:.4}").as_bytes());
        return;
    }
    let escalado=(valor as f64*10000.0).round() as i64;
    if escalado<0 || (escalado==0 && valor.is_sign_negative()) {
        buf.push(b'-');
    }
    let absoluto=escalado.unsigned_abs();
    empurrar_u64(buf,absoluto/10000);
    buf.push(b'.');
    let fracao=absoluto%10000;
    for casa in [1000u64,100,10,1] {
        buf.push(b'0'+(fracao/casa%10) as u8);
    }
}
fn empurrar_u64(buf:&mut Vec<u8>,mut valor:u64) {
    let mut digitos=[0u8;20]; let mut n=0;
    loop {
        digitos[n]=b'0'+(valor%10) as u8; n+=1; valor/=10;
        if valor==0 { break; }
    }
    for i in (0..n).rev() { buf.push(digitos[i]); }
}
fn normal_face(m:&Mesh,t:&[u32;3])->[f32;3] {
    let (a,b,c)=(m.v[t[0] as usize],m.v[t[1] as usize],m.v[t[2] as usize]);
    let u=[b[0]-a[0],b[1]-a[1],b[2]-a[2]]; let v=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];
    let n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
    let l=(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]).sqrt().max(1e-9);
    [n[0]/l,n[1]/l,n[2]/l]
}
fn escrever_obj(m:&Mesh,base:&Path,estilo:&Estilo,buffer_bytes:usize)
    ->Result<(),String> {
    // Contagem do MARDUK03 e u32 por contrato: estouro vira erro
    // limpo, nunca truncamento silencioso em 32 bits.
    let total_v=u32::try_from(m.v.len())
        .map_err(|_|"vertices acima do limite u32 do MARDUK03".to_string())?;
    let total_t=u32::try_from(m.t.len())
        .map_err(|_|"triangulos acima do limite u32 do MARDUK03".to_string())?;
    let nome_mtl=base.file_name().map(|s|s.to_string_lossy().into_owned())
        .unwrap_or_else(||"cidade".into());
    // Normal por face calculada na hora, sem vetor de normais:
    // vertice duplicado por primitiva ja permite vn direto.
    let caminho_obj=base.with_extension("obj");
    let arquivo=File::create(&caminho_obj)
        .map_err(|e|format!("nao consegui gravar {}: {e}",caminho_obj.display()))?;
    let mut obj=BufWriter::with_capacity(buffer_bytes,arquivo);
    let gravar_obj=|obj:&mut BufWriter<File>|->Result<(),String>{
        let erro=|e:std::io::Error|format!("nao consegui gravar {}: {e}",
                                           caminho_obj.display());
        let mut buf:Vec<u8>=Vec::with_capacity(1<<16);
        let despejar=|obj:&mut BufWriter<File>,buf:&mut Vec<u8>|
            ->Result<(),String>{
            obj.write_all(buf).map_err(|e|format!(
                "nao consegui gravar {}: {e}",caminho_obj.display()))?;
            buf.clear();
            Ok(())
        };
        buf.extend_from_slice(format!("mtllib {nome_mtl}.mtl\n").as_bytes());
        for v in &m.v {
            buf.extend_from_slice(b"v ");
            empurrar_fixo4(&mut buf,v[0]); buf.push(b' ');
            empurrar_fixo4(&mut buf,v[1]); buf.push(b' ');
            empurrar_fixo4(&mut buf,v[2]); buf.push(b'\n');
            if buf.len()>=(1<<16) { despejar(obj,&mut buf)?; }
        }
        for (t,_) in &m.t {
            let n=normal_face(m,t);
            buf.extend_from_slice(b"vn ");
            empurrar_fixo4(&mut buf,n[0]); buf.push(b' ');
            empurrar_fixo4(&mut buf,n[1]); buf.push(b' ');
            empurrar_fixo4(&mut buf,n[2]); buf.push(b'\n');
            if buf.len()>=(1<<16) { despejar(obj,&mut buf)?; }
        }
        let grupos: BTreeMap<usize,&str> = m.grupos.iter()
            .map(|(nome,inicio)| (*inicio,nome.as_str())).collect();
        let mut atual=None;
        for (i,(t,mat)) in m.t.iter().enumerate() {
            if let Some(grupo)=grupos.get(&i) {
                buf.extend_from_slice(format!("o {grupo}\n").as_bytes());
                atual=None;
            }
            if atual!=Some(*mat) {
                buf.extend_from_slice(
                    format!("usemtl {}\n",MATS[*mat].1).as_bytes());
                atual=Some(*mat);
            }
            buf.extend_from_slice(b"f ");
            for (k,idx) in t.iter().enumerate() {
                if k>0 { buf.push(b' '); }
                empurrar_u64(&mut buf,*idx as u64+1);
                buf.extend_from_slice(b"//");
                empurrar_u64(&mut buf,i as u64+1);
            }
            buf.push(b'\n');
            if buf.len()>=(1<<16) { despejar(obj,&mut buf)?; }
        }
        despejar(obj,&mut buf)?;
        obj.flush().map_err(erro)
    };
    gravar_obj(&mut obj)?;
    drop(obj);
    let mut mtl=String::new();
    for (i,(_,nome,_)) in MATS.iter().enumerate() {
        let c=estilo.paleta[i];
        mtl+=&format!("newmtl {nome}\nKd {:.4} {:.4} {:.4}\n",c[0] as f32/255.0,c[1] as f32/255.0,c[2] as f32/255.0);
    }
    fs::write(base.with_extension("mtl"),mtl.as_bytes())
        .map_err(|e|format!("nao consegui gravar o mtl: {e}"))?;
    // MARDUK03 em fluxo, little-endian explicito: arquivo inteiro
    // num Vec era dezenas de MiB de pico em mundo grande.
    let caminho_bin=base.with_extension("bin");
    let arquivo=File::create(&caminho_bin)
        .map_err(|e|format!("nao consegui gravar {}: {e}",caminho_bin.display()))?;
    let mut bin=BufWriter::with_capacity(buffer_bytes,arquivo);
    let erro_bin=|e:std::io::Error|format!(
        "nao consegui gravar {}: {e}",caminho_bin.display());
    bin.write_all(b"MARDUK03").map_err(erro_bin)?;
    bin.write_all(&total_v.to_le_bytes()).map_err(erro_bin)?;
    bin.write_all(&total_t.to_le_bytes()).map_err(erro_bin)?;
    let mut bloco:Vec<u8>=Vec::with_capacity(1<<16);
    for v in &m.v {
        for x in v { bloco.extend_from_slice(&x.to_le_bytes()); }
        if bloco.len()>=(1<<16) {
            bin.write_all(&bloco).map_err(erro_bin)?; bloco.clear();
        }
    }
    for (t,mat) in &m.t {
        for idx in t { bloco.extend_from_slice(&idx.to_le_bytes()); }
        bloco.extend_from_slice(&(*mat as u32).to_le_bytes());
        for x in normal_face(m,t) {
            bloco.extend_from_slice(&x.to_le_bytes());
        }
        if bloco.len()>=(1<<16) {
            bin.write_all(&bloco).map_err(erro_bin)?; bloco.clear();
        }
    }
    bin.write_all(&bloco).map_err(erro_bin)?;
    bin.flush().map_err(erro_bin)
}
fn hash_mesh(m:&Mesh)->u64 { let mut h=0xcbf29ce484222325u64;
    for v in &m.v { for x in v { h^=x.to_bits() as u64; h=h.wrapping_mul(0x100000001b3); } }
    for (t,mat) in &m.t { for i in t { h^=*i as u64; h=h.wrapping_mul(0x100000001b3); } h^=*mat as u64; }
    h }

const AJUDA: &str = "\
Marduk Open Structures Generator
uso: marduk [opcoes]

  --bin mundo.bin     mundo do Enki (TMNKWRLD formato 2); assentamentos
                      de todo tamanho nascem espalhados pelos sitios
                      viaveis do mundo inteiro, capital no melhor sitio,
                      e saem em coordenadas do mundo, x e z em metros,
                      y altura absoluta, um grupo OBJ por assentamento
  --centro x,z        centro manual da capital, em metros (exige --bin);
                      os demais assentamentos seguem pelo mundo
  --semente N         semente da cidade (padrao 7)
  --dados pesos.csv   tabela de pesos (padrao dados/pesos.csv)
  --estilo nome       mesopotamico, vila, deserto ou costeiro
                      (padrao mesopotamico; muda paleta e telhado)
  --nucleos fracao    1/8, 1/4, 1/2, todos ou um numero de nucleos;
                      reexecuta com taskset quando ha, e
                      OMP_NUM_THREADS acompanha. Sem taskset, como
                      no Solaris, segue so com o teto de threads
  --perfil nome       hardware CPU-only: auto, minimo, baixo, medio
                      ou alto. Auto le RAM, nucleos, ponteiro e
                      arquitetura. Minimo e classe EeePC 701, alto
                      e classe ThinkPad P. Ambiente MARDUK_PERFIL
                      vale quando a CLI nao fala
  --max-assentamentos N
                      teto de assentamentos planejados, 1 a 24
  --max-objetos N     orcamento estimado de objetos do plano
  --amostra-mundo N   lado maximo da amostra do mundo, 64 a 2048
  --preview LxA       tamanho do preview que o manifesto recomenda
                      ao Java, por exemplo 640x400
  --saida pasta       pasta de saida (padrao saida)
  --fixture-enki arq  grava um mundo fixture pequeno no formato real
  --help              esta ajuda

Sem --bin uma cidade local sai em coordenadas locais, origem no
zigurate. Com --bin o manifesto traz coordenadas mundo_enki, a lista
de assentamentos com a capital primeiro, e o EET usa deslocamento
zero.
";

struct Opcoes {
    semente: u64,
    dados: String,
    bin: Option<PathBuf>,
    centro: Option<(f32, f32)>,
    estilo: Estilo,
    nucleos: Option<String>,
    perfil: Option<String>,
    max_assentamentos: Option<usize>,
    max_objetos: Option<usize>,
    amostra_mundo: Option<usize>,
    preview: Option<(usize, usize)>,
    saida: PathBuf,
    fixture: Option<PathBuf>,
}
fn analisar_args() -> Result<Option<Opcoes>, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut op = Opcoes {
        semente: 7,
        dados: "dados/pesos.csv".into(),
        bin: None,
        centro: None,
        estilo: estilo_por_nome("mesopotamico").unwrap(),
        nucleos: None,
        perfil: None,
        max_assentamentos: None,
        max_objetos: None,
        amostra_mundo: None,
        preview: None,
        saida: PathBuf::from("saida"),
        fixture: None,
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let valor = |i: &usize| -> Result<String, String> {
            args.get(i + 1).cloned()
                .ok_or_else(|| format!("opcao {arg} pede um valor"))
        };
        match arg {
            "--help" | "-h" | "help" => {
                print!("{AJUDA}");
                return Ok(None);
            }
            "--semente" => {
                let v = valor(&i)?;
                op.semente = v.parse()
                    .map_err(|_| format!("semente invalida: {v}"))?;
                i += 2;
            }
            "--dados" => { op.dados = valor(&i)?; i += 2; }
            "--bin" => { op.bin = Some(PathBuf::from(valor(&i)?)); i += 2; }
            "--centro" => {
                let v = valor(&i)?;
                let partes: Vec<&str> = v.split(',').collect();
                if partes.len() != 2 {
                    return Err(format!("centro invalido: {v}, esperado x,z em metros"));
                }
                let x: f32 = partes[0].trim().parse()
                    .map_err(|_| format!("centro invalido: {v}"))?;
                let z: f32 = partes[1].trim().parse()
                    .map_err(|_| format!("centro invalido: {v}"))?;
                if !x.is_finite() || !z.is_finite() {
                    return Err(format!("centro invalido: {v}"));
                }
                op.centro = Some((x, z));
                i += 2;
            }
            "--estilo" => {
                let v = valor(&i)?;
                op.estilo = estilo_por_nome(&v).ok_or_else(|| format!(
                    "estilo desconhecido: {v} (mesopotamico, vila, deserto, costeiro)"))?;
                i += 2;
            }
            "--nucleos" => { op.nucleos = Some(valor(&i)?); i += 2; }
            "--perfil" => { op.perfil = Some(valor(&i)?); i += 2; }
            "--max-assentamentos" => {
                let v = valor(&i)?;
                let n: usize = v.parse().map_err(|_|
                    format!("max-assentamentos invalido: {v}"))?;
                if !(1..=24).contains(&n) {
                    return Err(format!(
                        "max-assentamentos fora de 1 a 24: {v}"));
                }
                op.max_assentamentos = Some(n);
                i += 2;
            }
            "--max-objetos" => {
                let v = valor(&i)?;
                let n: usize = v.parse().map_err(|_|
                    format!("max-objetos invalido: {v}"))?;
                if n == 0 {
                    return Err("max-objetos invalido: 0".into());
                }
                op.max_objetos = Some(n);
                i += 2;
            }
            "--amostra-mundo" => {
                let v = valor(&i)?;
                let n: usize = v.parse().map_err(|_|
                    format!("amostra-mundo invalida: {v}"))?;
                if !(64..=2048).contains(&n) {
                    return Err(format!(
                        "amostra-mundo fora de 64 a 2048: {v}"));
                }
                op.amostra_mundo = Some(n);
                i += 2;
            }
            "--preview" => {
                op.preview = Some(hardware::analisar_preview(&valor(&i)?)?);
                i += 2;
            }
            "--saida" => { op.saida = PathBuf::from(valor(&i)?); i += 2; }
            "--fixture-enki" => {
                op.fixture = Some(PathBuf::from(valor(&i)?));
                i += 2;
            }
            outro => return Err(format!("opcao desconhecida: {outro}\n{AJUDA}")),
        }
    }
    if op.centro.is_some() && op.bin.is_none() {
        return Err("--centro exige --bin, centro e coordenada do mundo".into());
    }
    Ok(Some(op))
}

// Nucleos: fracao do total, todos ou numero direto. Com a opcao dada, o
// processo se reexecuta sob taskset com guarda no ambiente, para nao
// reexecutar em loop, e OMP_NUM_THREADS acompanha para o Fortran.
fn aplicar_nucleos(spec: &Option<String>, teto: usize)
    -> Result<(usize, usize), String> {
    // Depois da reexecucao sob taskset, a afinidade ja vem cortada e
    // available_parallelism enxerga so os nucleos aplicados. Os numeros
    // originais viajam no ambiente para o manifesto nao mentir.
    if env::var_os("MARDUK_NUCLEOS_GUARDA").is_some() {
        let aplicados = env::var("MARDUK_NUCLEOS_APLICADOS")
            .ok().and_then(|v| v.parse().ok());
        let total = env::var("MARDUK_NUCLEOS_TOTAL")
            .ok().and_then(|v| v.parse().ok());
        if let (Some(a), Some(t)) = (aplicados, total) {
            return Ok((a, t));
        }
    }
    let total = std::thread::available_parallelism()
        .map(|n| n.get()).unwrap_or(1);
    let Some(spec) = spec else {
        let aplicados = total.min(teto).max(1);
        env::set_var("OMP_NUM_THREADS", aplicados.to_string());
        return Ok((aplicados, total));
    };
    let pedidos = match spec.as_str() {
        "todos" => total,
        "1/2" => (total / 2).max(1),
        "1/4" => (total / 4).max(1),
        "1/8" => (total / 8).max(1),
        outro => {
            let n: usize = outro.parse().map_err(|_| format!(
                "nucleos invalido: {outro} (1/8, 1/4, 1/2, todos ou numero)"))?;
            if n == 0 {
                return Err("nucleos invalido: 0".into());
            }
            n.min(total)
        }
    };
    // Teto do perfil manda mesmo com --nucleos explicito: para
    // usar mais threads, sobe o perfil. Um nucleo so nao precisa
    // de taskset, e todos os nucleos tambem nao.
    let aplicados = pedidos.min(teto).max(1);
    env::set_var("OMP_NUM_THREADS", aplicados.to_string());
    if aplicados > 1 && aplicados < total
        && env::var_os("MARDUK_NUCLEOS_GUARDA").is_none() {
        // Prova o taskset antes de reexecutar: em maquina com
        // afinidade ja cortada para outros nucleos, taskset -c 0-N
        // falha e a geracao inteira morria junto, sem gerar nada.
        // Com a prova, falha vira aviso e segue so com OMP.
        let lista = format!("0-{}", aplicados - 1);
        let prova = Command::new("taskset")
            .arg("-c").arg(&lista).arg("true")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match prova {
            Ok(status) if status.success() => {
                let exe = env::current_exe()
                    .map_err(|e| format!("nao achei o proprio binario: {e}"))?;
                let resultado = Command::new("taskset")
                    .arg("-c").arg(&lista)
                    .arg(&exe)
                    .args(env::args().skip(1))
                    .env("MARDUK_NUCLEOS_GUARDA", "1")
                    .env("MARDUK_NUCLEOS_APLICADOS", aplicados.to_string())
                    .env("MARDUK_NUCLEOS_TOTAL", total.to_string())
                    .env("OMP_NUM_THREADS", aplicados.to_string())
                    .status();
                match resultado {
                    Ok(status) => std::process::exit(status.code().unwrap_or(1)),
                    Err(e) => eprintln!(
                        "aviso: taskset nao rodou ({e}); seguindo com OMP_NUM_THREADS={aplicados}"),
                }
            }
            Ok(_) => eprintln!(
                "aviso: taskset nao aceitou os nucleos {lista} nesta maquina; seguindo com OMP_NUM_THREADS={aplicados}"),
            Err(e) => eprintln!(
                "aviso: taskset nao rodou ({e}); seguindo com OMP_NUM_THREADS={aplicados}"),
        }
    }
    Ok((aplicados, total))
}

fn escapar_json(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '\\' => saida.push_str("\\\\"),
            '"' => saida.push_str("\\\""),
            '\n' => saida.push_str("\\n"),
            '\r' => saida.push_str("\\r"),
            '\t' => saida.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                saida.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => saida.push(c),
        }
    }
    saida
}

fn executar() -> Result<(), String> {
    let Some(op) = analisar_args()? else {
        return Ok(());
    };
    if let Some(fixture) = &op.fixture {
        return gerar_fixture(fixture);
    }
    let mut hw = hardware::resolver(op.perfil.as_deref())?;
    if let Some(n) = op.max_assentamentos {
        hw.max_assentamentos = n;
    }
    if let Some(n) = op.max_objetos {
        hw.max_objetos = n;
    }
    if let Some(n) = op.amostra_mundo {
        hw.amostra_mundo_lado = n;
    }
    if let Some((l, a)) = op.preview {
        hw.preview_largura = l;
        hw.preview_altura = a;
    }
    let (nucleos_aplicados, nucleos_total) =
        aplicar_nucleos(&op.nucleos, hw.nucleos_limite)?;
    eprintln!("hardware: perfil {} ({}) ram {:?} MiB nucleos {}/{} amostra {} assentamentos ate {} objetos ate {} preview {}x{} raster {}",
              hw.nivel.nome(), hw.origem, hw.ram_total_mib,
              nucleos_aplicados, nucleos_total, hw.amostra_mundo_lado,
              hw.max_assentamentos, hw.max_objetos,
              hw.preview_largura, hw.preview_altura,
              hardware::raster_fonte());
    let inicio = Instant::now();
    let (versao, pesos, hash_dados) = ler_pesos(&op.dados)?;

    // Com mundo: muitos assentamentos espalhados, capital primeiro.
    // Sem mundo: uma cidade local na origem, como sempre.
    struct Resumo {
        nome: String,
        tipo: &'static str,
        terreno: &'static str,
        cx: f32,
        cz: f32,
        cota: f32,
        raio: f32,
        objetos: usize,
        casas: usize,
        distancia_agua_m: f32,
        corrego_m: f32,
        corrego_ligado: bool,
        rio_natural: bool,
        grade_agua_muralha: bool,
        margem_casa_borda_m: f32,
        depth: i32,
        pai: Option<usize>,
        forma: (f32, f32, f32, f32),
    }
    let mut mesh = Mesh::default();
    let mut mesh_lod1 = Mesh::default();
    let mut resumos: Vec<Resumo> = Vec::new();
    let mut hashes_casas: BTreeSet<u64> = BTreeSet::new();
    let mut total_objetos = 0usize;
    let mut total_casas = 0usize;
    let mut pares = 0usize;
    let mut maior = 0f32;
    let mut alcancados = 0usize;
    let mut total_conectividade = 0usize;
    let mut rejeitados = 0usize;
    let mut custo_soma = 0.0f64;
    let mut contagem: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut hashes_observados: BTreeSet<u64> = BTreeSet::new();
    let mut deterministico = false;
    let mut zonas_globais: Vec<ZonaLimpeza> = Vec::new();
    let mut caminhos_rede: Vec<CaminhoRede> = Vec::new();
    let mut sitio_json = ",\"coordenadas\":\"local\"".to_string();

    // Gera um assentamento nos dois LODs, ou so no LOD1 repetido nos
    // dois arquivos quando ele e pequeno, e junta nas malhas do mundo.
    // Devolve a malha principal transformada, para a prova da capital.
    let mut gerar_assentamento = |indice: usize, plano: &Plano, ctx: &Contexto,
                                  semente: u64,
                                  hashes_casas: &mut BTreeSet<u64>|
        -> Mesh {
        let perfil = ctx.perfil;
        let grupo = format!("assentamento_{indice}_{}", plano.tipo);
        let cota = ctx.base();
        let forma = forma_assentamento(plano, op.semente, indice);
        let (mut principal, mut lod1) =
            if plano.tipo == "capital" || plano.tipo == "cidade" {
                let (g0, g1) = if nucleos_aplicados >= 2 {
                    std::thread::scope(|escopo| {
                        let lod1 = escopo.spawn(||
                            gerar(1, semente, &pesos, ctx, hashes_casas));
                        let g0 = gerar(0, semente, &pesos, ctx, hashes_casas);
                        let g1 = lod1.join()
                            .expect("thread do LOD1 panickou");
                        (g0, g1)
                    })
                } else {
                    (gerar(0, semente, &pesos, ctx, hashes_casas),
                     gerar(1, semente, &pesos, ctx, hashes_casas))
                };
                *hashes_casas = g0.hashes.clone();
                (g0, g1)
            } else {
                // Pequeno usa a malha LOD1 nos dois arquivos: tamanho e
                // tempo sob controle, casa continua tamanho real.
                let g1 = gerar(1, semente, &pesos, ctx, hashes_casas);
                *hashes_casas = g1.hashes.clone();
                let copia = Geracao {
                    mesh: g1.mesh.clone(),
                    objs: g1.objs.clone(),
                    zonas_limpeza: g1.zonas_limpeza.clone(),
                    custo_medio: g1.custo_medio,
                    lotes_rejeitados_terreno: g1.lotes_rejeitados_terreno,
                    hashes: g1.hashes.clone(),
                };
                (copia, g1)
            };
        let casas = principal.objs.iter()
            .filter(|o| o.tipo == "casa").count();
        let (pares_i, maior_i) = transposicao(&principal.objs);
        let (alc_i, total_i) = conectividade(&principal.objs, &perfil);
        pares += pares_i;
        maior = maior.max(maior_i);
        alcancados += alc_i;
        total_conectividade += total_i;
        rejeitados += principal.lotes_rejeitados_terreno;
        custo_soma += principal.custo_medio;
        total_objetos += principal.objs.len();
        total_casas += casas;
        for o in &principal.objs {
            *contagem.entry(o.tipo).or_insert(0) += 1;
            if o.tipo == "casa" {
                hashes_observados.insert(o.hash);
            }
        }
        eprintln!("assentamento {indice} {} {} {} centro {:.0},{:.0} cota {:.1} raio {:.0} objetos {} casas {}",
                  plano.nome, plano.tipo, plano.terreno, plano.cx, plano.cz,
                  cota, plano.raio, principal.objs.len(), casas);
        resumos.push(Resumo {
            nome: plano.nome.clone(), tipo: plano.tipo,
            terreno: plano.terreno, cx: plano.cx, cz: plano.cz,
            cota, raio: plano.raio, objetos: principal.objs.len(), casas,
            distancia_agua_m: ctx.distancia_agua_m,
            // Comprimento na escala final da forma, nao na local:
            // assentamento alongado tem corrego mais longo no mundo.
            corrego_m: 0.0f32 + ctx.corregos.iter().map(|c| c.windows(2)
                .map(|w| ((w[1].0 - w[0].0) * forma.0)
                    .hypot((w[1].1 - w[0].1) * forma.1))
                .sum::<f32>()).sum::<f32>(),
            corrego_ligado: !ctx.corregos.is_empty(),
            rio_natural: ctx.rio_natural,
            grade_agua_muralha: perfil.muralha && perfil.canal,
            margem_casa_borda_m: MARGEM_CASA_BORDA,
            depth: plano.depth,
            pai: plano.pai,
            forma,
        });
        // Zonas locais viram coordenadas da malha final com a mesma
        // forma do assentamento. Raio e largura usam a maior escala
        // dos eixos para a elipse nao deixar arvore na rua.
        {
            let (sx,sz,rot,_)=forma;
            let (cos,sin)=(rot.cos(),rot.sin());
            let escala=sx.abs().max(sz.abs());
            let ponto=|x:f32,z:f32| {
                let (x,z)=(x*sx,z*sz);
                (plano.cx+cos*x-sin*z,plano.cz+sin*x+cos*z)
            };
            for zona in &principal.zonas_limpeza {
                zonas_globais.push(match *zona {
                    ZonaLimpeza::Circulo{x,z,raio} => {
                        let (x,z)=ponto(x,z);
                        ZonaLimpeza::Circulo{x,z,raio:raio*escala}
                    }
                    ZonaLimpeza::Segmento{x0,z0,x1,z1,largura} => {
                        let (x0,z0)=ponto(x0,z0); let (x1,z1)=ponto(x1,z1);
                        ZonaLimpeza::Segmento{x0,z0,x1,z1,largura:largura*escala}
                    }
                });
            }
        }
        transformar(&mut principal.mesh, plano, cota, forma);
        transformar(&mut lod1.mesh, plano, cota, forma);
        mesh.anexar(&principal.mesh, &grupo);
        mesh_lod1.anexar(&lod1.mesh, &grupo);
        principal.mesh
    };

    match &op.bin {
        Some(path) => {
            let (info, amostra) = ler_mundo(path, hw.amostra_mundo_lado)?;
            eprintln!("mundo {} grade {} lado {:.0} m mar {:.2} m amostra {}x{} celula {:.2} m",
                      info.arquivo, info.grade, info.mundo_m, info.mar_m,
                      amostra.sn, amostra.sn, amostra.celula);
            let mut planos = plano_assentamentos(&info, &amostra, op.semente,
                                              op.centro, &hw)?;
            caminhos_rede = rede_caminhos(&info,&amostra,&mut planos,op.semente,hw.grade_caminho_lado);
            eprintln!("rede de caminhos: {} ligacoes, depth maximo {}, todos ligados {}",
                caminhos_rede.len(),
                planos.iter().map(|p|p.depth).max().unwrap_or(0),
                planos.iter().all(|p|p.depth>=0));
            let info = std::sync::Arc::new(info);
            let amostra = std::sync::Arc::new(amostra);
            let mut hash_capital = 0u64;
            let mut ctx_capital: Option<Contexto> = None;
            for (i, plano) in planos.iter().enumerate() {
                let sitio = montar_sitio(path, &info, &amostra, plano,
                                         hw.retalho_passo_min_m)?;
                let forma_ctx = forma_assentamento(plano, op.semente, i);
                // Rio natural dentro da pegada manda na agua: nao
                // nasce corrego artificial paralelo, o caminho cruza
                // o rio de verdade com ponte estrutural.
                let mut pontos_rio=0usize;
                let alcance=plano.raio*0.88;
                let passo=(amostra.celula*0.75).max(8.0);
                let mut yy=-alcance;
                while yy<=alcance {
                    let mut xx=-alcance;
                    while xx<=alcance {
                        if xx*xx+yy*yy<=alcance*alcance {
                            let (wx,wz)=(plano.cx+xx,plano.cz+yy);
                            if sitio.mascara_real(wx,wz)==1
                                && (sitio.rio_real(wx,wz)>0.30
                                    || sitio.agua_real(wx,wz)
                                        > sitio.altura_real(wx,wz)+0.20) {
                                pontos_rio+=1;
                            }
                        }
                        xx+=passo;
                    }
                    yy+=passo;
                }
                let rio_natural=pontos_rio>=3;
                let corregos = if rio_natural {
                    Vec::new()
                } else {
                    corregos_do_plano(&info, &amostra, plano, forma_ctx)
                };
                let ctx = Contexto {
                    estilo: op.estilo.clone(),
                    sitio: Some(sitio),
                    perfil: Perfil::por_tipo(plano.tipo),
                    corregos,
                    distancia_agua_m: plano.distancia_agua_m,
                    rio_natural,
                };
                // Entropia por assentamento: semente derivada da semente
                // do mundo e do indice. A capital usa a semente pura.
                let semente = if i == 0 {
                    op.semente
                } else {
                    splitmix(op.semente
                        ^ (i as u64).wrapping_mul(0x9e3779b97f4a7c15)
                        ^ 0x617373656e74)
                };
                let principal = gerar_assentamento(i, plano, &ctx, semente,
                                                   &mut hashes_casas);
                if i == 0 {
                    hash_capital = hash_mesh(&principal);
                    ctx_capital = Some(ctx);
                }
            }
            // Rede desenhada depois dos assentamentos, grupos proprios
            // por ligacao nos dois LODs, zonas de limpeza somadas.
            {
                let (grupos,zonas)=desenhar_rede(&info,&amostra,&planos,
                    &mut caminhos_rede,0);
                zonas_globais.extend(zonas);
                for (grupo,malha) in &grupos { mesh.anexar(malha,grupo); }
                let mut copia=caminhos_rede.clone();
                for c in &mut copia { c.pontes.clear(); }
                let (grupos1,_)=desenhar_rede(&info,&amostra,&planos,&mut copia,1);
                for (grupo,malha) in &grupos1 { mesh_lod1.anexar(malha,grupo); }
                eprintln!("rede geometria: {} grupos, {} pontes estruturais, {} zonas de limpeza",
                    grupos.len(),
                    caminhos_rede.iter().map(|c|c.pontes.len()).sum::<usize>(),
                    zonas_globais.len());
            }
            // Determinismo sem gerar o mundo duas vezes: regenera so a
            // capital e compara o hash. O validar.sh ainda compara o
            // hash da malha inteira entre execucoes. A forma e a da
            // capital de verdade: capital em costa, rio ou vale e
            // alongada e girada, e identidade aqui fazia o manifesto
            // dizer nao deterministico numa geracao deterministica.
            if let Some(ctx) = &ctx_capital {
                let vazios = BTreeSet::new();
                let mut regen = gerar(0, op.semente, &pesos, ctx, &vazios);
                transformar(&mut regen.mesh, &planos[0], ctx.base(),
                            forma_assentamento(&planos[0], op.semente, 0));
                deterministico = hash_mesh(&regen.mesh) == hash_capital;
            }
            let capital = &resumos[0];
            sitio_json = format!(
                ",\"coordenadas\":\"mundo_enki\",\"centro_mundo_x\":{:.3},\"centro_mundo_z\":{:.3},\"cota_base_m\":{:.3},\"mundo_arquivo\":\"{}\",\"mundo_chave\":\"{:016x}\",\"mundo_grade\":{},\"mundo_m\":{:.3},\"mar_m\":{:.3}",
                capital.cx, capital.cz, capital.cota,
                escapar_json(&info.arquivo), info.chave, info.grade,
                info.mundo_m, info.mar_m);
        }
        None => {
            let mut usados = BTreeSet::new();
            let plano = Plano {
                nome: nome_assentamento(op.semente, 0, &mut usados),
                tipo: "capital", terreno: "planicie",
                cx: 0.0, cz: 0.0,
                raio: Perfil::por_tipo("capital").raio, orientacao: 0.0,
                distancia_agua_m: f32::INFINITY,
                depth: 0, pai: None,
            };
            let ctx = Contexto {
                estilo: op.estilo.clone(),
                sitio: None,
                perfil: Perfil::por_tipo("capital"),
                corregos: Vec::new(),
                distancia_agua_m: f32::INFINITY,
                rio_natural: false,
            };
            let principal = gerar_assentamento(0, &plano, &ctx, op.semente,
                                               &mut hashes_casas);
            let vazios = BTreeSet::new();
            let regen = gerar(0, op.semente, &pesos, &ctx, &vazios);
            deterministico = hash_mesh(&regen.mesh) == hash_mesh(&principal);
        }
    }

    fs::create_dir_all(&op.saida)
        .map_err(|e| format!("nao consegui criar {}: {e}", op.saida.display()))?;
    {
        let mut limpeza=String::from("tipo,x,z,raio_ou_largura,x1,z1\n");
        for zona in &zonas_globais {
            match *zona {
                ZonaLimpeza::Circulo{x,z,raio} =>
                    limpeza+=&format!("circulo,{x:.3},{z:.3},{raio:.3},,\n"),
                ZonaLimpeza::Segmento{x0,z0,x1,z1,largura} =>
                    limpeza+=&format!("segmento,{x0:.3},{z0:.3},{largura:.3},{x1:.3},{z1:.3}\n"),
            }
        }
        fs::write(op.saida.join("limpeza-arvores.csv"),limpeza)
            .map_err(|e|format!("nao consegui gravar limpeza-arvores.csv: {e}"))?;
    }
    if nucleos_aplicados >= 2 {
        std::thread::scope(|escopo| -> Result<(), String> {
            let lod1 = escopo.spawn(|| escrever_obj(
                &mesh_lod1, &op.saida.join("cidade-lod1"), &op.estilo,
                hw.buffer_escrita_bytes));
            escrever_obj(&mesh, &op.saida.join("cidade"), &op.estilo,
                         hw.buffer_escrita_bytes)?;
            lod1.join().expect("thread de escrita do LOD1 panickou")
        })?;
    } else {
        escrever_obj(&mesh, &op.saida.join("cidade"), &op.estilo,
                     hw.buffer_escrita_bytes)?;
        escrever_obj(&mesh_lod1, &op.saida.join("cidade-lod1"), &op.estilo,
                     hw.buffer_escrita_bytes)?;
    }
    let unicas = hashes_observados.len();
    let (degeneradas, para_baixo, coplanares) = auditar(&mesh);
    let mut csv = String::from("arquetipo,peso_base,peso_centro,peso_margem,custo,observados\n");
    for a in &pesos {
        csv += &format!("{},{},{},{},{},{}\n", a.nome, a.base, a.centro,
                        a.margem, a.custo, contagem.get(a.nome).copied().unwrap_or(0));
    }
    fs::write(op.saida.join("validacao.csv"), csv)
        .map_err(|e| format!("nao consegui gravar a validacao: {e}"))?;
    let instancias: Vec<String> = mesh.instancias.iter()
        .map(|(k, v)| format!("\"{k}\":{v}")).collect();
    let assentamentos: Vec<String> = resumos.iter().map(|r| format!(
        "{{\"nome\":\"{}\",\"tipo\":\"{}\",\"terreno\":\"{}\",\"centro_mundo_x\":{:.3},\"centro_mundo_z\":{:.3},\"cota_base_m\":{:.3},\"raio_m\":{:.3},\"objetos\":{},\"casas\":{},\"distancia_agua_m\":{},\"corrego_m\":{:.1},\"corrego_ligado\":{},\"rio_natural\":{},\"grade_agua_muralha\":{},\"margem_casa_borda_m\":{:.1},\"depth\":{},\"pai\":{}}}",
        escapar_json(&r.nome), r.tipo, r.terreno, r.cx, r.cz, r.cota,
        r.raio, r.objetos, r.casas,
        if r.distancia_agua_m.is_finite() {
            format!("{:.1}", r.distancia_agua_m)
        } else { "null".to_string() },
        r.corrego_m, r.corrego_ligado, r.rio_natural,
        r.grade_agua_muralha, r.margem_casa_borda_m, r.depth,
        r.pai.map(|v|v.to_string()).unwrap_or_else(||"null".to_string()))).collect();
    let caminhos_json: Vec<String> = caminhos_rede.iter().map(|c| {
        let pontos:Vec<String>=c.pontos.iter()
            .map(|p|format!("[{:.1},{:.1}]",p.0,p.1)).collect();
        let pontes:Vec<String>=c.pontes.iter().map(|ponte| {
            let d=&ponte.dimensao;
            format!("{{\"centro_x\":{:.1},\"centro_z\":{:.1},\"vao_m\":{:.2},\"largura_m\":{:.2},\"altura_viga_m\":{:.2},\"pilastras\":{},\"espacamento_pilastra_m\":{:.2},\"largura_pilastra_m\":{:.2},\"guarda_corpo_m\":{:.2}}}",
                ponte.centro.0,ponte.centro.1,d.vao_m,d.largura_m,
                d.altura_viga_m,d.pilastras,d.espacamento_pilastra_m,
                d.largura_pilastra_m,d.guarda_corpo_m)
        }).collect();
        format!("{{\"de\":{},\"para\":{},\"depth\":{},\"classe\":\"{}\",\"largura_m\":{:.2},\"elaborado\":{},\"extra\":{},\"comprimento_m\":{:.1},\"pontos\":[{}],\"pontes\":[{}]}}",
            c.de,c.para,c.depth,c.classe,c.largura,c.elaborado,c.extra,
            c.comprimento_m,pontos.join(","),pontes.join(","))
    }).collect();
    let rede_json=format!(
        ",\"rede_caminhos\":{{\"ligacoes\":{},\"extras_vilas\":{},\"pontes_estruturais\":{},\"zonas_limpeza_arvores\":{},\"todos_ligados\":{},\"depth_maximo\":{}}},\"caminhos\":[{}]",
        caminhos_rede.len(),
        caminhos_rede.iter().filter(|c|c.extra).count(),
        caminhos_rede.iter().map(|c|c.pontes.len()).sum::<usize>(),
        zonas_globais.len(),
        resumos.iter().all(|r|r.depth>=0),
        resumos.iter().map(|r|r.depth).max().unwrap_or(0),
        caminhos_json.join(","));
    // Plataforma com a forma do assentamento: raio interno e fim da
    // transicao sao medidos no espaco local, antes de escala e
    // rotacao. Sem escala_x, escala_z e rotacao o amostrador
    // aplicava circulo onde a malha e elipse girada. Os campos
    // antigos ficam, com o mesmo significado, para quem ja le.
    let plataformas: Vec<String> = resumos.iter().map(|r| {
        let p = Perfil::por_tipo(r.tipo);
        format!("{{\"centro_x\":{:.3},\"centro_z\":{:.3},\"cota_m\":{:.3},\"raio_interno_m\":{:.1},\"transicao_m\":{:.1},\"raio_transicao_inicio_m\":{:.1},\"raio_transicao_fim_m\":{:.1},\"escala_x\":{:.4},\"escala_z\":{:.4},\"rotacao_rad\":{:.6},\"escala_altura\":{:.4}}}",
            r.cx, r.cz, r.cota, p.trans_inicio, p.trans_fim,
            p.trans_inicio, p.trans_fim,
            r.forma.0, r.forma.1, r.forma.2, r.forma.3)
    }).collect();
    let custo = custo_soma / resumos.len().max(1) as f64;
    let manifesto = format!(concat!(
        "{{\n\"formato\":\"marduk-estruturas-v1\",\"semente\":{},\"versao_dados\":{},",
        "\"hash_dados\":\"{:016x}\",\"hash_malha\":\"{:016x}\",\"deterministico\":{},",
        "\"objetos\":{},\"casas\":{},\"casas_unicas\":{},\"pares_colisao\":{},",
        "\"maior_transposicao_m2\":{},\"conectados\":{},\"total_conectividade\":{},",
        "\"vertices\":{},\"triangulos\":{},\"triangulos_lod1\":{},",
        "\"auditoria\":{{\"degeneradas\":{},\"normais_para_baixo\":{},\"faces_duplicadas\":{}}},",
        "\"custo_raster_medio_fortran\":{:.6},\"instancias\":{{{}}},",
        "\"estilo\":\"{}\",\"nucleos_aplicados\":{},\"nucleos_total\":{},\"hardware\":{},\"limites_excedidos\":{{\"objetos\":{},\"vertices\":{},\"triangulos\":{}}},",
        "\"lotes_rejeitados_terreno\":{},\"quantidade_assentamentos\":{},",
        "\"escala_humana\":{{\"olho_m\":1.75,\"porta_m\":2.4,\"pe_direito_m\":3.6,\"casa_dois_andares_m\":[8.0,9.4],\"quadra_m\":30.0,\"rua_m\":7.0,\"fator_proporcional\":1.25}},",
        "\"plataformas\":[{}],\"assentamentos\":[{}]{}{},\"tempo_ms\":{}\n}}\n"),
        op.semente, versao, hash_dados, hash_mesh(&mesh),
        deterministico,
        total_objetos, total_casas, unicas, pares, maior, alcancados,
        total_conectividade,
        mesh.v.len(), mesh.t.len(), mesh_lod1.t.len(),
        degeneradas, para_baixo, coplanares,
        custo, instancias.join(","),
        op.estilo.nome, nucleos_aplicados, nucleos_total, hw.json(),
        total_objetos > hw.max_objetos,
        mesh.v.len() > hw.max_vertices,
        mesh.t.len() > hw.max_triangulos,
        rejeitados, resumos.len(), plataformas.join(","), assentamentos.join(","), rede_json, sitio_json,
        inicio.elapsed().as_millis());
    if total_objetos > hw.max_objetos
        || mesh.v.len() > hw.max_vertices
        || mesh.t.len() > hw.max_triangulos {
        eprintln!("aviso: saida acima do orcamento do perfil {} (objetos {}/{}, vertices {}/{}, triangulos {}/{}); capital nao e cortada, suba o perfil ou os limites para planejar mais",
                  hw.nivel.nome(), total_objetos, hw.max_objetos,
                  mesh.v.len(), hw.max_vertices,
                  mesh.t.len(), hw.max_triangulos);
    }
    fs::write(op.saida.join("manifesto.json"), &manifesto)
        .map_err(|e| format!("nao consegui gravar o manifesto: {e}"))?;
    println!("{manifesto}");
    Ok(())
}

fn main() {
    if let Err(e) = executar() {
        eprintln!("erro: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ponte_dimensionada_pelo_vao() {
        let curta = dimensionar_ponte(12.0, 5.6);
        assert_eq!(curta.pilastras, 0);
        assert!((curta.guarda_corpo_m - 1.1).abs() < 0.001);
        let longa = dimensionar_ponte(124.47, 5.6);
        assert_eq!(longa.pilastras, 6);
        assert!(longa.espacamento_pilastra_m <= 18.0);
        assert!(longa.altura_viga_m >= 0.45 && longa.altura_viga_m <= 1.25);
        assert!(longa.largura_pilastra_m > curta.largura_pilastra_m);
    }

    #[test]
    fn mat_id_segue_a_ordem_de_mats() {
        for (i, (mat, _, _)) in MATS.iter().enumerate() {
            assert_eq!(mat_id(*mat), i);
        }
    }

    #[test]
    fn chamfer_nao_depende_da_direcao() {
        // Fonte unica no centro: os oito vizinhos a uma celula ou a
        // raiz de duas, sem diagonal castigada, e celulas opostas
        // com a mesma distancia.
        let sn = 9usize;
        let centro = 4 * sn + 4;
        let dist = distancia_chamfer(sn, 10.0, &|k| k == centro);
        let diagonal = 10.0 * std::f32::consts::SQRT_2;
        for (di, dj, esperado) in [
            (1isize, 0isize, 10.0f32), (-1, 0, 10.0),
            (0, 1, 10.0), (0, -1, 10.0),
            (1, 1, diagonal), (1, -1, diagonal),
            (-1, 1, diagonal), (-1, -1, diagonal),
        ] {
            let k = ((4 + dj) as usize) * sn + (4 + di) as usize;
            assert!((dist[k] - esperado).abs() < 0.001,
                    "vizinho {di},{dj}: {} contra {esperado}", dist[k]);
        }
        for j in 0..sn { for i in 0..sn {
            let oposta = (sn - 1 - j) * sn + (sn - 1 - i);
            assert_eq!(dist[j * sn + i], dist[oposta],
                       "opostas {i},{j} diferem");
        }}
    }

    #[test]
    fn auditoria_conta_duplicada_em_qualquer_faixa() {
        let mut m = Mesh::default();
        m.quad([0.0, 0.0, 0.0], [1.0, 0.0, 0.0],
               [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], Mat::Pedra);
        m.quad([0.0, 0.0, 0.0], [1.0, 0.0, 0.0],
               [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], Mat::Pedra);
        assert_eq!(auditar(&m).2, 2);
        // Coordenada alem da faixa i32 em centimetros: a conta em
        // i64 continua enxergando a duplicada, sem truncar.
        let longe = 30_000_000.0f32;
        let mut m = Mesh::default();
        m.quad([longe, 0.0, 0.0], [longe + 1.0, 0.0, 0.0],
               [longe + 1.0, 0.0, 1.0], [longe, 0.0, 1.0], Mat::Pedra);
        m.quad([longe, 0.0, 0.0], [longe + 1.0, 0.0, 0.0],
               [longe + 1.0, 0.0, 1.0], [longe, 0.0, 1.0], Mat::Pedra);
        assert_eq!(auditar(&m).2, 2);
    }

    #[test]
    fn tipos_somam_o_alvo() {
        for alvo in 1..=24 {
            assert_eq!(tipos_do_mundo(alvo).len(), alvo, "alvo {alvo}");
            assert_eq!(tipos_do_mundo(alvo)[0], "capital");
        }
    }

    #[test]
    fn nome_de_assentamento_nao_repete() {
        let mut usados = BTreeSet::new();
        for i in 0..24 {
            nome_assentamento(7, i, &mut usados);
        }
        assert_eq!(usados.len(), 24);
    }

    #[test]
    fn pesos_fracionario_e_erro_limpo() {
        let caminho = env::temp_dir()
            .join(format!("marduk-pesos-teste-{}.csv", std::process::id()));
        fs::write(&caminho,
            "versao,1\narquetipo,peso_base,peso_centro,peso_margem,custo\ncasa,1.5,2,3,4\n")
            .unwrap();
        let erro = match ler_pesos(caminho.to_str().unwrap()) {
            Ok(_) => panic!("peso fracionario devia ser erro"),
            Err(e) => e,
        };
        assert!(erro.contains("linha 3"), "{erro}");
        fs::write(&caminho,
            "versao,1\narquetipo,peso_base,peso_centro,peso_margem,custo\ncasa,10,2,3,4\n")
            .unwrap();
        let (versao, pesos, _) = ler_pesos(caminho.to_str().unwrap()).unwrap();
        assert_eq!(versao, 1);
        assert_eq!(pesos[0].base, 10);
        assert_eq!(pesos[1].base, 0);
        let _ = fs::remove_file(&caminho);
    }

    #[test]
    fn fixo4_igual_a_formatacao() {
        for valor in [0.0f32, -0.0, 1.5, -2.25, 2480.1234, -0.00001,
                      11999.9999, 0.00005, -123.4567] {
            let mut buf = Vec::new();
            empurrar_fixo4(&mut buf, valor);
            assert_eq!(String::from_utf8(buf).unwrap(),
                       format!("{valor:.4}"), "valor {valor}");
        }
    }

    #[test]
    fn rede_liga_quem_ja_esta_no_tronco() {
        let sn = 65usize;
        let amostra = Amostra {
            sn, celula: 64.0,
            altura: vec![30.0; sn * sn], agua: vec![0.0; sn * sn],
            rio: vec![0.0; sn * sn], temp: vec![0.6; sn * sn],
            umid: vec![0.5; sn * sn], mascara: vec![1; sn * sn],
        };
        let info = MundoInfo {
            arquivo: "teste.bin".into(), chave: 0, grade: 513,
            mundo_m: 4096.0, mar_m: 0.0,
        };
        let plano = |tipo: &'static str, cx: f32, cz: f32| Plano {
            nome: String::new(), tipo, terreno: "planicie",
            cx, cz, raio: Perfil::por_tipo(tipo).raio,
            orientacao: 0.0, distancia_agua_m: 0.0,
            depth: -1, pai: None,
        };
        // Povoado no mesmo no da capital: depth -1 sobre a fonte.
        let mut planos = vec![plano("capital", 1024.0, 1024.0),
                              plano("povoado", 1024.0, 1024.0),
                              plano("povoado", 3072.0, 1024.0)];
        let caminhos = rede_caminhos(&info, &amostra, &mut planos, 7, 384);
        assert!(planos.iter().all(|p| p.depth >= 0),
                "depths: {:?}", planos.iter().map(|p| p.depth)
                    .collect::<Vec<_>>());
        assert_eq!(caminhos.len(), 2);
    }

    #[test]
    fn capital_em_costa_tem_forma_alongada() {
        let plano = Plano {
            nome: String::new(), tipo: "capital", terreno: "costa",
            cx: 0.0, cz: 0.0, raio: 400.0, orientacao: 0.5,
            distancia_agua_m: 0.0, depth: -1, pai: None,
        };
        assert_eq!(forma_assentamento(&plano, 7, 0), (1.32, 0.80, 0.5, 1.0));
    }
}
