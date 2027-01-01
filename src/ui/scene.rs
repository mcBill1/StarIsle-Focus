use super::*;
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (256. * t.clamp(0., 1.)) as u32;
    let ch = |s: u32| ((((a >> s) & 255) * (256 - t) + ((b >> s) & 255) * t) >> 8) << s;
    ch(0) | ch(8) | ch(16)
}
fn noise(mut v: u32) -> f32 {
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}
fn height(x: f32, seed: u32) -> f32 {
    let j = x.floor() as u32;
    let a = noise(j + seed);
    a + (noise(j + seed + 1) - a) * x.fract()
}
pub struct Scene {
    key: (i32, i32, usize),
    bits: Vec<u32>,
}
impl Scene {
    fn render(w: i32, h: i32, style: usize) -> Self {
        let mut bits = vec![0u32; (w * h) as usize];
        let (top, sky, haze, water, far, mid, front) = match style {
            1 => (
                0x0c182b, 0x275175, 0x93b8c4, 0x143456, 0x345975, 0x1d405c, 0x0b2132,
            ),
            2 => (
                0x271f42, 0x69527b, 0xffb6a0, 0x50395d, 0x975979, 0x51365e, 0x221b37,
            ),
            _ => (
                0x0a2336, 0x17536a, 0xf7bd8f, 0x154158, 0x657486, 0x22506a, 0x071f2b,
            ),
        };
        let (wf, hf) = (w as f32, h as f32);
        let sun = 0.76;
        let r = (hf * 0.125).min(wf * 0.052);
        for j in 0..h {
            let v = j as f32 / hf;
            let base = if v < 0.48 {
                mix(top, sky, v / 0.48)
            } else if v < 0.73 {
                mix(sky, haze, (v - 0.48) / 0.25)
            } else {
                mix(mix(haze, sky, 0.48), water, ((v - 0.73) / 0.27).sqrt())
            };
            let jitter = noise(j as u32) * 0.046;
            for i in 0..w {
                let u = i as f32 / wf;
                let d = u - sun;
                let dst = (d * wf).powi(2) + ((v - 0.465) * hf).powi(2);
                let mut col = mix(base, 0xffcf92, 0.25 / (1. + dst / r / r));
                if v < 0.73 {
                    if dst < r * r {
                        col = mix(0xfff8d6, 0xffdda0, (v - 0.34) * 4.)
                    } else if noise((j * w + i) as u32) > 0.9985 && v < 0.46 {
                        col = mix(col, 0xffffff, noise((i + j) as u32) * 0.8)
                    }
                } else {
                    let ripple = noise((j * w + i / 12) as u32);
                    col = mix(
                        col,
                        0xffdda0,
                        (1. - (d + jitter - 0.023).abs() * 16.).max(0.) * ripple * 0.83,
                    );
                    col = mix(col, sky, 0.2 * ripple)
                }
                bits[(j * w + i) as usize] = col
            }
        }
        for i in 0..w {
            let u = i as f32 / wf;
            let gap = (u - sun).abs();
            let rugged = height(24. * u, 23) * 0.098
                + height(83. * u, 7) * 0.037
                + height(300. * u, 22) * 0.014;
            for (layer, color) in [far, mid, front].into_iter().enumerate() {
                let shore = [0.732, 0.778, 0.92][layer];
                let mut peak = match layer {
                    0 => 0.75 - gap * 0.78 - rugged,
                    1 => 0.876 - gap * 1.43 - rugged * 0.76 - height(13. * u, 7) * 0.04,
                    _ => 1.26 - gap * 2.18 - height(9. * u, 31) * 0.08,
                };
                if peak > shore {
                    continue;
                }
                if layer == 2 {
                    peak -=
                        (noise(i as u32) * 0.052 + height(156. * u, 5) * 0.037) * (gap * 4.).min(1.)
                }
                for j in ((peak * hf) as i32).max(0)..h {
                    let v = j as f32 / hf;
                    let index = (j * w + i) as usize;
                    if v < shore {
                        bits[index] = mix(color, sky, 0.15 * (v - peak));
                    } else if v < shore + (shore - peak) * 0.73
                        && noise((j * 41 + i / 9) as u32) > 0.22
                    {
                        bits[index] = mix(bits[index], color, 0.60)
                    }
                }
            }
            let shade = (1.1 - (u - 0.38) * 3.2).clamp(0.01, 0.97);
            for j in 0..h {
                let idx = (j * w + i) as usize;
                bits[idx] = mix(bits[idx], top, shade);
            }
        }
        Self {
            key: (w, h, style),
            bits,
        }
    }
}
impl Canvas {
    pub(super) fn scene(&mut self, x: i32, y: i32, w: i32, h: i32, style: usize) {
        let (w, h) = (self.u(w), self.u(h));
        let scene = self
            .scene
            .take()
            .filter(|v| v.key == (w, h, style))
            .unwrap_or_else(|| Scene::render(w, h, style));
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            SetDIBitsToDevice(
                self.dc,
                self.u(x),
                self.u(y),
                w as _,
                h as _,
                0,
                0,
                0,
                h as _,
                scene.bits.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
        }
        self.scene = Some(scene);
    }
}
