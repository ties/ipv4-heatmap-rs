/// Monotone cubic Hermite interpolation (Fritsch–Carlson) through Jzazbz control points.
///
/// `control_points` are evenly spaced in parameter `t ∈ [0, 1]`.
/// Jz (channel 0) uses monotonicity-preserving tangents; az/bz use regular Catmull-Rom.
pub fn jzazbz_spline(t: f32, control_points: &[[f32; 3]]) -> [f32; 3] {
    let n = control_points.len();
    assert!(n >= 2, "need at least 2 control points");

    let t = t.clamp(0.0, 1.0);

    // Map t to segment index
    let segments = (n - 1) as f32;
    let scaled = t * segments;
    let i = (scaled as usize).min(n - 2);
    let s = scaled - i as f32; // local parameter in [0, 1]

    // Compute per-segment slopes for each channel
    let mut slopes: Vec<[f32; 3]> = Vec::with_capacity(n - 1);
    for k in 0..n - 1 {
        let mut d = [0.0f32; 3];
        for c in 0..3 {
            d[c] = control_points[k + 1][c] - control_points[k][c];
        }
        slopes.push(d);
    }

    // Compute tangents at each control point
    let mut tangents: Vec<[f32; 3]> = vec![[0.0; 3]; n];

    // Endpoints: use one-sided slope
    tangents[0] = slopes[0];
    tangents[n - 1] = slopes[n - 2];

    // Interior: average of adjacent slopes
    for k in 1..n - 1 {
        for c in 0..3 {
            tangents[k][c] = 0.5 * (slopes[k - 1][c] + slopes[k][c]);
        }
    }

    // Fritsch–Carlson monotonicity constraint on Jz (channel 0) only
    for k in 0..n - 1 {
        let dk = slopes[k][0];
        if dk.abs() < 1e-10 {
            // Flat segment: zero tangents at both ends
            tangents[k][0] = 0.0;
            tangents[k + 1][0] = 0.0;
        } else {
            let alpha = tangents[k][0] / dk;
            let beta = tangents[k + 1][0] / dk;
            // Ensure (alpha, beta) lies within the monotonicity region
            let tau = alpha * alpha + beta * beta;
            if tau > 9.0 {
                let factor = 3.0 / tau.sqrt();
                tangents[k][0] = factor * alpha * dk;
                tangents[k + 1][0] = factor * beta * dk;
            }
        }
    }

    // Hermite basis evaluation
    let s2 = s * s;
    let s3 = s2 * s;
    let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
    let h10 = s3 - 2.0 * s2 + s;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h11 = s3 - s2;

    let mut result = [0.0f32; 3];
    for c in 0..3 {
        result[c] = h00 * control_points[i][c]
            + h10 * tangents[i][c]
            + h01 * control_points[i + 1][c]
            + h11 * tangents[i + 1][c];
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spline_endpoints() {
        let pts = vec![[0.0, 0.1, -0.1], [0.05, 0.0, 0.0], [0.1, -0.05, 0.05]];
        let start = jzazbz_spline(0.0, &pts);
        let end = jzazbz_spline(1.0, &pts);
        for c in 0..3 {
            assert!(
                (start[c] - pts[0][c]).abs() < 1e-5,
                "start channel {}: {} vs {}",
                c,
                start[c],
                pts[0][c]
            );
            assert!(
                (end[c] - pts[pts.len() - 1][c]).abs() < 1e-5,
                "end channel {}: {} vs {}",
                c,
                end[c],
                pts[pts.len() - 1][c]
            );
        }
    }

    #[test]
    fn spline_jz_monotone() {
        // Monotonically increasing Jz
        let pts = vec![
            [0.0, 0.0, 0.0],
            [0.02, 0.01, 0.0],
            [0.05, 0.0, -0.01],
            [0.08, -0.01, 0.0],
            [0.1, 0.0, 0.0],
        ];
        let mut prev_jz = f32::MIN;
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let val = jzazbz_spline(t, &pts);
            assert!(
                val[0] >= prev_jz - 1e-6,
                "Jz not monotone at t={}: {} < {}",
                t,
                val[0],
                prev_jz
            );
            prev_jz = val[0];
        }
    }

    #[test]
    fn spline_two_points_is_linear() {
        let pts = vec![[0.0, 0.0, 0.0], [0.1, 0.05, -0.05]];
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let val = jzazbz_spline(t, &pts);
            for c in 0..3 {
                let expected = pts[0][c] + t * (pts[1][c] - pts[0][c]);
                assert!(
                    (val[c] - expected).abs() < 1e-5,
                    "t={} channel {}: {} vs {}",
                    t,
                    c,
                    val[c],
                    expected
                );
            }
        }
    }
}
