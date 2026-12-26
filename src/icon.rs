/// The app icon at any size, as RGBA: a rounded gradient tile with a play sign.
/// Also compiled into the build script, which turns it into the .exe icon.
pub fn rgba(size: usize) -> Vec<u8> {
    const SUB: usize = 4; // samples per pixel side, for smooth edges
    let step = 1.0 / (size * SUB) as f32;
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0.0f32; 4];
            for s in 0..SUB * SUB {
                let u = ((x * SUB + s % SUB) as f32 + 0.5) * step;
                let v = ((y * SUB + s / SUB) as f32 + 0.5) * step;
                let r = 0.24;
                let dx = (r - u).max(u - (1.0 - r)).max(0.0);
                let dy = (r - v).max(v - (1.0 - r)).max(0.0);
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let play = u > 0.37 && (v - 0.5).abs() < (0.74 - u) * 0.62;
                let t = (u + v) / 2.0;
                let c = if play {
                    [255.0, 255.0, 255.0]
                } else {
                    [30.0 - 18.0 * t, 200.0 - 100.0 * t, 175.0 - 65.0 * t]
                };
                for i in 0..3 {
                    sum[i] += c[i];
                }
                sum[3] += 1.0;
            }
            let n = sum[3].max(1.0);
            let alpha = sum[3] / (SUB * SUB) as f32 * 255.0;
            out.extend([sum[0] / n, sum[1] / n, sum[2] / n, alpha].map(|c| c.round() as u8));
        }
    }
    out
}
