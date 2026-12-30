! Raster numerico do Marduk. Arrays lineares contiguos em memoria,
! sem alocacao, sem entrada e saida: endian do hospedeiro nao
! aparece aqui, arquivo e sempre little-endian pelo Rust e pelo
! Java. Tipos vem de iso_c_binding, c_int e c_double casam com o
! Rust em 32 e 64 bits, x86 e SPARC. A diretiva OpenMP e comentario
! para compilador sem OpenMP: celula independente, mesmo resultado
! com 1 ou 32 threads.
module raster_marduk
  use, intrinsic :: iso_c_binding, only: c_double, c_int
  implicit none
contains
  subroutine raster_custo(n, altura, celula, declive, curvatura, custo) &
      bind(C, name="raster_custo")
    integer(c_int), value :: n
    real(c_double), intent(in) :: altura(*)
    real(c_double), value :: celula
    real(c_double), intent(out) :: declive(*), curvatura(*), custo(*)
    integer :: i, j, im, ip, jm, jp, k
    real(c_double) :: dx, dz
    !$omp parallel do schedule(static) if(n > 256) &
    !$omp& private(i, im, ip, jm, jp, k, dx, dz)
    do j = 1, n
      jm = max(1, j-1); jp = min(n, j+1)
      do i = 1, n
        im = max(1, i-1); ip = min(n, i+1)
        k = (j-1)*n + i
        dx = (altura((j-1)*n+ip) - altura((j-1)*n+im)) / &
             (real(ip-im,c_double)*celula)
        dz = (altura((jp-1)*n+i) - altura((jm-1)*n+i)) / &
             (real(jp-jm,c_double)*celula)
        declive(k) = sqrt(dx*dx + dz*dz)
        curvatura(k) = abs(altura((j-1)*n+ip)+altura((j-1)*n+im)+ &
                           altura((jp-1)*n+i)+altura((jm-1)*n+i) - &
                           4.0_c_double*altura(k)) / (celula*celula)
        custo(k) = 1.0_c_double + 18.0_c_double*declive(k) + &
                   2.5_c_double*curvatura(k)
      end do
    end do
  end subroutine raster_custo

  subroutine raster_fundacao(n, altura, x, z, raio, cota, profundidade) &
      bind(C, name="raster_fundacao")
    integer(c_int), value :: n, x, z, raio
    real(c_double), intent(in) :: altura(*)
    real(c_double), intent(out) :: cota, profundidade
    integer :: i, j
    real(c_double) :: minimo, maximo, v
    minimo = 1.0d30; maximo = -1.0d30
    do j = max(1,z-raio), min(n,z+raio)
      do i = max(1,x-raio), min(n,x+raio)
        v = altura((j-1)*n+i)
        minimo = min(minimo, v); maximo = max(maximo, v)
      end do
    end do
    cota = minimo
    profundidade = 0.35_c_double + (maximo-minimo)
  end subroutine raster_fundacao
end module raster_marduk
