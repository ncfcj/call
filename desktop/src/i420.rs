//! Um quadro I420 (o Y inteiro, o U e o V em meia resolução, sem sobra no fim das linhas): o que a
//! câmera e a captura da tela entregam, o que vai para o codificador e o que a prévia desenha. As
//! contas são as do libyuv (BT.601 em faixa limitada), em Rust puro.

use nexus_video::Quadro;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct I420 {
    width: u32,
    height: u32,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

impl std::fmt::Debug for I420 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "I420 {}x{}", self.width, self.height)
    }
}

impl I420 {
    /// Um quadro preto de `width` x `height`.
    pub fn new(width: u32, height: u32) -> Self {
        let mut i420 = Self::default();
        i420.resize(width, height);
        i420
    }

    /// Muda o tamanho, reaproveitando os buffers (o conteúdo fica indefinido).
    pub fn resize(&mut self, width: u32, height: u32) {
        let (cw, ch) = (width.div_ceil(2) as usize, height.div_ceil(2) as usize);
        self.width = width;
        self.height = height;
        self.y.resize(width as usize * height as usize, 16);
        self.u.resize(cw * ch, 128);
        self.v.resize(cw * ch, 128);
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// A largura das linhas do U e do V.
    pub fn chroma_width(&self) -> u32 {
        self.width.div_ceil(2)
    }

    pub fn chroma_height(&self) -> u32 {
        self.height.div_ceil(2)
    }

    pub fn y(&self) -> &[u8] {
        &self.y
    }

    pub fn u(&self) -> &[u8] {
        &self.u
    }

    pub fn v(&self) -> &[u8] {
        &self.v
    }

    /// Os três planos para escrever.
    #[cfg(test)]
    pub fn planes_mut(&mut self) -> (&mut [u8], &mut [u8], &mut [u8]) {
        (&mut self.y, &mut self.u, &mut self.v)
    }

    /// O quadro como o codificador do Nexus lê.
    pub fn quadro(&self) -> Option<Quadro<'_>> {
        Quadro::i420(
            self.width,
            self.height,
            (&self.y, &self.u, &self.v),
            (self.width as usize, self.chroma_width() as usize),
        )
        .ok()
    }

    /// Um quadro NV12 (o Y inteiro e depois o UV intercalado, com `stride` bytes por linha).
    /// `None` se faltar byte.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "a câmera e a captura só existem no Windows")
    )]
    pub fn from_nv12(data: &[u8], stride: u32, size: (u32, u32)) -> Option<Self> {
        let mut out = Self::default();
        out.fill_from_nv12(data, stride, size).then_some(out)
    }

    /// O mesmo do [`from_nv12`](Self::from_nv12), escrevendo neste quadro (sem alocar, se o
    /// tamanho não cresceu). `false` se faltar byte.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "a câmera e a captura só existem no Windows")
    )]
    pub fn fill_from_nv12(&mut self, data: &[u8], stride: u32, (w, h): (u32, u32)) -> bool {
        let stride = stride as usize;
        let luma = stride * h as usize;
        let chroma = stride * h.div_ceil(2) as usize;
        if w == 0 || h == 0 || stride < w as usize || data.len() < luma + chroma {
            return false;
        }
        self.fill_from_planes(&data[..luma], &data[luma..luma + chroma], stride, stride, (w, h))
    }

    /// O mesmo do [`fill_from_nv12`](Self::fill_from_nv12), com o Y e o UV em lugares (e passos)
    /// separados, como sai de uma textura NV12 mapeada.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "a câmera e a captura só existem no Windows")
    )]
    pub fn fill_from_planes(
        &mut self,
        y: &[u8],
        uv: &[u8],
        y_stride: usize,
        uv_stride: usize,
        (w, h): (u32, u32),
    ) -> bool {
        let (cw, ch) = (w.div_ceil(2) as usize, h.div_ceil(2) as usize);
        let (wu, hu) = (w as usize, h as usize);
        if y.len() < y_stride * (hu - 1) + wu || uv.len() < uv_stride * (ch - 1) + cw * 2 {
            return false;
        }
        self.resize(w, h);
        for (row, out) in self.y.chunks_exact_mut(wu).enumerate() {
            out.copy_from_slice(&y[row * y_stride..][..wu]);
        }
        for row in 0..ch {
            let line = &uv[row * uv_stride..][..cw * 2];
            let (us, vs) = (&mut self.u[row * cw..][..cw], &mut self.v[row * cw..][..cw]);
            for ((&[cb, cr], u), v) in line.as_chunks::<2>().0.iter().zip(us).zip(vs) {
                *u = cb;
                *v = cr;
            }
        }
        true
    }

    /// Reduzido (ou do mesmo tamanho) para `width` x `height`, ponto a ponto com a média de uma
    /// janela 2x2 da origem: barato e sem serrilhado forte, para a prévia e as miniaturas.
    pub fn scaled(&self, width: u32, height: u32) -> Self {
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let mut out = Self::new(width, height);
        scale_plane(&self.y, (self.width, self.height), &mut out.y, (width, height));
        let (cw, ch) = (out.chroma_width(), out.chroma_height());
        let from = (self.chroma_width(), self.chroma_height());
        scale_plane(&self.u, from, &mut out.u, (cw, ch));
        scale_plane(&self.v, from, &mut out.v, (cw, ch));
        out
    }

    /// Espelhado na horizontal: a sua câmera aparece para você como num espelho (para os outros,
    /// ela vai normal).
    pub fn mirrored(&self) -> Self {
        let mut out = self.clone();
        let flip = |plane: &mut [u8], width: usize| {
            for row in plane.chunks_exact_mut(width.max(1)) {
                row.reverse();
            }
        };
        flip(&mut out.y, self.width as usize);
        let cw = self.chroma_width() as usize;
        flip(&mut out.u, cw);
        flip(&mut out.v, cw);
        out
    }

    /// RGBA (R, G, B, A na memória), para as miniaturas do diálogo de compartilhar.
    // As contas ficam entre 0 e 255 depois do `clamp`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn to_rgba(&self) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let cw = self.chroma_width() as usize;
        let mut rgba = vec![255u8; w * h * 4];
        for row in 0..h {
            for col in 0..w {
                let c = (row / 2) * cw + col / 2;
                let y = (i32::from(self.y[row * w + col]) - 16) * 298;
                let (u, v) = (i32::from(self.u[c]) - 128, i32::from(self.v[c]) - 128);
                let px = &mut rgba[(row * w + col) * 4..][..3];
                px[0] = ((y + 409 * v + 128) >> 8).clamp(0, 255) as u8;
                px[1] = ((y - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
                px[2] = ((y + 516 * u + 128) >> 8).clamp(0, 255) as u8;
            }
        }
        rgba
    }
}

/// Um plano `from` em `to`, cada ponto com a média de até 2x2 pontos em volta do lugar dele na
/// origem.
fn scale_plane(src: &[u8], (sw, sh): (u32, u32), dst: &mut [u8], (dw, dh): (u32, u32)) {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return;
    }
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
    for row in 0..dh {
        let sy = (row * sh) / dh;
        let sy2 = (sy + 1).min(sh - 1);
        for col in 0..dw {
            let sx = (col * sw) / dw;
            let sx2 = (sx + 1).min(sw - 1);
            let sum = u16::from(src[sy * sw + sx])
                + u16::from(src[sy * sw + sx2])
                + u16::from(src[sy2 * sw + sx])
                + u16::from(src[sy2 * sw + sx2]);
            #[allow(clippy::cast_possible_truncation)] // a média de 4 bytes cabe num byte
            {
                dst[row * dw + col] = ((sum + 2) / 4) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::I420;

    #[test]
    fn nv12_becomes_i420_with_the_chroma_split() {
        // 4x2 com 6 bytes por linha (sobra no fim de cada uma).
        let (w, h, stride) = (4, 2, 6);
        let mut data = vec![0u8; stride * 3];
        data[..6].copy_from_slice(&[10, 11, 12, 13, 0, 0]);
        data[6..12].copy_from_slice(&[20, 21, 22, 23, 0, 0]);
        // UV intercalado: (U, V) de cada bloco 2x2.
        data[12..18].copy_from_slice(&[100, 200, 101, 201, 0, 0]);
        let i420 = I420::from_nv12(&data, 6, (w, h)).unwrap();
        assert_eq!((i420.width(), i420.height()), (4, 2));
        assert_eq!(i420.y(), &[10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(i420.u(), &[100, 101]);
        assert_eq!(i420.v(), &[200, 201]);
        // Faltando byte, nada (em vez de ler fora do quadro).
        assert!(I420::from_nv12(&data[..17], 6, (w, h)).is_none());
        assert!(I420::from_nv12(&data, 3, (w, h)).is_none());
    }

    #[test]
    fn mirror_flips_each_row_of_each_plane() {
        let mut i420 = I420::new(4, 2);
        {
            let (y, u, v) = i420.planes_mut();
            y.copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
            u.copy_from_slice(&[10, 11]);
            v.copy_from_slice(&[20, 21]);
        }
        let out = i420.mirrored();
        assert_eq!(out.y(), &[4, 3, 2, 1, 8, 7, 6, 5]);
        assert_eq!(out.u(), &[11, 10]);
        assert_eq!(out.v(), &[21, 20]);
        assert_eq!((out.width(), out.height()), (4, 2));
    }

    #[test]
    fn scaling_keeps_flat_colors_and_the_sizes() {
        let mut i420 = I420::new(64, 36);
        {
            let (y, u, v) = i420.planes_mut();
            y.fill(200);
            u.fill(90);
            v.fill(160);
        }
        let small = i420.scaled(16, 10);
        assert_eq!((small.width(), small.height()), (16, 10));
        assert_eq!(small.y().len(), 160);
        assert_eq!(small.u().len(), 8 * 5);
        assert!(small.y().iter().all(|p| *p == 200));
        assert!(small.u().iter().all(|p| *p == 90) && small.v().iter().all(|p| *p == 160));
        assert!(small.quadro().is_some(), "o codificador aceita o quadro");
    }

    #[test]
    fn white_and_black_become_rgba() {
        let mut i420 = I420::new(2, 2);
        i420.planes_mut().0.copy_from_slice(&[235, 16, 235, 16]);
        let rgba = i420.to_rgba();
        assert_eq!(&rgba[..4], &[255, 255, 255, 255]);
        assert_eq!(&rgba[4..8], &[0, 0, 0, 255]);
    }
}
