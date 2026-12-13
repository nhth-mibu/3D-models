struct Uniforms {
    view_proj: mat4x4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,
    flags: vec4<u32>, // x = 1 if target surface is sRGB (shader outputs linear)
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

fn encode_out(linear: vec3<f32>) -> vec4<f32> {
    let clamped = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    if u.flags.x != 0u {
        return vec4<f32>(clamped, 1.0);
    }
    return vec4<f32>(pow(clamped, vec3<f32>(1.0 / 2.2)), 1.0);
}

// ---- Fullscreen background gradient ----

struct BgOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv_y: f32,
};

@vertex
fn vs_bg(@builtin(vertex_index) vid: u32) -> BgOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    let p = pts[vid];
    var out: BgOut;
    out.pos = vec4<f32>(p, 0.99999, 1.0);
    // NDC y = +1 at top -> t = 0, NDC y = -1 at bottom -> t = 1 (matches CPU gradient)
    out.uv_y = 0.5 - p.y * 0.5;
    return out;
}

@fragment
fn fs_bg(in: BgOut) -> @location(0) vec4<f32> {
    let t = clamp(in.uv_y, 0.0, 1.0);
    let c = vec3<f32>(
        0.045 + 0.030 * (1.0 - t),
        0.050 + 0.035 * (1.0 - t),
        0.065 + 0.045 * (1.0 - t),
    );
    return encode_out(c);
}

// ---- Solid mesh pass (per-pixel Blinn-Phong + PBR factors) ----

struct SolidIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) emissive: vec3<f32>,
    @location(4) pbr: vec3<f32>, // x = metallic, y = roughness
};

struct SolidOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) emissive: vec3<f32>,
    @location(3) pbr: vec3<f32>,
};

@vertex
fn vs_solid(in: SolidIn) -> SolidOut {
    var out: SolidOut;
    out.pos = u.view_proj * vec4<f32>(in.pos, 1.0);
    out.normal = in.normal;
    out.color = in.color;
    out.emissive = in.emissive;
    out.pbr = in.pbr;
    return out;
}

@fragment
fn fs_solid(in: SolidOut) -> @location(0) vec4<f32> {
    let n_len = length(in.normal);
    let n_world = select(vec3<f32>(0.0, 0.0, 1.0), in.normal / n_len, n_len > 1e-6);
    var n = vec3<f32>(
        dot(n_world, u.right.xyz),
        dot(n_world, u.up.xyz),
        -dot(n_world, u.fwd.xyz),
    );
    if n.z < 0.0 {
        n = -n;
    }

    let key = normalize(vec3<f32>(-0.45, 0.6, 0.65));
    let fill = normalize(vec3<f32>(0.6, -0.2, 0.4));
    let half_key = normalize(key + vec3<f32>(0.0, 0.0, 1.0));

    let d1 = max(dot(n, key), 0.0);
    let d2 = max(dot(n, fill), 0.0);
    let rim = pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0) * 0.18;

    let metallic = clamp(in.pbr.x, 0.0, 1.0);
    let roughness = clamp(in.pbr.y, 0.0, 1.0);
    let shininess = 8.0 + pow(1.0 - roughness, 2.0) * 120.0;
    let spec_pow = pow(max(dot(n, half_key), 0.0), shininess);
    let spec_strength = (0.15 + 0.30 * (1.0 - roughness)) * spec_pow;
    let spec_tint = mix(vec3<f32>(1.0), in.color, metallic);
    let diff_scale = 1.0 - 0.55 * metallic;
    let light = (0.18 + 0.72 * d1 + 0.22 * d2) * diff_scale + rim;

    let rgb = in.color * light + spec_tint * spec_strength + in.emissive;
    return encode_out(rgb);
}

// ---- Wireframe & ground-grid pass ----

struct LineIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
};

struct LineOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_line(in: LineIn) -> LineOut {
    var out: LineOut;
    var clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    clip.z -= 0.0002 * clip.w;
    out.pos = clip;
    out.color = in.color;
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    return encode_out(in.color);
}
