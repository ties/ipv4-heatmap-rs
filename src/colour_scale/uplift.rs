use colcon::Space;
use colorous::Gradient;

/// Sample 256 evenly-spaced colours from an sRGB gradient and convert each to Jzazbz.
pub fn extract_jzazbz_profile(gradient: &Gradient) -> Vec<[f32; 3]> {
    (0..256)
        .map(|i| {
            let t = i as f64 / 255.0;
            let (r, g, b) = gradient.eval_continuous(t).as_tuple();
            let mut pixel = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
            colcon::convert_space(Space::SRGB, Space::JZAZBZ, &mut pixel);
            pixel
        })
        .collect()
}

/// Linearly remap the Jz (lightness) channel of every entry in `profile`,
/// mapping `[jz_min_sdr, jz_max_sdr]` to `[jz_min_hdr, jz_max_hdr]`.
/// The az/bz chromaticity channels are preserved unchanged.
pub fn stretch_profile(
    profile: &[[f32; 3]],
    jz_min_sdr: f32,
    jz_max_sdr: f32,
    jz_min_hdr: f32,
    jz_max_hdr: f32,
) -> Vec<[f32; 3]> {
    let sdr_range = jz_max_sdr - jz_min_sdr;
    if sdr_range.abs() < 1e-10 {
        return profile.to_vec();
    }
    let hdr_range = jz_max_hdr - jz_min_hdr;
    profile
        .iter()
        .map(|&[jz, az, bz]| {
            let t = (jz - jz_min_sdr) / sdr_range;
            let jz_new = jz_min_hdr + t * hdr_range;
            [jz_new, az, bz]
        })
        .collect()
}

/// Find the (min, max) Jz values in a profile.
pub fn profile_jz_bounds(profile: &[[f32; 3]]) -> (f32, f32) {
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    for &[jz, _, _] in profile {
        if jz < min {
            min = jz;
        }
        if jz > max {
            max = jz;
        }
    }
    (min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_white_jz_value() {
        let mut white = [1.0f32, 1.0, 1.0];
        colcon::convert_space(Space::SRGB, Space::JZAZBZ, &mut white);
        // Record what colcon produces — this is our calibration anchor.
        // Jz should be positive and the chromatic channels near zero for white.
        assert!(white[0] > 0.0, "Jz for white should be positive: {}", white[0]);
        assert!(
            white[1].abs() < 0.01,
            "az for white should be near zero: {}",
            white[1]
        );
        assert!(
            white[2].abs() < 0.01,
            "bz for white should be near zero: {}",
            white[2]
        );
        // Print for manual calibration (visible with `cargo test -- --nocapture`)
        eprintln!("sRGB white → Jzazbz: Jz={}, az={}, bz={}", white[0], white[1], white[2]);
    }

    #[test]
    fn extract_profile_length() {
        let profile = extract_jzazbz_profile(&colorous::MAGMA);
        assert_eq!(profile.len(), 256);
    }

    #[test]
    fn stretch_preserves_chromaticity() {
        let profile = extract_jzazbz_profile(&colorous::VIRIDIS);
        let (min_jz, max_jz) = profile_jz_bounds(&profile);
        let stretched = stretch_profile(&profile, min_jz, max_jz, min_jz * 0.5, max_jz * 2.0);
        for (orig, new) in profile.iter().zip(stretched.iter()) {
            assert_eq!(orig[1], new[1], "az should be unchanged");
            assert_eq!(orig[2], new[2], "bz should be unchanged");
        }
    }

    #[test]
    fn stretch_endpoints() {
        let profile = extract_jzazbz_profile(&colorous::MAGMA);
        let (min_jz, max_jz) = profile_jz_bounds(&profile);
        let new_min = 0.001;
        let new_max = 0.5;
        let stretched = stretch_profile(&profile, min_jz, max_jz, new_min, new_max);
        let (s_min, s_max) = profile_jz_bounds(&stretched);
        assert!((s_min - new_min).abs() < 1e-4, "stretched min: {} vs {}", s_min, new_min);
        assert!((s_max - new_max).abs() < 1e-4, "stretched max: {} vs {}", s_max, new_max);
    }
}
