struct Uniforms {
    res_time: vec4<f32>,   // width, height, viz_time, beat_time
    audio_a: vec4<f32>,    // sub_bass, bass, low_mid, mid
    audio_b: vec4<f32>,    // high_mid, treble, rms, beat_pulse
    audio_c: vec4<f32>,    // beat_count, stereo_balance, peak, reactivity
    params_a: vec4<f32>,   // speed, brightness, glow, trail_decay
    params_b: vec4<f32>,   // hue_shift, crossfade_t, _pad0, aspect
    modes: vec4<u32>,      // mode_a, mode_b, low_end_mode, _pad1
    palette_a: array<vec4<f32>, 5>,
    palette_b: array<vec4<f32>, 5>,
}

struct AudioBuffer {
    spectrum: array<vec4<f32>, 16>, // 64 bands
    waveform: array<vec4<f32>, 32>, // 128 samples
}

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<uniform> audio: AudioBuffer;
@group(0) @binding(2) var prev_tex: texture_2d<f32>;
@group(0) @binding(3) var prev_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0)
    );
    let p = positions[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318530;

fn falloff(inner: f32, outer: f32, x: f32) -> f32 {
    return 1.0 - smoothstep(inner, max(outer, inner + 1e-4), x);
}

fn safe_atan2(y: f32, x: f32) -> f32 {
    let tiny = abs(x) < 1e-5 && abs(y) < 1e-5;
    let sx = select(x, 1e-5, tiny);
    return atan2(y, sx);
}

fn sanitize_scalar(v: f32) -> f32 {
    return select(0.0, clamp(v, 0.0, 5.0), v >= 0.0 && v <= 1e6);
}

fn sanitize_col(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(sanitize_scalar(c.r), sanitize_scalar(c.g), sanitize_scalar(c.b));
}

// Infinitely smooth C-infinity wave noise (zero grid-cell discontinuities on any GPU)
fn noise2d(p: vec2<f32>) -> f32 {
    let a = sin(p.x * 1.43 + cos(p.y * 1.17 + 0.4)) * cos(p.y * 1.39 - sin(p.x * 0.97 + 1.1));
    let b = sin((p.x * 0.86 + p.y * 0.51) * 1.61 + 2.1) * cos((p.x * 0.51 - p.y * 0.86) * 1.53 - 0.7);
    return clamp(0.5 + 0.25 * (a + b), 0.0, 1.0);
}

fn fbm_fast(p_in: vec2<f32>) -> f32 {
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    let v0 = noise2d(p_in);
    let p1 = rot * p_in * 1.92 + vec2<f32>(1.73, 2.91);
    let v1 = noise2d(p1);
    return clamp((v0 * 0.65 + v1 * 0.35), 0.0, 1.0);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    if u.modes.z == 1u {
        return fbm_fast(p_in);
    }
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 4; i++) {
        v += a * noise2d(p);
        p = rot * p * 1.92 + vec2<f32>(1.73, 2.91);
        a *= 0.5;
    }
    return clamp(v / 0.9375, 0.0, 1.0);
}

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, -s, s, c);
}

fn hue_rotate(col: vec3<f32>, angle: f32) -> vec3<f32> {
    if abs(angle) < 0.001 {
        return col;
    }
    let k = vec3<f32>(0.57735, 0.57735, 0.57735);
    let cos_a = cos(angle);
    return max(vec3<f32>(0.0), col * cos_a + cross(k, col) * sin(angle) + k * dot(k, col) * (1.0 - cos_a));
}

fn raw_spec(idx: u32) -> f32 {
    let ci = min(idx, 63u);
    return audio.spectrum[ci / 4u][ci % 4u];
}

fn sample_spec(t_in: f32) -> f32 {
    let t = clamp(t_in, 0.0, 1.0) * 63.0;
    let i0 = u32(floor(t));
    let i1 = min(i0 + 1u, 63u);
    let f = fract(t);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(raw_spec(i0), raw_spec(i1), s);
}

fn raw_wave(idx: u32) -> f32 {
    let ci = min(idx, 127u);
    return audio.waveform[ci / 4u][ci % 4u];
}

fn sample_wave(t_in: f32) -> f32 {
    let t = clamp(t_in, 0.0, 1.0) * 127.0;
    let i1 = u32(floor(t));
    let i0 = select(0u, i1 - 1u, i1 > 0u);
    let i2 = min(i1 + 1u, 127u);
    let i3 = min(i1 + 2u, 127u);
    let f = fract(t);
    let p0 = raw_wave(i0);
    let p1 = raw_wave(i1);
    let p2 = raw_wave(i2);
    let p3 = raw_wave(i3);
    return 0.5 * ((2.0 * p1)
        + (-p0 + p2) * f
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f * f * f);
}

fn pal_grad(pal: array<vec4<f32>, 5>, t_in: f32) -> vec3<f32> {
    let t = clamp(t_in, 0.0, 1.0);
    if t < 0.35 {
        return mix(pal[1].rgb, pal[2].rgb, t / 0.35);
    } else if t < 0.72 {
        return mix(pal[2].rgb, pal[3].rgb, (t - 0.35) / 0.37);
    } else {
        return mix(pal[3].rgb, pal[4].rgb, (t - 0.72) / 0.28);
    }
}

fn star_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

// ---------------------------------------------------------------------------
// 0: Aurora Schleier
// ---------------------------------------------------------------------------
fn mode_aurora(uv: vec2<f32>, p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z * 0.36;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let treble = min(u.audio_b.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    var col = pal[0].rgb * (0.9 + 0.35 * (1.0 - uv.y));

    let star_grid = p * 26.0;
    let star_cell = floor(star_grid);
    let star_rnd = star_hash(star_cell);
    if star_rnd > 0.962 && uv.y < 0.85 {
        let off = vec2<f32>(fract(star_rnd * 19.7) - 0.5, fract(star_rnd * 41.3) - 0.5) * 0.45;
        let d = length(fract(star_grid) - 0.5 - off);
        let tw = 0.4 + 0.6 * sin(u.res_time.z * 2.2 + star_rnd * 45.0);
        col += pal[4].rgb * falloff(0.0, 0.14, d) * tw * (0.30 + treble * 0.65);
    }

    let curtains = select(4, 3, u.modes.z == 1u);
    for (var i = 0; i < 4; i++) {
        if i >= curtains {
            break;
        }
        let fi = f32(i);
        let band_e = min(sample_spec(0.08 + fi * 0.22) * react, 1.4);
        let flow_x = p.x * (1.0 + fi * 0.32) + t * (0.24 + fi * 0.08);
        let curtain_y = -0.22 + fi * 0.14
            + sin(flow_x * 1.35 + fi * 1.9) * (0.14 + bass * 0.08)
            + (fbm(vec2<f32>(flow_x, t * 0.28 + fi * 2.1)) - 0.5) * (0.28 + mid * 0.14);

        let dy = p.y - curtain_y;
        let lower = smoothstep(-0.08, 0.03, dy);
        let decay_rate = max(2.8 - band_e * 0.95, 1.1);
        let upper = exp(-max(dy, 0.0) * decay_rate);
        let rays = 0.65 + 0.35 * noise2d(vec2<f32>(p.x * 4.2 + t * 0.45, fi * 7.0 + p.y * 1.4));
        let ribbon = lower * upper * rays * (0.36 + band_e * 0.68 + beat * 0.16);

        let c = pal_grad(pal, fi / 3.0 * 0.8 + 0.12 * sin(p.x + t));
        col += c * ribbon * (0.42 * glow);
    }

    return col;
}

// ---------------------------------------------------------------------------
// 1: Flüssige Seide (Optimized with fbm_fast for domain warps)
// ---------------------------------------------------------------------------
fn mode_liquid_silk(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z * 0.25;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let q = vec2<f32>(
        fbm_fast(p * 1.15 + vec2<f32>(t * 0.55, -t * 0.35)),
        fbm_fast(p * 1.15 + vec2<f32>(-t * 0.45, t * 0.65) + vec2<f32>(5.2, 1.3))
    );
    let warp = 1.1 + bass * 0.6 + beat * 0.22;
    let r = vec2<f32>(
        fbm_fast(p * 1.3 + warp * q + vec2<f32>(1.7, 9.2) + t * 0.22),
        fbm_fast(p * 1.3 + warp * q + vec2<f32>(8.3, 2.8) - t * 0.20)
    );
    let f = fbm(p * 1.05 + r * (1.15 + mid * 0.35));

    let ridge = smoothstep(0.36, 0.78, f);
    let silk_line = exp(-abs(f - 0.54) * 20.0) * (0.28 + glow * 0.42 + beat * 0.32);
    let base = mix(pal[0].rgb * 0.9, pal[1].rgb * 0.65, smoothstep(0.24, 0.60, f));
    let mid_col = mix(base, pal[2].rgb * 0.72, smoothstep(0.45, 0.85, length(q)));
    let acc_col = mix(mid_col, pal[3].rgb * 0.78, ridge * 0.62);

    return acc_col * (0.34 + 0.32 * min(u.audio_b.z * react, 1.2)) + pal[4].rgb * silk_line * 0.38;
}

// ---------------------------------------------------------------------------
// 2: Zen Horizont
// ---------------------------------------------------------------------------
fn mode_zen_horizon(uv: vec2<f32>, p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    var col = pal[0].rgb * 0.85;
    let spec_bg = min(sample_spec(abs(p.x) / max(u.params_b.w, 0.5)) * react, 1.2);
    col += pal[1].rgb * exp(-abs(p.y) * 4.5) * (0.14 + spec_bg * 0.32);

    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let x_u = clamp(uv.x + (fi - 1.0) * 0.015 * sin(t * 0.4 + fi), 0.0, 1.0);
        let w = sample_wave(x_u) * (0.24 + 0.15 * min(react, 1.6)) * (1.0 - fi * 0.22);
        let carrier = sin(p.x * (2.2 + fi * 1.1) + t * (0.9 - fi * 0.22) + fi * 1.6) * (0.045 + bass * 0.04);
        let y_target = w + carrier;

        let d = abs(p.y - y_target);
        let core = falloff(0.0, 0.013, d);
        let halo = exp(-d * (22.0 - fi * 3.0)) * (0.35 + glow * 0.45);
        let layer_col = pal_grad(pal, fi * 0.38 + 0.15);
        col += layer_col * (core * 1.1 + halo * 0.55);

        if p.y < -0.02 {
            let d_ref = abs((-p.y * 1.45) - abs(y_target));
            let ref_glow = exp(-d_ref * 12.0) * 0.16 * exp(p.y * 2.2);
            col += layer_col * ref_glow;
        }
    }

    col += pal[4].rgb * exp(-abs(p.y) * 85.0) * (0.22 + beat * 0.45);
    return col;
}

// ---------------------------------------------------------------------------
// 3: Sternenwarp
// ---------------------------------------------------------------------------
fn mode_star_warp(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;
    let warp_t = u.res_time.w * 0.55;

    var col = pal[0].rgb * 0.72;

    let ang = safe_atan2(p.y, p.x);
    let neb = fbm(p * 1.7 + vec2<f32>(cos(u.res_time.z * 0.1), sin(u.res_time.z * 0.1)));
    let neb_spec = min(sample_spec(abs(ang) / PI) * react, 1.2);
    col += mix(pal[1].rgb, pal[3].rgb, neb) * pow(neb, 1.8) * (0.18 + neb_spec * 0.28);

    let layers = select(4, 2, u.modes.z == 1u);
    for (var l = 0; l < 4; l++) {
        if l >= layers {
            break;
        }
        let fl = f32(l);
        let depth = fract(warp_t * (0.34 + fl * 0.11) + fl * 0.25);
        let scale = mix(17.0, 2.2, depth);
        let fade = smoothstep(0.0, 0.20, depth) * falloff(0.75, 1.0, depth);
        let rot_m = rot2(fl * 0.7 + u.res_time.z * 0.05);
        let uv_s = rot_m * p * scale;
        let id = floor(uv_s);
        let gv = fract(uv_s) - 0.5;
        let rnd = star_hash(id + fl * 31.7);

        if rnd > 0.70 {
            let off = vec2<f32>(fract(rnd * 17.3) - 0.5, fract(rnd * 43.1) - 0.5) * 0.42;
            let diff = gv - off;
            let star_world_dir = normalize(id + 0.5 + off + vec2<f32>(1e-4));
            let along = dot(diff, star_world_dir);
            let streak_half = 0.05 + min(bass * 0.14 + beat * 0.16, 0.30);
            let perp = length(diff - star_world_dir * clamp(along, -streak_half, streak_half));
            let star_sz = 0.036 + 0.030 * fract(rnd * 91.0);
            let star = exp(-perp / star_sz * 2.5) * falloff(0.18, 0.48, length(diff)) * fade * (0.7 + glow * 0.55);
            let star_col = pal_grad(pal, fract(rnd * 7.1));
            col += star_col * star;
        }
    }

    let r = length(p);
    col += pal[4].rgb * exp(-r * 6.0) * (0.18 + beat * 0.45);
    return col;
}

// ---------------------------------------------------------------------------
// 4: Neon Spektrum
// ---------------------------------------------------------------------------
fn mode_neon_spectrum(uv: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let react = u.audio_c.w;
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    var col = pal[0].rgb * 0.75;

    let num_bars = 48.0;
    let sym_x = abs(uv.x - 0.5) * 2.0;
    let bar_pos = sym_x * num_bars;
    let bar_idx = floor(bar_pos);
    let bar_f = fract(bar_pos);

    let freq_t = clamp((bar_idx + 0.5) / num_bars, 0.0, 1.0);
    let amp = clamp(sample_spec(freq_t) * react * 0.40, 0.0, 0.44);

    let y_center = uv.y - 0.54;
    let abs_y = abs(y_center);
    let is_reflection = y_center > 0.0;
    let height_limit = select(amp, amp * 0.55, is_reflection);

    let bar_mask_x = falloff(0.28, 0.44, abs(bar_f - 0.5));
    let bar_mask_y = falloff(max(height_limit - 0.008, 0.0), height_limit + 0.010, abs_y);
    let bar_body = bar_mask_x * bar_mask_y * step(0.006, height_limit);

    let seg = 0.82 + 0.18 * smoothstep(0.12, 0.42, abs(fract(abs_y * 44.0) - 0.5));
    let bar_col = pal_grad(pal, freq_t * 0.85 + abs_y * 0.5);
    let ref_att = select(1.0, 0.34 * exp(-abs_y * 4.5), is_reflection);

    col += bar_col * bar_body * seg * ref_att * (0.76 + glow * 0.28);

    if height_limit > 0.015 {
        let cap_dist = abs(abs_y - (height_limit + 0.018));
        let cap = bar_mask_x * falloff(0.0, 0.009, cap_dist) * ref_att;
        col += pal[4].rgb * cap * (0.75 + beat * 0.38);
    }

    let aura = exp(-max(abs_y - height_limit, 0.0) * 22.0) * exp(-abs(bar_f - 0.5) * 2.6) * ref_att;
    col += bar_col * aura * (0.08 + amp * 1.1) * glow;

    col += pal[4].rgb * exp(-abs(y_center) * 90.0) * (0.30 + beat * 0.60);
    return col;
}

// ---------------------------------------------------------------------------
// 5: Bass Reaktor
// ---------------------------------------------------------------------------
fn mode_bass_reactor(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z;
    let react = u.audio_c.w;
    let sub = min(u.audio_a.x * react, 1.5);
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let rp = rot2(t * 0.18) * p;
    let r = length(rp);
    let ang = safe_atan2(rp.y, rp.x);
    let norm_ang = abs(ang) / PI;

    var col = pal[0].rgb * 0.72;

    let core_r = 0.15 + sub * 0.08 + beat * 0.04;
    let core_glow = exp(-max(r - core_r, 0.0) * 12.0) * (0.42 + glow * 0.35);
    let inner_core = falloff(max(core_r - 0.02, 0.0), core_r + 0.015, r);
    col += mix(pal[1].rgb, pal[3].rgb, inner_core * 0.65) * (inner_core * 0.62 + core_glow * 0.48);

    let spike_sector = fract(norm_ang * 32.0) - 0.5;
    let spec_v = min(sample_spec(norm_ang) * react, 1.3);
    let spike_len = core_r + 0.05 + spec_v * 0.45;
    let spike_w = falloff(0.06, 0.34, abs(spike_sector));
    let spike_r = falloff(max(spike_len - 0.01, 0.0), spike_len + 0.016, r)
        * smoothstep(max(core_r - 0.015, 0.0), core_r + 0.015, r);
    let spike_col = pal_grad(pal, norm_ang * 0.8 + spec_v * 0.3);
    col += spike_col * spike_w * spike_r * (0.78 + glow * 0.35);

    let ring1_r = 0.50 + mid * 0.11 + 0.025 * sin(ang * 6.0 + t * 2.2);
    let ring1 = exp(-abs(r - ring1_r) * 46.0) * (0.42 + glow * 0.5);
    col += pal[2].rgb * ring1;

    for (var w = 0; w < 2; w++) {
        let wave_phase = fract(u.res_time.w * 0.42 + f32(w) * 0.5);
        let wave_r = core_r + wave_phase * 1.15;
        let wave = exp(-abs(r - wave_r) * 30.0) * (1.0 - wave_phase) * (0.28 + bass * 0.75 + beat * 0.65);
        col += pal[3].rgb * wave;
    }

    return col;
}

// ---------------------------------------------------------------------------
// 6: Cyber Tunnel
// ---------------------------------------------------------------------------
fn mode_cyber_tunnel(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.w;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let center_shift = vec2<f32>(sin(u.res_time.z * 0.65) * 0.12, cos(u.res_time.z * 0.52) * 0.09) * (0.5 + mid * 0.5);
    let q = rot2(sin(u.res_time.z * 0.35) * 0.55) * (p - center_shift);

    let a = safe_atan2(q.y, q.x);
    let hex_n = 6.0;
    let sec = TAU / hex_n;
    let hex_r = length(q) * cos(fract(a / sec + 0.5) * sec - sec * 0.5);
    let raw_r = mix(length(q), hex_r, 0.52);
    let r = max(raw_r, 0.04);

    let z = 0.65 / r + t * 1.75;
    let spec = min(sample_spec(abs(a) / PI) * react, 1.3);

    var col = pal[0].rgb * 0.65;

    let ring_grid = abs(fract(z * 1.15) - 0.5);
    let rail_grid = abs(fract((a / sec) * 2.0 + z * 0.10) - 0.5);
    let ring_sharp = max(24.0 - beat * 6.0, 10.0);
    let rings = exp(-ring_grid * ring_sharp);
    let rails = exp(-rail_grid * 26.0);

    let depth_fade = smoothstep(0.06, 0.38, length(q));
    let tunnel_col = pal_grad(pal, fract(z * 0.14 + spec * 0.22));

    col += tunnel_col * (rings * (0.45 + bass * 0.65) + rails * (0.30 + spec * 0.58)) * depth_fade * (0.48 + glow * 0.42);
    col += pal[4].rgb * exp(-length(q) * 8.5) * (0.24 + beat * 0.55);
    return col;
}

// ---------------------------------------------------------------------------
// 7: Kaleidoskop Prisma
// ---------------------------------------------------------------------------
fn mode_kaleidoscope(p_in: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z * 0.5;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let p = rot2(t * 0.22 + beat * 0.12) * p_in;
    let r = length(p);
    var a = safe_atan2(p.y, p.x);

    let folds = 10.0;
    let sector = TAU / folds;
    a = abs(fract(a / sector) - 0.5) * sector;
    let kp = vec2<f32>(cos(a), sin(a)) * r;

    var col = pal[0].rgb * 0.85;
    var acc = vec3<f32>(0.0);

    var zp = kp * (1.15 + bass * 0.30);
    let iters = select(4, 3, u.modes.z == 1u);
    for (var i = 0; i < 4; i++) {
        if i >= iters {
            break;
        }
        let fi = f32(i);
        zp = abs(zp) / (dot(zp, zp) + 0.22) - vec2<f32>(0.72 + 0.16 * sin(t + fi), 0.58 + 0.14 * cos(t * 0.8 + fi));
        zp = rot2(0.45 + mid * 0.22) * zp;

        let spec = min(sample_spec(fi * 0.25 + 0.08) * react, 1.3);
        let d = abs(length(zp) - (0.36 + spec * 0.22));
        let shard = exp(-d * 20.0) * (0.38 + glow * 0.42 + beat * 0.25);
        acc += pal_grad(pal, fi * 0.28 + r * 0.35) * shard;
    }

    col += acc * 0.30;
    col += pal[4].rgb * exp(-r * 8.5) * (0.16 + beat * 0.40);
    return col;
}

// ---------------------------------------------------------------------------
// 8: Club Laser Show
// ---------------------------------------------------------------------------
fn mode_club_lasers(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let treble = min(u.audio_b.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let haze = fbm(p * 1.8 + vec2<f32>(t * 0.25, -t * 0.16));
    var col = pal[0].rgb * 0.92 + pal[1].rgb * pow(haze, 2.4) * (0.07 + bass * 0.14 + treble * 0.08);

    let max_e = select(3, 2, u.modes.z == 1u);
    let max_b = select(5, 3, u.modes.z == 1u);
    for (var e = 0; e < 3; e++) {
        if e >= max_e {
            break;
        }
        let fe = f32(e);
        let origin = select(
            select(vec2<f32>(-1.05, 0.92), vec2<f32>(1.05, 0.92), e == 1),
            vec2<f32>(0.0, -0.95),
            e == 2
        );
        let to_p = p - origin;

        for (var b = 0; b < 5; b++) {
            if b >= max_b {
                break;
            }
            let fb = f32(b);
            let spec = min(sample_spec((fe * 5.0 + fb) / 15.0) * react, 1.3);
            let sweep = sin(t * (1.35 + fe * 0.32) + fb * 0.85 + fe * 2.1) * (0.36 + bass * 0.20);
            let target_ang = select(-PI * 0.5, PI * 0.5, e == 2) + (fb - f32(max_b - 1) * 0.5) * 0.24 + sweep;
            let ray_dir = vec2<f32>(cos(target_ang), sin(target_ang));

            let proj = dot(to_p, ray_dir);
            if proj > 0.0 {
                let perp = abs(to_p.x * ray_dir.y - to_p.y * ray_dir.x);
                let cone_w = 0.006 + proj * 0.012;
                let beam_core = exp(-perp / cone_w * 2.4);
                let beam_glow = exp(-perp / (cone_w * 4.2)) * (0.22 + haze * 0.55);
                let atten = 1.0 / (0.75 + proj * 0.65);

                let intensity = (0.30 + spec * 0.85 + beat * 0.38) * (0.48 + glow * 0.38) * atten;
                let beam_col = pal_grad(pal, (fb + fe * 1.5) / 7.0);
                col += (beam_col * beam_glow * 0.36 + mix(beam_col, pal[4].rgb, 0.45) * beam_core * 0.72) * intensity;
            }
        }
    }

    return col;
}

// ---------------------------------------------------------------------------
// 9: Plasma Gewitter
// ---------------------------------------------------------------------------
fn mode_plasma_storm(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    var col = pal[0].rgb * 0.85;
    var field = 0.0;
    var orb_cols = vec3<f32>(0.0);

    let orbs = select(6, 4, u.modes.z == 1u);
    for (var i = 0; i < 6; i++) {
        if i >= orbs {
            break;
        }
        let fi = f32(i);
        let spec = min(sample_spec(fi / 6.0) * react, 1.3);
        let orbit_r = 0.30 + 0.32 * sin(t * 0.45 + fi * 1.3) + bass * 0.12;
        let ang = t * (0.62 + fi * 0.16) * select(1.0, -1.0, (i % 2) == 1) + fi * 1.05;
        let center = vec2<f32>(cos(ang), sin(ang * 1.15)) * orbit_r;

        let d2 = dot(p - center, p - center) + 0.025;
        let contrib = (0.034 + spec * 0.028 + beat * 0.018) / d2;
        field += contrib;
        orb_cols += pal_grad(pal, fi / 5.0) * contrib;
    }

    let elec_noise = fbm(p * 4.2 + vec2<f32>(t * 1.7, -t * 1.3));
    let arc = exp(-abs(field - 1.35 + (elec_noise - 0.5) * (0.95 + mid * 0.75)) * 9.0);
    let core = smoothstep(1.3, 3.2, field);

    col += (orb_cols / (1.0 + field * 0.55)) * 0.36 * (0.55 + glow * 0.42);
    col += pal[4].rgb * arc * (0.48 + glow * 0.52 + beat * 0.45);
    col += mix(pal[2].rgb, pal[4].rgb, 0.4) * core * 0.38;
    return col;
}

// ---------------------------------------------------------------------------
// 10: Synthwave Grid
// ---------------------------------------------------------------------------
fn mode_synthwave_grid(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.w;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let horizon = 0.04;
    var col = pal[0].rgb;

    if p.y >= horizon {
        let sky_t = clamp((p.y - horizon) / 0.92, 0.0, 1.0);
        col = mix(pal[1].rgb * 0.35, pal[0].rgb, sky_t);

        let sun_pos = p - vec2<f32>(0.0, horizon + 0.30);
        let sun_d = length(sun_pos);
        let sun_r = 0.30 + bass * 0.032;
        let sun_mask = falloff(max(sun_r - 0.012, 0.0), sun_r + 0.012, sun_d);
        let stripe_wave = fract((p.y - horizon) * 16.0 - t * 0.25);
        let stripe = select(step(0.28, stripe_wave), 1.0, p.y > horizon + 0.32);
        let sun_col = mix(pal[1].rgb, pal[4].rgb, clamp((p.y - horizon) * 1.8, 0.0, 1.0));
        col += sun_col * sun_mask * stripe * 1.15;
        col += pal[1].rgb * exp(-max(sun_d - sun_r, 0.0) * 8.0) * (0.42 + glow * 0.42);

        let freq_x = abs(p.x) / max(u.params_b.w, 0.5);
        let mtn_h = horizon + 0.03 + min(sample_spec(freq_x * 0.9) * react, 1.2) * 0.26;
        if p.y < mtn_h {
            col = pal[0].rgb * 0.65;
            col += pal[3].rgb * exp(-(mtn_h - p.y) * 52.0) * (0.9 + beat * 0.4);
        }
    } else {
        let dy = max(horizon - p.y, 0.015);
        let gz = 0.35 / dy + t * 2.1;
        let gx = p.x / dy * 0.55;

        let sharpness = mix(8.0, 26.0, smoothstep(0.015, 0.35, dy));
        let line_x = exp(-abs(fract(gx) - 0.5) * sharpness);
        let line_z = exp(-abs(fract(gz) - 0.5) * sharpness);
        let grid = max(line_x, line_z) * smoothstep(0.015, 0.12, dy);

        col = pal[0].rgb * 0.78 + pal[2].rgb * grid * (0.72 + bass * 0.62 + glow * 0.45);
    }

    col += pal[4].rgb * exp(-abs(p.y - horizon) * 75.0) * (0.52 + beat * 0.60);
    return col;
}

// ---------------------------------------------------------------------------
// 11: Kosmos Mandala
// ---------------------------------------------------------------------------
fn mode_cosmic_mandala(p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    let t = u.res_time.z * 0.5;
    let react = u.audio_c.w;
    let bass = min(u.audio_a.y * react, 1.5);
    let mid = min(u.audio_a.w * react, 1.5);
    let treble = min(u.audio_b.y * react, 1.5);
    let beat = min(u.audio_b.w * react, 1.2);
    let glow = u.params_a.z;

    let r = length(p);
    let a = safe_atan2(p.y, p.x);

    var col = pal[0].rgb * 0.72;

    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let petals = 5.0 + fi * 3.0;
        let rot_a = a + t * (0.35 - fi * 0.22) * select(1.0, -1.0, i == 1);
        let spec = min(sample_spec(fi * 0.3 + 0.1) * react, 1.3);
        let rose_r = (0.24 + fi * 0.20 + bass * 0.08) * (0.72 + 0.28 * cos(petals * rot_a) + spec * 0.22);
        let d = abs(r - rose_r);
        let line = exp(-d * 36.0) * (0.62 + glow * 0.55 + beat * 0.35);
        col += pal_grad(pal, fi * 0.35 + 0.15) * line;
    }

    for (var k = 0; k < 8; k++) {
        let fk = f32(k);
        let orb_a = fk * (TAU / 8.0) + t * 0.6;
        let orb_r = 0.48 + 0.08 * sin(t * 1.5 + fk) + mid * 0.10;
        let node_p = vec2<f32>(cos(orb_a), sin(orb_a)) * orb_r;
        let nd = length(p - node_p);
        let node = exp(-nd * 26.0) * (0.55 + treble * 0.75 + beat * 0.45);
        col += pal[4].rgb * node * 0.52;
    }

    col += pal[3].rgb * exp(-r * 8.5) * (0.25 + beat * 0.52);
    return col;
}

fn eval_mode(mode_id: u32, uv: vec2<f32>, p: vec2<f32>, pal: array<vec4<f32>, 5>) -> vec3<f32> {
    switch mode_id {
        case 0u: { return mode_aurora(uv, p, pal); }
        case 1u: { return mode_liquid_silk(p, pal); }
        case 2u: { return mode_zen_horizon(uv, p, pal); }
        case 3u: { return mode_star_warp(p, pal); }
        case 4u: { return mode_neon_spectrum(uv, pal); }
        case 5u: { return mode_bass_reactor(p, pal); }
        case 6u: { return mode_cyber_tunnel(p, pal); }
        case 7u: { return mode_kaleidoscope(p, pal); }
        case 8u: { return mode_club_lasers(p, pal); }
        case 9u: { return mode_plasma_storm(p, pal); }
        case 10u: { return mode_synthwave_grid(p, pal); }
        default: { return mode_cosmic_mandala(p, pal); }
    }
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_visualizer(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = max(u.params_b.w, 0.1);
    let p = vec2<f32>((in.uv.x * 2.0 - 1.0) * aspect, 1.0 - in.uv.y * 2.0);

    var fresh = eval_mode(u.modes.x, in.uv, p, u.palette_a);
    let xf = u.params_b.y;
    if xf < 0.999 && (u.modes.x != u.modes.y || any(u.palette_a[1] != u.palette_b[1])) {
        let prev_c = eval_mode(u.modes.y, in.uv, p, u.palette_b);
        fresh = mix(prev_c, fresh, xf);
    }

    fresh = sanitize_col(hue_rotate(fresh, u.params_b.x));
    let mapped = aces_tonemap(fresh * u.params_a.y);

    // Rgba8Unorm feedback trail with clean zero-floor subtraction + 1/512 dither
    let trail_decay = clamp(u.params_a.w, 0.0, 0.90);
    let zoom = select(0.996, 0.988, u.modes.x == 3u || u.modes.x == 6u || u.modes.x == 7u);
    let trail_uv = (in.uv - 0.5) * zoom + 0.5;
    let prev_col = textureSample(prev_tex, prev_samp, trail_uv).rgb;
    let decayed = max(prev_col * trail_decay - vec3<f32>(0.0045), vec3<f32>(0.0));

    let combined = mix(mapped, max(mapped, decayed), trail_decay * 0.72);
    let dither = (star_hash(in.pos.xy + vec2<f32>(u.res_time.z * 11.3, 0.0)) - 0.5) * (1.0 / 255.0);
    return vec4<f32>(clamp(combined + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// ---------------------------------------------------------------------------
// Pass 2: Lightweight bilinear upscale + gentle projector edge vignette
// ---------------------------------------------------------------------------
@fragment
fn fs_present(in: VsOut) -> @location(0) vec4<f32> {
    let rgb = textureSample(prev_tex, prev_samp, in.uv).rgb;
    let d = length(in.uv - 0.5);
    let vig = 1.0 - smoothstep(0.48, 0.92, d) * 0.25;
    return vec4<f32>(rgb * vig, 1.0);
}
