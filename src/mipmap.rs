//! Power-of-two reductions for distant surfaces and cutout sprites.
pub(crate) struct Pyramid(Vec<Box<[u8]>>);

impl Pyramid {
    pub fn new(source: &[u8], width: usize, levels: usize, cutout: Option<u8>) -> Self {
        let mut result = Vec::with_capacity(levels);
        let mut image = source;
        let mut stride = width;
        for level in 0..levels {
            let height = image.len() / (stride * 4);
            assert!(stride % 2 == 0 && height % 2 == 0);
            let mut next = Vec::with_capacity(image.len() / 4);
            for y in (0..height).step_by(2) {
                for x in (0..stride).step_by(2) {
                    let i = (y * stride + x) * 4;
                    let j = i + stride * 4;
                    let mut sum = [0u32; 3];
                    let mut weight = 0;
                    for k in [i, i + 4, j, j + 4] {
                        // Ignore the hidden RGB border. Preserve fractional coverage on later levels.
                        let a = match cutout {
                            None => 255,
                            Some(threshold) if level == 0 => {
                                if image[k + 3] >= threshold {
                                    255
                                } else {
                                    0
                                }
                            }
                            Some(_) => u32::from(image[k + 3]),
                        };
                        weight += a;
                        for c in 0..3 {
                            sum[c] += a * u32::from(image[k + c]);
                        }
                    }
                    next.extend(sum.map(|v| ((v + weight / 2) / weight.max(1)) as u8));
                    next.push(((weight + 2) / 4) as u8);
                }
            }
            result.push(next.into_boxed_slice());
            image = result.last().unwrap();
            stride /= 2;
        }
        Self(result)
    }

    pub fn level(&self, shift: usize) -> &[u8] {
        &self.0[shift - 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_retain_coverage_without_picking_up_hidden_color() {
        let mut image = [0u8; 64];
        for p in image.chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 0, 255, 0]);
        }
        image[..4].copy_from_slice(&[80, 175, 0, 255]);
        let mips = Pyramid::new(&image, 4, 2, Some(225));
        assert_eq!(&mips.level(1)[..4], &[80, 175, 0, 64]);
        assert_eq!(mips.level(2), &[80, 175, 0, 16]);
    }
}
