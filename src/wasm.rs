use wasm_bindgen::prelude::*;
use crate::{Heatmap, DomainType, ValueMode, image_size_for_bpp};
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

    let gradient = parse_gradient(colour_scale)?;

    let value_mode: ValueMode = value_mode.parse()
        .map_err(|e: String| JsValue::from_str(&e))?;

    let sep_char = separator.and_then(|s| s.chars().next());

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

    heatmap.process_input_from_string(input_data)
        .map_err(|e| JsValue::from_str(&format!("Failed to process input: {}", e)))?;

    Ok(heatmap)
}

fn parse_gradient(colour_scale: &str) -> Result<&'static colorous::Gradient, JsValue> {
    match colour_scale.to_lowercase().as_str() {
        "magma" => Ok(&colorous::MAGMA),
        "inferno" => Ok(&colorous::INFERNO),
        "plasma" => Ok(&colorous::PLASMA),
        "viridis" => Ok(&colorous::VIRIDIS),
        "cividis" => Ok(&colorous::CIVIDIS),
        "turbo" => Ok(&colorous::TURBO),
        "warm" => Ok(&colorous::WARM),
        "cool" => Ok(&colorous::COOL),
        _ => Err(JsValue::from_str(&format!("Invalid colour scale: {}. Supported: magma, inferno, plasma, viridis, cividis, turbo, warm, cool", colour_scale))),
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
    let gradient = parse_gradient(colour_scale)?;
    let vm: ValueMode = value_mode.parse()
        .map_err(|e: String| JsValue::from_str(&e))?;

    // Build a dummy heatmap just to access get_colormap_rgba.
    // This is cheap — no buffer allocation needed beyond the minimum.
    let hm = Heatmap::new(
        DomainType::Linear,
        None,
        None,
        false,
        32, // 1x1 image — smallest possible
        gradient,
        vm,
        None,
    );

    Ok(hm.get_colormap_rgba())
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
