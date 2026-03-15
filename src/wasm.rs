use wasm_bindgen::prelude::*;
use crate::{Heatmap, DomainType, ValueMode, image_size_for_bpp, colour_scale};
use colorous;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn get_image_size(bits_per_pixel: u8) -> u32 {
    image_size_for_bpp(bits_per_pixel)
}

/// Parse and validate parameters, returning a Heatmap with data already processed.
fn build_heatmap(
    input_data: &str,
    curve_type: &str,
    min_value: Option<f64>,
    max_value: Option<f64>,
    accumulate: bool,
    bits_per_pixel: u8,
    colour_scale: &str,
    value_mode: &str,
    separator: Option<String>,
) -> Result<Heatmap, JsValue> {
    let domain_type = match curve_type.to_lowercase().as_str() {
        "linear" => DomainType::Linear,
        "logarithmic" => DomainType::Logarithmic,
        _ => return Err(JsValue::from_str(&format!("Invalid curve type: {}. Must be 'linear' or 'logarithmic'", curve_type))),
    };

    if bits_per_pixel < 8 {
        return Err(JsValue::from_str(&format!(
            "bits_per_pixel must be at least 8 (got {}). Each pixel represents 2^bits_per_pixel IPs.",
            bits_per_pixel
        )));
    }
    if bits_per_pixel > 24 {
        return Err(JsValue::from_str(&format!(
            "bits_per_pixel cannot exceed 24 (got {})",
            bits_per_pixel
        )));
    }
    if bits_per_pixel % 2 != 0 {
        return Err(JsValue::from_str(&format!(
            "bits_per_pixel must be even (got {})",
            bits_per_pixel
        )));
    }

    let parsed = parse_scale(colour_scale)?;

    let value_mode: ValueMode = value_mode.parse()
        .map_err(|e: String| JsValue::from_str(&e))?;

    let sep_char = separator.and_then(|s| s.chars().next());

    // Native scales need a placeholder gradient for Heatmap::new
    let gradient = match &parsed {
        ParsedScale::Gradient(g) => *g,
        ParsedScale::Native(_) => &colorous::MAGMA,
    };

    let mut heatmap = Heatmap::new(
        domain_type,
        min_value,
        max_value,
        accumulate,
        bits_per_pixel,
        gradient,
        value_mode,
        sep_char,
    );

    if let ParsedScale::Native(ns) = parsed {
        heatmap.set_native_scale(ns);
    }

    heatmap.process_input_from_string(input_data)
        .map_err(|e| JsValue::from_str(&format!("Failed to process input: {}", e)))?;

    Ok(heatmap)
}

enum ParsedScale {
    Gradient(&'static colorous::Gradient),
    Native(colour_scale::ColourScale),
}

fn parse_scale(colour_scale: &str) -> Result<ParsedScale, JsValue> {
    match colour_scale.to_lowercase().as_str() {
        "magma" => Ok(ParsedScale::Gradient(&colorous::MAGMA)),
        "inferno" => Ok(ParsedScale::Gradient(&colorous::INFERNO)),
        "plasma" => Ok(ParsedScale::Gradient(&colorous::PLASMA)),
        "viridis" => Ok(ParsedScale::Gradient(&colorous::VIRIDIS)),
        "cividis" => Ok(ParsedScale::Gradient(&colorous::CIVIDIS)),
        "turbo" => Ok(ParsedScale::Gradient(&colorous::TURBO)),
        "warm" => Ok(ParsedScale::Gradient(&colorous::WARM)),
        "cool" => Ok(ParsedScale::Gradient(&colorous::COOL)),
        "ember" => Ok(ParsedScale::Native(colour_scale::ColourScale::ember())),
        "arctic" => Ok(ParsedScale::Native(colour_scale::ColourScale::arctic())),
        "toxic" => Ok(ParsedScale::Native(colour_scale::ColourScale::toxic())),
        _ => Err(JsValue::from_str(&format!(
            "Invalid colour scale: {}. Supported: magma, inferno, plasma, viridis, cividis, turbo, warm, cool, ember, arctic, toxic",
            colour_scale
        ))),
    }
}

#[wasm_bindgen]
pub fn generate_heatmap(
    input_data: &str,
    curve_type: &str,
    min_value: Option<f64>,
    max_value: Option<f64>,
    accumulate: bool,
    bits_per_pixel: u8,
    colour_scale: &str,
    value_mode: &str,
    separator: Option<String>,
) -> Result<Vec<u8>, JsValue> {
    let heatmap = build_heatmap(
        input_data, curve_type, min_value, max_value,
        accumulate, bits_per_pixel, colour_scale, value_mode, separator,
    )?;

    let rgba_data = heatmap.get_rgba_data()
        .map_err(|e| JsValue::from_str(&format!("Failed to generate RGBA data: {}", e)))?;

    Ok(rgba_data)
}

/// Returns single-channel float data for WebGL2 rendering.
#[wasm_bindgen]
pub fn generate_heatmap_float(
    input_data: &str,
    curve_type: &str,
    min_value: Option<f64>,
    max_value: Option<f64>,
    accumulate: bool,
    bits_per_pixel: u8,
    colour_scale: &str,
    value_mode: &str,
    separator: Option<String>,
) -> Result<Vec<f32>, JsValue> {
    let heatmap = build_heatmap(
        input_data, curve_type, min_value, max_value,
        accumulate, bits_per_pixel, colour_scale, value_mode, separator,
    )?;

    heatmap.get_float_data()
        .map_err(|e| JsValue::from_str(&format!("Failed to generate float data: {}", e)))
}

/// Returns 256-entry RGBA colormap (1024 bytes) without needing input data.
#[wasm_bindgen]
pub fn get_colormap(colour_scale: &str, value_mode: &str) -> Result<Vec<u8>, JsValue> {
    let parsed = parse_scale(colour_scale)?;
    let vm: ValueMode = value_mode.parse()
        .map_err(|e: String| JsValue::from_str(&e))?;

    let gradient = match &parsed {
        ParsedScale::Gradient(g) => *g,
        ParsedScale::Native(_) => &colorous::MAGMA,
    };

    let mut hm = Heatmap::new(
        DomainType::Linear,
        None,
        None,
        false,
        32, // 1x1 image — smallest possible
        gradient,
        vm,
        None,
    );

    if let ParsedScale::Native(ns) = parsed {
        hm.set_native_scale(ns);
    }

    Ok(hm.get_colormap_rgba())
}

/// Returns 256×3 HDR colormap as PQ-encoded Rec.2020 floats (768 floats).
/// `hdr_boost` is the peak luminance ratio over SDR (e.g. 4.0 = 4× brighter).
/// For native scales (ember, arctic, toxic), `hdr_boost` is ignored.
#[wasm_bindgen]
pub fn get_colormap_hdr(colour_scale: &str, value_mode: &str, hdr_boost: f32) -> Result<Vec<f32>, JsValue> {
    let parsed = parse_scale(colour_scale)?;
    let vm: ValueMode = value_mode.parse()
        .map_err(|e: String| JsValue::from_str(&e))?;

    let gradient = match &parsed {
        ParsedScale::Gradient(g) => *g,
        ParsedScale::Native(_) => &colorous::MAGMA,
    };

    let mut hm = Heatmap::new(
        DomainType::Linear,
        None,
        None,
        false,
        32,
        gradient,
        vm,
        None,
    );

    if let ParsedScale::Native(ns) = parsed {
        hm.set_native_scale(ns);
    }

    Ok(hm.get_colormap_hdr(hdr_boost))
}

/// Returns complete Ultra HDR JPEG bytes for download.
#[wasm_bindgen]
pub fn generate_heatmap_jpeg_hdr(
    input_data: &str,
    curve_type: &str,
    min_value: Option<f64>,
    max_value: Option<f64>,
    accumulate: bool,
    bits_per_pixel: u8,
    colour_scale: &str,
    value_mode: &str,
    separator: Option<String>,
    quality: u8,
    hdr_boost: f32,
) -> Result<Vec<u8>, JsValue> {
    let heatmap = build_heatmap(
        input_data, curve_type, min_value, max_value,
        accumulate, bits_per_pixel, colour_scale, value_mode, separator,
    )?;

    heatmap.encode_ultrahdr_jpeg(quality, hdr_boost)
        .map_err(|e| JsValue::from_str(&format!("Failed to encode Ultra HDR JPEG: {}", e)))
}
