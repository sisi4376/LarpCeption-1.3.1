//! LC's AVX2/FMA kernels adapted to upstream's 1024-point real FFT and Spectrum ring.
//! Runtime detection keeps the scalar path available on other processors.
use super::fft::{HALF_BINS, Spectrum};
use std::sync::OnceLock;

#[cfg(target_arch = "x86_64")]
pub(super) fn has_avx2_fma() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma"))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn fft_butterfly_block_avx2(
    are: &mut [f32],
    aim: &mut [f32],
    bre: &mut [f32],
    bim: &mut [f32],
    wr: &[f32],
    wi: &[f32],
) {
    use std::arch::x86_64::*;
    let len = are
        .len()
        .min(aim.len())
        .min(bre.len())
        .min(bim.len())
        .min(wr.len())
        .min(wi.len());
    let mut k = 0usize;
    while k + 8 <= len {
        unsafe {
            let ar = _mm256_loadu_ps(are.as_ptr().add(k));
            let ai = _mm256_loadu_ps(aim.as_ptr().add(k));
            let br = _mm256_loadu_ps(bre.as_ptr().add(k));
            let bi = _mm256_loadu_ps(bim.as_ptr().add(k));
            let cr = _mm256_loadu_ps(wr.as_ptr().add(k));
            let ci = _mm256_loadu_ps(wi.as_ptr().add(k));
            // tr = br*cr - bi*ci, ti = br*ci + bi*cr
            let tr = _mm256_fnmadd_ps(bi, ci, _mm256_mul_ps(br, cr));
            let ti = _mm256_fmadd_ps(br, ci, _mm256_mul_ps(bi, cr));
            _mm256_storeu_ps(are.as_mut_ptr().add(k), _mm256_add_ps(ar, tr));
            _mm256_storeu_ps(aim.as_mut_ptr().add(k), _mm256_add_ps(ai, ti));
            _mm256_storeu_ps(bre.as_mut_ptr().add(k), _mm256_sub_ps(ar, tr));
            _mm256_storeu_ps(bim.as_mut_ptr().add(k), _mm256_sub_ps(ai, ti));
        }
        k += 8;
    }
    if k < len {
        fft_butterfly_block(
            &mut are[k..len],
            &mut aim[k..len],
            &mut bre[k..len],
            &mut bim[k..len],
            &wr[k..len],
            &wi[k..len],
        );
    }
}

#[inline(always)]
fn fft_butterfly_block(
    are: &mut [f32],
    aim: &mut [f32],
    bre: &mut [f32],
    bim: &mut [f32],
    wr: &[f32],
    wi: &[f32],
) {
    let len = are
        .len()
        .min(aim.len())
        .min(bre.len())
        .min(bim.len())
        .min(wr.len())
        .min(wi.len());
    let are = &mut are[..len];
    let aim = &mut aim[..len];
    let bre = &mut bre[..len];
    let bim = &mut bim[..len];
    let wr = &wr[..len];
    let wi = &wi[..len];
    for k in 0..len {
        let (ar, ai) = (are[k], aim[k]);
        let (br, bi) = (bre[k], bim[k]);
        let (cr, ci) = (wr[k], wi[k]);
        let tr = br * cr - bi * ci;
        let ti = br * ci + bi * cr;
        are[k] = ar + tr;
        aim[k] = ai + ti;
        bre[k] = ar - tr;
        bim[k] = ai - ti;
    }
}

pub(super) fn butterfly(
    are: &mut [f32],
    aim: &mut [f32],
    bre: &mut [f32],
    bim: &mut [f32],
    wr: &[f32],
    wi: &[f32],
) -> bool {
    #[cfg(target_arch = "x86_64")]
    if are.len() >= 8 && has_avx2_fma() {
        // SAFETY: CPU features checked; the kernel bounds all six slices.
        unsafe { fft_butterfly_block_avx2(are, aim, bre, bim, wr, wi) };
        return true;
    }
    false
}

pub(super) fn convolve(
    ring: &[Spectrum],
    ir: &[Spectrum],
    head: usize,
    out: &mut Spectrum,
) -> bool {
    #[cfg(target_arch = "x86_64")]
    if has_avx2_fma() {
        assert!(!ring.is_empty() && ring.len() == ir.len() && head < ring.len());
        // SAFETY: matching nonempty rings, valid head and CPU features verified.
        unsafe { convolve_avx2(ring, ir, head, out) };
        return true;
    }
    false
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn convolve_avx2(ring: &[Spectrum], ir: &[Spectrum], head: usize, out: &mut Spectrum) {
    use std::arch::x86_64::*;
    const _: () = assert!(HALF_BINS % 32 == 0);
    // Four real/imaginary accumulators stay in registers across all partitions.
    for b in (0..HALF_BINS).step_by(32) {
        let mut re = [_mm256_setzero_ps(); 4];
        let mut im = [_mm256_setzero_ps(); 4];
        let mut slot = head;
        for h in ir {
            let x = &ring[slot];
            for j in 0..4 {
                let i = b + j * 8;
                // SAFETY: each Spectrum has HALF_BINS entries; i+8 is in bounds.
                unsafe {
                    let xr = _mm256_loadu_ps(x.re.as_ptr().add(i));
                    let xi = _mm256_loadu_ps(x.im.as_ptr().add(i));
                    let hr = _mm256_loadu_ps(h.re.as_ptr().add(i));
                    let hi = _mm256_loadu_ps(h.im.as_ptr().add(i));
                    re[j] = _mm256_fmadd_ps(xr, hr, re[j]);
                    re[j] = _mm256_fnmadd_ps(xi, hi, re[j]);
                    im[j] = _mm256_fmadd_ps(xr, hi, im[j]);
                    im[j] = _mm256_fmadd_ps(xi, hr, im[j]);
                }
            }
            slot = if slot == 0 { ring.len() - 1 } else { slot - 1 };
        }
        for j in 0..4 {
            // SAFETY: same in-bounds eight-element groups as the loads above.
            unsafe {
                _mm256_storeu_ps(out.re.as_mut_ptr().add(b + j * 8), re[j]);
                _mm256_storeu_ps(out.im.as_mut_ptr().add(b + j * 8), im[j]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simd_partition_ring_matches_scalar_across_wraparound() {
        for n in [1, 3, 8] {
            let ring: Vec<_> = (0..n)
                .map(|p| Spectrum {
                    re: std::array::from_fn(|i| ((i + p * 17) as f32 * 0.03).sin()),
                    im: std::array::from_fn(|i| ((i + p * 13) as f32 * 0.07).cos()),
                })
                .collect();
            let ir: Vec<_> = (0..n)
                .map(|p| Spectrum {
                    re: std::array::from_fn(|i| ((i + p * 7) as f32 * 0.01).cos()),
                    im: std::array::from_fn(|i| ((i + p * 5) as f32 * 0.02).sin()),
                })
                .collect();
            for head in 0..n {
                let mut actual = Box::new(Spectrum::ZERO);
                if !convolve(&ring, &ir, head, &mut actual) {
                    return;
                }
                for i in 0..HALF_BINS {
                    let (mut re, mut im) = (0.0f32, 0.0f32);
                    for (p, h) in ir.iter().enumerate() {
                        let x = &ring[(head + n - p) % n];
                        re += x.re[i] * h.re[i] - x.im[i] * h.im[i];
                        im += x.re[i] * h.im[i] + x.im[i] * h.re[i];
                    }
                    assert!((actual.re[i] - re).abs() < 2e-5);
                    assert!((actual.im[i] - im).abs() < 2e-5);
                }
            }
        }
    }
}
