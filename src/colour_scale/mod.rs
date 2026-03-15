mod rec2020;
mod spline;
mod uplift;

use colcon::Space;
use colorous::Gradient;
use rec2020::xyz_to_rec2020;
use spline::jzazbz_spline;
use uplift::{extract_jzazbz_profile, profile_jz_bounds, stretch_profile};

/// A colour scale that maps `t ∈ [0, 1]` to PQ-encoded Rec.2020 RGB.
#[derive(Clone, Debug)]
pub enum ColourScale {
    /// An SDR colorous gradient uplifted to HDR via Jzazbz lightness stretch.
    Uplifted {
        profile_hdr: Vec<[f32; 3]>,
        /// Keep the original SDR profile for fallback.
        profile_sdr: Vec<[f32; 3]>,
    },
    /// A custom HDR-native scale defined by Jzazbz control points.
    Native {
        control_points: Vec<[f32; 3]>,
    },
}

/// Find the Jz value that produces a given luminance boost ratio over the SDR
/// peak of a gradient. Uses binary search since Jz↔luminance is monotonic.
fn jz_for_boost(gradient: &Gradient, boost: f32) -> f32 {
    let profile_sdr = extract_jzazbz_profile(gradient);
    let (_, jz_max_sdr) = profile_jz_bounds(&profile_sdr);

    if boost <= 1.0 {
        return jz_max_sdr;
    }

    // Get the SDR peak linear luminance (Y channel of XYZ)
    let mut sdr_peak_xyz = [jz_max_sdr, 0.0f32, 0.0];
    colcon::convert_space(Space::JZAZBZ, Space::XYZ, &mut sdr_peak_xyz);
    let sdr_peak_y = sdr_peak_xyz[1];
    let target_y = sdr_peak_y * boost;

    // Binary search for the Jz that produces target_y
    let mut lo = jz_max_sdr;
    let mut hi = 1.0f32; // Jz = 1.0 is extremely bright
    for _ in 0..64 {
        let mid = (lo + hi) / 2.0;
        let mut xyz = [mid, 0.0f32, 0.0];
        colcon::convert_space(Space::JZAZBZ, Space::XYZ, &mut xyz);
        if xyz[1] < target_y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

impl ColourScale {
    /// Create an uplifted HDR scale from an SDR colorous gradient.
    ///
    /// `jz_max_hdr` is the target Jz for the brightest entry in the profile.
    pub fn from_sdr(gradient: &Gradient, jz_max_hdr: f32) -> Self {
        let profile_sdr = extract_jzazbz_profile(gradient);
        let (jz_min, jz_max) = profile_jz_bounds(&profile_sdr);
        let profile_hdr = stretch_profile(&profile_sdr, jz_min, jz_max, jz_min, jz_max_hdr);
        ColourScale::Uplifted {
            profile_hdr,
            profile_sdr,
        }
    }

    /// Create an uplifted HDR scale from an SDR gradient where `boost` specifies
    /// the desired peak luminance as a multiple of the SDR peak (e.g. 4.0 = 4× brighter).
    pub fn from_sdr_boost(gradient: &Gradient, boost: f32) -> Self {
        let jz_max = jz_for_boost(gradient, boost);
        Self::from_sdr(gradient, jz_max)
    }

    // Preset uplifted SDR scales (default 4× boost)
    pub fn viridis_hdr() -> Self {
        Self::from_sdr_boost(&colorous::VIRIDIS, 4.0)
    }
    pub fn cividis_hdr() -> Self {
        Self::from_sdr_boost(&colorous::CIVIDIS, 4.0)
    }
    pub fn inferno_hdr() -> Self {
        Self::from_sdr_boost(&colorous::INFERNO, 4.0)
    }
    pub fn magma_hdr() -> Self {
        Self::from_sdr_boost(&colorous::MAGMA, 4.0)
    }
    pub fn plasma_hdr() -> Self {
        Self::from_sdr_boost(&colorous::PLASMA, 4.0)
    }
    pub fn turbo_hdr() -> Self {
        Self::from_sdr_boost(&colorous::TURBO, 4.0)
    }

    // --- HDR-native presets (designed directly in Jzazbz) ---
    //
    // Control points are [Jz, az, bz] in colcon's normalisation where
    // sRGB white ≈ Jz 0.0176. These exploit the full HDR Jz range
    // and Rec.2020 chromaticity gamut.

    /// Ember: true black → deep crimson → saturated red → orange →
    /// glowing yellow → specular white. ~4× SDR peak.
    ///
    /// The low end resolves shadow detail below SDR black; the hot end
    /// pushes into HDR luminance that sRGB can't represent.
    pub fn ember() -> Self {
        ColourScale::Native {
            control_points: vec![
                [0.0002, 0.000,  0.000 ],  // true black
                [0.0015, 0.004,  0.001 ],  // barely-visible ember
                [0.0035, 0.008,  0.003 ],  // deep crimson
                [0.0080, 0.016,  0.010 ],  // saturated red
                [0.0120, 0.012,  0.016 ],  // orange
                [0.0180, 0.002,  0.022 ],  // golden yellow
                [0.0250, 0.000,  0.016 ],  // warm highlight
                [0.0400, 0.000,  0.000 ],  // specular white (~4× SDR)
            ],
        }
    }

    /// Arctic: deep ocean → vivid blue → bright teal → ice white.
    /// Cool-toned scale using wide-gamut blues outside sRGB. ~3.4× SDR peak.
    pub fn arctic() -> Self {
        ColourScale::Native {
            control_points: vec![
                [0.0002, 0.000,  0.000  ],  // black void
                [0.0012, 0.001, -0.006  ],  // deep navy
                [0.0040, -0.002, -0.016 ],  // saturated blue
                [0.0080, -0.006, -0.018 ],  // vivid blue
                [0.0130, -0.012, -0.008 ],  // teal
                [0.0175, -0.008,  0.000 ],  // cool white (SDR white)
                [0.0350, -0.001,  0.000 ],  // ice white (~3.4× SDR)
            ],
        }
    }

    /// Toxic: black → deep green → vivid green → lime → hot yellow.
    /// Exploits Rec.2020's wider green gamut. ~3.4× SDR peak.
    pub fn toxic() -> Self {
        ColourScale::Native {
            control_points: vec![
                [0.0002, 0.000,  0.000 ],  // black void
                [0.0015, -0.003, 0.003 ],  // barely-visible green
                [0.0050, -0.008, 0.009 ],  // deep green
                [0.0100, -0.015, 0.015 ],  // vivid green
                [0.0150, -0.012, 0.020 ],  // lime
                [0.0200, -0.004, 0.022 ],  // yellow-green
                [0.0350, 0.000,  0.012 ],  // hot yellow-white (~3.4× SDR)
            ],
        }
    }
}

/// Compute the peak linear Rec.2020 luminance of a colour scale relative to
/// SDR reference white (1.0). Used as `max_content_boost` for the gain map.
pub fn peak_content_boost(scale: &ColourScale) -> f32 {
    let mut max_linear = 0.0f32;
    for i in 0..256 {
        let t = i as f32 / 255.0;
        let pq = colour_map(t, scale);
        for c in 0..3 {
            let linear = colcon::pq_eotf(pq[c]) * (10000.0 / 203.0);
            if linear > max_linear {
                max_linear = linear;
            }
        }
    }
    max_linear.max(1.0)
}

/// Map `t ∈ [0, 1]` through a colour scale, producing PQ-encoded Rec.2020 RGB.
pub fn colour_map(t: f32, scale: &ColourScale) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);

    // 1. Interpolate in Jzazbz
    let jzazbz = match scale {
        ColourScale::Uplifted { profile_hdr, .. } => lut_lerp(t, profile_hdr),
        ColourScale::Native { control_points } => jzazbz_spline(t, control_points),
    };

    jzazbz_to_pq_rec2020(jzazbz)
}

/// Map `t ∈ [0, 1]` through a colour scale, producing sRGB `[f32; 3]` in `[0, 1]`.
pub fn colour_map_sdr(t: f32, scale: &ColourScale) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);

    let jzazbz = match scale {
        ColourScale::Uplifted { profile_sdr, .. } => lut_lerp(t, profile_sdr),
        ColourScale::Native { control_points } => jzazbz_spline(t, control_points),
    };

    let mut pixel = jzazbz;
    colcon::convert_space(Space::JZAZBZ, Space::SRGB, &mut pixel);
    // Clamp to [0, 1]
    for c in &mut pixel {
        *c = c.clamp(0.0, 1.0);
    }
    pixel
}

/// Convert Jzazbz to PQ-encoded Rec.2020 RGB.
fn jzazbz_to_pq_rec2020(jzazbz: [f32; 3]) -> [f32; 3] {
    // Jzazbz → XYZ
    let mut xyz = jzazbz;
    colcon::convert_space(Space::JZAZBZ, Space::XYZ, &mut xyz);

    // XYZ → linear Rec.2020
    let linear = xyz_to_rec2020(xyz);

    // Scale for PQ: colcon's XYZ uses Y=1.0 for D65 white (≈ 203 cd/m² SDR reference white).
    // PQ OETF expects absolute luminance normalised to [0, 1] where 1.0 = 10000 cd/m².
    // So we scale by 203/10000.
    let pq_scale = 203.0 / 10000.0;

    [
        colcon::pq_oetf(linear[0] * pq_scale),
        colcon::pq_oetf(linear[1] * pq_scale),
        colcon::pq_oetf(linear[2] * pq_scale),
    ]
}

/// Linearly interpolate within a 256-entry LUT.
fn lut_lerp(t: f32, lut: &[[f32; 3]]) -> [f32; 3] {
    let idx = t * 255.0;
    let lo = (idx as usize).min(254);
    let hi = lo + 1;
    let frac = idx - lo as f32;

    let mut result = [0.0f32; 3];
    for c in 0..3 {
        result[c] = lut[lo][c] + frac * (lut[hi][c] - lut[lo][c]);
    }
    result
}

/// Generate a 256×3 HDR colormap as a flat `Vec<f32>` (768 floats, PQ Rec.2020).
pub fn colormap_hdr(scale: &ColourScale) -> Vec<f32> {
    let mut out = Vec::with_capacity(768);
    for i in 0..256 {
        let t = i as f32 / 255.0;
        let [r, g, b] = colour_map(t, scale);
        out.push(r);
        out.push(g);
        out.push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_sdr_boost_calibration() {
        // Verify that from_sdr_boost produces the requested boost ratio
        for target_boost in [1.0, 2.0, 4.0, 8.0] {
            let scale = ColourScale::from_sdr_boost(&colorous::MAGMA, target_boost);
            let actual = peak_content_boost(&scale);
            eprintln!(
                "target_boost={:.1}: actual peak = {:.2}x",
                target_boost, actual
            );
            // Allow some tolerance — the boost is approximate because
            // Magma's brightest sRGB colour isn't pure white
            let ratio = actual / target_boost;
            assert!(
                ratio > 0.5 && ratio < 2.0,
                "boost={}: actual {:.2} is too far from target",
                target_boost,
                actual
            );
        }
    }

    #[test]
    fn colour_map_endpoints_not_nan() {
        let scale = ColourScale::magma_hdr();
        for &t in &[0.0f32, 0.5, 1.0] {
            let rgb = colour_map(t, &scale);
            for (c, &v) in rgb.iter().enumerate() {
                assert!(!v.is_nan(), "NaN at t={} channel {}", t, c);
                assert!(v >= 0.0, "negative at t={} channel {}: {}", t, c, v);
                assert!(v <= 1.0, "PQ output > 1 at t={} channel {}: {}", t, c, v);
            }
        }
    }

    #[test]
    fn colour_map_sdr_endpoints_not_nan() {
        let scale = ColourScale::magma_hdr();
        for &t in &[0.0f32, 0.5, 1.0] {
            let rgb = colour_map_sdr(t, &scale);
            for (c, &v) in rgb.iter().enumerate() {
                assert!(!v.is_nan(), "NaN at t={} channel {}", t, c);
                assert!(v >= 0.0 && v <= 1.0, "out of range at t={} channel {}: {}", t, c, v);
            }
        }
    }

    #[test]
    fn colormap_hdr_length() {
        let scale = ColourScale::viridis_hdr();
        let cmap = colormap_hdr(&scale);
        assert_eq!(cmap.len(), 768);
    }

    #[test]
    fn jzazbz_round_trip() {
        // Convert known Jzazbz values through XYZ and back, verify low error.
        let test_values: Vec<[f32; 3]> = vec![
            [0.01, 0.0, 0.0],
            [0.05, 0.02, -0.01],
            [0.10, -0.01, 0.03],
            [0.15, 0.0, 0.0],
            [0.20, 0.01, -0.02],
            [0.005, 0.005, 0.005],
            [0.12, -0.02, -0.01],
            [0.08, 0.03, 0.02],
            [0.18, -0.005, 0.01],
            [0.03, 0.0, -0.005],
        ];

        for original in &test_values {
            let mut xyz = *original;
            colcon::convert_space(Space::JZAZBZ, Space::XYZ, &mut xyz);
            let mut back = xyz;
            colcon::convert_space(Space::XYZ, Space::JZAZBZ, &mut back);
            for c in 0..3 {
                assert!(
                    (original[c] - back[c]).abs() < 1e-4,
                    "round-trip error for {:?} channel {}: {} vs {}",
                    original,
                    c,
                    original[c],
                    back[c]
                );
            }
        }
    }

    /// Compute max/min ratio of non-zero Jz steps in a profile.
    fn jz_step_ratio(profile: &[[f32; 3]]) -> f32 {
        let diffs: Vec<f32> = profile
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs())
            .collect();
        let non_zero: Vec<f32> = diffs.iter().copied().filter(|&d| d > 1e-8).collect();
        if non_zero.is_empty() {
            return 1.0;
        }
        let max_d = non_zero.iter().copied().fold(f32::MIN, f32::max);
        let min_d = non_zero.iter().copied().fold(f32::MAX, f32::min);
        max_d / min_d
    }

    #[test]
    fn uniformity_check() {
        // Verify that the HDR stretch doesn't make the Jz step ratio worse than
        // the original SDR profile. The original gradients (designed in CIELAB)
        // already have non-uniform Jz steps — we just check we don't amplify it.
        let scales = [
            ("viridis", ColourScale::viridis_hdr()),
            ("cividis", ColourScale::cividis_hdr()),
            ("inferno", ColourScale::inferno_hdr()),
            ("magma", ColourScale::magma_hdr()),
            ("plasma", ColourScale::plasma_hdr()),
        ];

        for (name, scale) in &scales {
            let (sdr_profile, hdr_profile) = match scale {
                ColourScale::Uplifted {
                    profile_sdr,
                    profile_hdr,
                } => (profile_sdr, profile_hdr),
                _ => unreachable!(),
            };

            let sdr_ratio = jz_step_ratio(sdr_profile);
            let hdr_ratio = jz_step_ratio(hdr_profile);

            // Linear stretch should preserve the ratio exactly (within floating point)
            assert!(
                (hdr_ratio - sdr_ratio).abs() < 1.0,
                "{}: HDR ratio {:.2} diverged from SDR ratio {:.2}",
                name,
                hdr_ratio,
                sdr_ratio,
            );
        }
    }
}
