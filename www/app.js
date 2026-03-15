// Load WASM module
let wasmModule = null;
let wasmReady = false;

// WebGL2 state
let gl = null;
let glProgram = null;
let glDataTexture = null;
let glColormapTexture = null;
let glVao = null;
let canvasHDR = false; // true if HDR display pipeline is active

// Cached state for re-rendering without recomputation
let cachedFloatData = null;
let cachedColormapData = null;
let cachedImageSize = 0;
let cachedInputData = null;
let cachedParams = null;

const elements = {
    asNumberInput: document.getElementById('as-number'),
    curveTypeSelect: document.getElementById('curve-type'),
    colourScaleSelect: document.getElementById('colour-scale'),
    bitsPerPixelInput: document.getElementById('bits-per-pixel'),
    accumulateCheckbox: document.getElementById('accumulate'),
    valueModeSelect: document.getElementById('value-mode'),
    generateBtn: document.getElementById('generate-btn'),
    downloadBtn: document.getElementById('download-btn'),
    downloadHdrBtn: document.getElementById('download-hdr-btn'),
    canvas: document.getElementById('heatmap-canvas'),
    canvasContainer: document.getElementById('canvas-container'),
    loadingDiv: document.getElementById('loading'),
    processingDiv: document.getElementById('processing'),
    errorDiv: document.getElementById('error'),
    infoDiv: document.getElementById('info'),
    dataSourceRadios: document.querySelectorAll('input[name="data-source"]'),
    asnInputGroup: document.getElementById('asn-input-group'),
    dataInputGroup: document.getElementById('data-input-group'),
    dataFile: document.getElementById('data-file'),
    dataTextarea: document.getElementById('data-textarea'),
    separatorSelect: document.getElementById('separator'),
    urlInputGroup: document.getElementById('url-input-group'),
    dataUrlInput: document.getElementById('data-url'),
    separatorGroup: document.getElementById('separator-group'),
    exposureSlider: document.getElementById('exposure-slider'),
    exposureValue: document.getElementById('exposure-value'),
    exposureControl: document.getElementById('exposure-control'),
    renderBadge: document.getElementById('render-badge'),
};

// ── WebGL2 setup ─────────────────────────────────────────────────────────────

const VERT_SRC = `#version 300 es
in vec2 a_position;
out vec2 v_texCoord;
void main() {
    gl_Position = vec4(a_position, 0.0, 1.0);
    v_texCoord = a_position * 0.5 + 0.5;
    v_texCoord.y = 1.0 - v_texCoord.y; // Y-flip
}`;

const FRAG_SRC = `#version 300 es
precision highp float;
in vec2 v_texCoord;
out vec4 fragColor;
uniform sampler2D u_dataTexture;
uniform sampler2D u_colormapTexture;
uniform float u_exposure;

void main() {
    float value = texture(u_dataTexture, v_texCoord).r;
    if (value < 0.0) { fragColor = vec4(0.0); return; }
    float idx = clamp(value, 0.0, 1.0);
    vec4 color = texture(u_colormapTexture, vec2(idx, 0.5));
    fragColor = vec4(color.rgb * u_exposure, color.a);
}`;

function initWebGL2() {
    canvasHDR = false;

    // Detect HDR display capability
    const hdrDisplay = window.matchMedia('(dynamic-range: high)').matches;

    // Enable HDR canvas if supported and display is HDR
    if (hdrDisplay && typeof elements.canvas.configureHighDynamicRange === 'function') {
        try {
            elements.canvas.configureHighDynamicRange({ mode: 'extended' });
            canvasHDR = true;
            console.log('Canvas HDR: extended mode enabled');
        } catch (e) {
            console.warn('Canvas HDR: configureHighDynamicRange failed:', e);
        }
    }

    try {
        gl = elements.canvas.getContext('webgl2', {
            premultipliedAlpha: false,
            preserveDrawingBuffer: true,
            colorSpace: canvasHDR ? 'display-p3' : 'srgb',
        });
        if (gl && canvasHDR && gl.drawingBufferColorSpace !== undefined) {
            gl.drawingBufferColorSpace = 'display-p3';
            console.log('WebGL2: display-p3 color space enabled');
        }
    } catch (_) {
        gl = null;
    }
    // Fallback without extended color space
    if (!gl) {
        canvasHDR = false;
        try {
            gl = elements.canvas.getContext('webgl2', {
                premultipliedAlpha: false,
                preserveDrawingBuffer: true,
            });
        } catch (_) {
            gl = null;
        }
    }
    if (!gl) return false;

    // Compile shaders
    const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vs || !fs) { gl = null; return false; }

    glProgram = gl.createProgram();
    gl.attachShader(glProgram, vs);
    gl.attachShader(glProgram, fs);
    gl.linkProgram(glProgram);
    if (!gl.getProgramParameter(glProgram, gl.LINK_STATUS)) {
        console.error('Shader link error:', gl.getProgramInfoLog(glProgram));
        gl = null;
        return false;
    }

    // Fullscreen quad VAO
    const positions = new Float32Array([-1,-1, 1,-1, -1,1, 1,1]);
    glVao = gl.createVertexArray();
    gl.bindVertexArray(glVao);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);
    const aPos = gl.getAttribLocation(glProgram, 'a_position');
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);

    return true;
}

function compileShader(gl, type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        console.error('Shader compile error:', gl.getShaderInfoLog(s));
        gl.deleteShader(s);
        return null;
    }
    return s;
}

function renderHDR(floatData, colormapData, imageSize, exposure) {
    elements.canvas.width = imageSize;
    elements.canvas.height = imageSize;
    gl.viewport(0, 0, imageSize, imageSize);
    gl.useProgram(glProgram);

    // Data texture (R32F)
    if (!glDataTexture) glDataTexture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, glDataTexture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, imageSize, imageSize, 0,
        gl.RED, gl.FLOAT, floatData);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    // Colormap texture (256x1 RGBA8)
    if (!glColormapTexture) glColormapTexture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, glColormapTexture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 256, 1, 0,
        gl.RGBA, gl.UNSIGNED_BYTE, colormapData);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    // Uniforms
    gl.uniform1i(gl.getUniformLocation(glProgram, 'u_dataTexture'), 0);
    gl.uniform1i(gl.getUniformLocation(glProgram, 'u_colormapTexture'), 1);
    gl.uniform1f(gl.getUniformLocation(glProgram, 'u_exposure'), exposure);

    // Draw
    gl.bindVertexArray(glVao);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindVertexArray(null);
}

// ── WASM init ────────────────────────────────────────────────────────────────

async function initWasm() {
    try {
        showLoading(true);
        hideError();

        const wasm = await import('./pkg/ip_heatmap.js');
        await wasm.default();

        wasmModule = {
            generate_heatmap: wasm.generate_heatmap,
            generate_heatmap_float: wasm.generate_heatmap_float,
            get_colormap: wasm.get_colormap,
            generate_heatmap_jpeg_hdr: wasm.generate_heatmap_jpeg_hdr,
            get_image_size: wasm.get_image_size,
        };
        wasmReady = true;

        // Try WebGL2
        const hasWebGL2 = initWebGL2();

        showLoading(false);
        const defaultBpp = parseInt(elements.bitsPerPixelInput.value, 10);
        const sz = wasmModule.get_image_size(defaultBpp);
        let mode;
        if (hasWebGL2 && canvasHDR) {
            mode = 'WebGL2 HDR';
        } else if (hasWebGL2) {
            mode = 'WebGL2 SDR';
        } else {
            mode = 'Canvas 2D SDR';
        }
        showInfo(`WASM loaded. Renderer: ${mode}. Image: ${sz}x${sz}`);
        showRenderBadge(hasWebGL2 ? (canvasHDR ? 'hdr' : 'webgl') : 'sdr');

        console.log('WASM module initialized successfully, WebGL2:', hasWebGL2);
    } catch (error) {
        showLoading(false);
        showError(`Failed to load WASM module: ${error.message}. Make sure to build with 'wasm-pack build --target web --out-dir www/pkg'`);
        console.error('WASM initialization error:', error);
    }
}

// ── Data fetching ────────────────────────────────────────────────────────────

async function fetchASPrefixes(asn) {
    const asnNumber = asn.replace(/^AS/i, '');
    const url = `https://stat.ripe.net/data/announced-prefixes/data.json?resource=AS${asnNumber}`;

    try {
        const response = await fetch(url);
        if (!response.ok) {
            throw new Error(`HTTP ${response.status}: ${response.statusText}`);
        }

        const data = await response.json();
        if (!data.data || !data.data.prefixes) {
            throw new Error('Invalid response format from RIPEstat API');
        }

        const prefixes = data.data.prefixes;
        if (prefixes.length === 0) {
            throw new Error(`No prefixes found for AS${asnNumber}`);
        }

        const ipv4Prefixes = prefixes
            .map(p => p.prefix)
            .filter(prefix => !prefix.includes(':'))
            .join('\n');

        if (!ipv4Prefixes) {
            throw new Error(`No IPv4 prefixes found for AS${asnNumber}`);
        }

        return {
            prefixes: ipv4Prefixes,
            count: prefixes.filter(p => !p.prefix.includes(':')).length,
            asn: asnNumber
        };
    } catch (error) {
        if (error.name === 'TypeError' && error.message.includes('fetch')) {
            throw new Error('Network error: Unable to reach RIPEstat API. Check your internet connection.');
        }
        throw error;
    }
}

function getSelectedDataSource() {
    for (const radio of elements.dataSourceRadios) {
        if (radio.checked) return radio.value;
    }
    return 'asn';
}

function readFileAsText(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = () => reject(new Error('Failed to read file'));
        reader.readAsText(file);
    });
}

async function fetchDataFromUrl(url) {
    const response = await fetch(url);
    if (!response.ok) {
        throw new Error(`HTTP ${response.status}: ${response.statusText}`);
    }

    // Decompress gzip if the URL ends in .gz or the response is gzip-encoded
    const contentType = response.headers.get('content-type') || '';
    const isGzip = url.endsWith('.gz') || contentType.includes('gzip');

    if (isGzip && typeof DecompressionStream !== 'undefined') {
        const ds = new DecompressionStream('gzip');
        const decompressed = response.body.pipeThrough(ds);
        const text = await new Response(decompressed).text();
        return text;
    }

    return await response.text();
}

// ── Heatmap generation ───────────────────────────────────────────────────────

function collectParams() {
    const dataSource = getSelectedDataSource();
    const separatorValue = elements.separatorSelect.value;
    return {
        curveType: elements.curveTypeSelect.value,
        colourScale: elements.colourScaleSelect.value,
        bitsPerPixel: parseInt(elements.bitsPerPixelInput.value, 10),
        accumulate: elements.accumulateCheckbox.checked,
        valueMode: elements.valueModeSelect.value,
        separator: ((dataSource === 'data' || dataSource === 'url') && separatorValue !== 'auto') ? separatorValue : null,
    };
}

async function generateHeatmap() {
    if (!wasmReady) {
        showError('WASM module not loaded yet. Please wait...');
        return;
    }

    hideError();
    hideInfo();
    showProcessing(true);
    elements.canvasContainer.classList.add('hidden');

    try {
        const params = collectParams();
        let inputData;
        let infoLabel;

        const dataSource = getSelectedDataSource();

        if (dataSource === 'asn') {
            const asNumber = elements.asNumberInput.value.trim();
            if (!asNumber) throw new Error('Please enter an AS number');

            showInfo('Fetching prefixes from RIPEstat API...');
            const { prefixes, count, asn } = await fetchASPrefixes(asNumber);
            inputData = prefixes;
            infoLabel = `AS${asn} (${count} prefixes)`;
            showInfo(`Fetched ${count} IPv4 prefixes for AS${asn}. Generating heatmap...`);
        } else if (dataSource === 'url') {
            const url = elements.dataUrlInput.value.trim();
            if (!url) throw new Error('Please enter a URL');

            showInfo(`Fetching data from ${url}...`);
            inputData = await fetchDataFromUrl(url);
            infoLabel = new URL(url).pathname.split('/').pop() || 'remote data';
            showInfo(`Fetched data from URL. Generating heatmap...`);
        } else {
            const file = elements.dataFile.files[0];
            const textareaValue = elements.dataTextarea.value.trim();

            if (file) {
                inputData = await readFileAsText(file);
                infoLabel = file.name;
            } else if (textareaValue) {
                inputData = textareaValue;
                infoLabel = 'pasted data';
            } else {
                throw new Error('Please upload a file or paste data');
            }
            showInfo('Generating heatmap...');
        }

        cachedInputData = inputData;
        cachedParams = params;
        cachedImageSize = wasmModule.get_image_size(params.bitsPerPixel);

        if (gl) {
            // WebGL2 path: get float data + colormap, render with shader
            cachedFloatData = new Float32Array(
                wasmModule.generate_heatmap_float(
                    inputData, params.curveType, null, null,
                    params.accumulate, params.bitsPerPixel,
                    params.colourScale, params.valueMode, params.separator
                )
            );

            cachedColormapData = new Uint8Array(
                wasmModule.get_colormap(params.colourScale, params.valueMode)
            );

            const exposure = parseFloat(elements.exposureSlider.value);
            renderHDR(cachedFloatData, cachedColormapData, cachedImageSize, exposure);

            elements.exposureControl.classList.remove('hidden');
            elements.downloadHdrBtn.classList.remove('hidden');
        } else {
            // Canvas 2D fallback
            const rgbaData = wasmModule.generate_heatmap(
                inputData, params.curveType, null, null,
                params.accumulate, params.bitsPerPixel,
                params.colourScale, params.valueMode, params.separator
            );
            renderToCanvas2D(rgbaData);

            elements.exposureControl.classList.add('hidden');
            elements.downloadHdrBtn.classList.add('hidden');
        }

        showProcessing(false);
        elements.canvasContainer.classList.remove('hidden');
        showInfo(`Successfully generated heatmap for ${infoLabel}`);

    } catch (error) {
        showProcessing(false);
        showError(error.message);
        console.error('Error generating heatmap:', error);
    }
}

function renderToCanvas2D(rgbaData) {
    const bitsPerPixel = parseInt(elements.bitsPerPixelInput.value, 10);
    const imageSize = wasmModule.get_image_size(bitsPerPixel);

    elements.canvas.width = imageSize;
    elements.canvas.height = imageSize;

    const ctx = elements.canvas.getContext('2d');
    const imageData = new ImageData(
        new Uint8ClampedArray(rgbaData),
        imageSize,
        imageSize
    );
    ctx.putImageData(imageData, 0, 0);
}

// ── Live controls (no WASM re-computation) ───────────────────────────────────

elements.exposureSlider.addEventListener('input', () => {
    const exposure = parseFloat(elements.exposureSlider.value);
    elements.exposureValue.textContent = exposure.toFixed(2);
    if (gl && cachedFloatData && cachedColormapData) {
        renderHDR(cachedFloatData, cachedColormapData, cachedImageSize, exposure);
    }
});

// Instant colormap switching (WebGL2 only)
elements.colourScaleSelect.addEventListener('change', () => {
    if (!gl || !cachedFloatData || !wasmReady) return;
    const colourScale = elements.colourScaleSelect.value;
    const valueMode = elements.valueModeSelect.value;
    cachedColormapData = new Uint8Array(
        wasmModule.get_colormap(colourScale, valueMode)
    );
    const exposure = parseFloat(elements.exposureSlider.value);
    renderHDR(cachedFloatData, cachedColormapData, cachedImageSize, exposure);
});

// ── Downloads ────────────────────────────────────────────────────────────────

function getDownloadLabel() {
    const asNumber = elements.asNumberInput.value.trim().replace(/^AS/i, '');
    return getSelectedDataSource() === 'asn' ? `AS${asNumber}` : 'custom';
}

function downloadPNG() {
    try {
        elements.canvas.toBlob((blob) => {
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = `heatmap-${getDownloadLabel()}-${Date.now()}.png`;
            document.body.appendChild(a);
            a.click();
            document.body.removeChild(a);
            URL.revokeObjectURL(url);
        }, 'image/png');
    } catch (error) {
        showError(`Failed to download PNG: ${error.message}`);
    }
}

function downloadHDRJPEG() {
    if (!cachedInputData || !cachedParams) {
        showError('Generate a heatmap first');
        return;
    }
    try {
        const p = cachedParams;
        const jpegBytes = wasmModule.generate_heatmap_jpeg_hdr(
            cachedInputData, p.curveType, null, null,
            p.accumulate, p.bitsPerPixel,
            p.colourScale, p.valueMode, p.separator,
            85, parseFloat(elements.exposureSlider.value)
        );
        const blob = new Blob([jpegBytes], { type: 'image/jpeg' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `heatmap-${getDownloadLabel()}-${Date.now()}-hdr.jpg`;
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
    } catch (error) {
        showError(`Failed to generate HDR JPEG: ${error.message}`);
    }
}

// ── UI helpers ───────────────────────────────────────────────────────────────

function showRenderBadge(mode) {
    // mode: 'hdr' | 'webgl' | 'sdr'
    const badge = elements.renderBadge;
    badge.classList.remove('hidden', 'hdr', 'sdr', 'webgl');

    if (mode === 'hdr') {
        badge.classList.add('hdr');
        badge.innerHTML = 'HDR';
        badge.title = 'HDR display pipeline active (extended dynamic range)';
    } else if (mode === 'webgl') {
        badge.classList.add('webgl');
        badge.innerHTML = 'SDR <a href="https://developer.chrome.com/blog/new-in-webgpu-139#enable_the_feature" target="_blank" title="How to enable HDR canvas in Chrome">(?)</a>';
        badge.title = 'WebGL2 active but HDR canvas not available. On Chrome, enable chrome://flags/#enable-experimental-web-platform-features';
    } else {
        badge.classList.add('sdr');
        badge.innerHTML = 'SDR';
        badge.title = 'Canvas 2D fallback (WebGL2 not available)';
    }
}

function showLoading(show) {
    elements.loadingDiv.classList.toggle('hidden', !show);
    elements.generateBtn.disabled = show;
}

function showProcessing(show) {
    elements.processingDiv.classList.toggle('hidden', !show);
    elements.generateBtn.disabled = show;
}

function showError(message) {
    elements.errorDiv.textContent = message;
    elements.errorDiv.classList.remove('hidden');
}

function hideError() {
    elements.errorDiv.classList.add('hidden');
}

function showInfo(message) {
    elements.infoDiv.textContent = message;
    elements.infoDiv.classList.remove('hidden');
}

function hideInfo() {
    elements.infoDiv.classList.add('hidden');
}

// Data source toggle
function updateDataSourceVisibility() {
    const source = getSelectedDataSource();
    elements.asnInputGroup.classList.toggle('hidden', source !== 'asn');
    elements.dataInputGroup.classList.toggle('hidden', source !== 'data');
    elements.urlInputGroup.classList.toggle('hidden', source !== 'url');
    elements.separatorGroup.classList.toggle('hidden', source !== 'data' && source !== 'url');
}

elements.dataSourceRadios.forEach(radio => {
    radio.addEventListener('change', updateDataSourceVisibility);
});

// Clear file input when textarea gets content and vice versa
elements.dataTextarea.addEventListener('input', () => {
    if (elements.dataTextarea.value.trim()) {
        elements.dataFile.value = '';
    }
});
elements.dataFile.addEventListener('change', () => {
    if (elements.dataFile.files[0]) {
        elements.dataTextarea.value = '';
    }
});

// Event listeners
elements.generateBtn.addEventListener('click', generateHeatmap);
elements.downloadBtn.addEventListener('click', downloadPNG);
elements.downloadHdrBtn.addEventListener('click', downloadHDRJPEG);

// Allow Enter key to trigger generation
elements.asNumberInput.addEventListener('keypress', (e) => {
    if (e.key === 'Enter') generateHeatmap();
});
elements.dataUrlInput.addEventListener('keypress', (e) => {
    if (e.key === 'Enter') generateHeatmap();
});

// Sync UI with browser-restored form state, then init WASM
updateDataSourceVisibility();
initWasm();
