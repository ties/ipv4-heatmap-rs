/// IEC 62087 / ITU-R BT.2020 XYZ-to-Rec.2020 linear RGB 3×3 matrix.
///
/// Source: derived from the BT.2020 chromaticities (xr=0.708, yr=0.292,
/// xg=0.170, yg=0.797, xb=0.131, yb=0.046) with D65 white point.
const XYZ_TO_REC2020: [[f32; 3]; 3] = [
    [ 1.7166511880, -0.3556707838, -0.2533662814],
    [-0.6666843518,  1.6164812366,  0.0157685458],
    [ 0.0176398574, -0.0427706133,  0.9421031212],
];

/// Inverse matrix: Rec.2020 linear RGB to XYZ.
#[cfg(test)]
const REC2020_TO_XYZ: [[f32; 3]; 3] = [
    [0.6369580484, 0.1446169036, 0.1688809752],
    [0.2627002120, 0.6779980715, 0.0593017165],
    [0.0000000000, 0.0280726930, 1.0609850577],
];

/// Convert CIE XYZ to Rec.2020 linear RGB. Negatives are clamped to 0.
pub fn xyz_to_rec2020(xyz: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = xyz;
    [
        (XYZ_TO_REC2020[0][0] * x + XYZ_TO_REC2020[0][1] * y + XYZ_TO_REC2020[0][2] * z).max(0.0),
        (XYZ_TO_REC2020[1][0] * x + XYZ_TO_REC2020[1][1] * y + XYZ_TO_REC2020[1][2] * z).max(0.0),
        (XYZ_TO_REC2020[2][0] * x + XYZ_TO_REC2020[2][1] * y + XYZ_TO_REC2020[2][2] * z).max(0.0),
    ]
}

/// Convert Rec.2020 linear RGB back to CIE XYZ (for validation).
#[cfg(test)]
pub fn rec2020_to_xyz(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    [
        REC2020_TO_XYZ[0][0] * r + REC2020_TO_XYZ[0][1] * g + REC2020_TO_XYZ[0][2] * b,
        REC2020_TO_XYZ[1][0] * r + REC2020_TO_XYZ[1][1] * g + REC2020_TO_XYZ[1][2] * b,
        REC2020_TO_XYZ[2][0] * r + REC2020_TO_XYZ[2][1] * g + REC2020_TO_XYZ[2][2] * b,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xyz_rec2020_round_trip() {
        // D65 white point in XYZ
        let white_xyz = [0.95047, 1.0, 1.08883];
        let rgb = xyz_to_rec2020(white_xyz);
        let back = rec2020_to_xyz(rgb);
        for i in 0..3 {
            assert!(
                (white_xyz[i] - back[i]).abs() < 1e-4,
                "channel {}: {} vs {}",
                i,
                white_xyz[i],
                back[i]
            );
        }
    }

    #[test]
    fn xyz_to_rec2020_clamps_negatives() {
        // A colour that might produce a negative channel
        let xyz = [0.0, 0.0, 1.0]; // pure blue-ish in XYZ
        let rgb = xyz_to_rec2020(xyz);
        for (i, &v) in rgb.iter().enumerate() {
            assert!(v >= 0.0, "channel {} should be >= 0, got {}", i, v);
        }
    }
}
