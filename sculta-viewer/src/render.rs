//! Small CPU rasterizer and shared geometry packer for Sculta Viewer.
//!
//! Used directly by the software (`tiny-skia`) backend and provides packed
//! triangle/line/grid buffers and camera matrices to the GPU (`wgpu`) renderer.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use sculta_core::PolyMesh;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shading {
    #[default]
    Smooth,
    Flat,
    Wireframe,
}

impl Shading {
    pub const ALL: [Shading; 3] = [Shading::Smooth, Shading::Flat, Shading::Wireframe];
}

impl std::fmt::Display for Shading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Shading::Smooth => "Smooth",
            Shading::Flat => "Flat",
            Shading::Wireframe => "Wireframe",
        })
    }
}

pub type V3 = [f32; 3];

pub const FOV_Y: f32 = 0.6; // radians, ~34 degrees
pub const MAX_RENDER_DIM: u32 = 2048;

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// One triangle ready for drawing: corner indices, flat normal, smooth
/// corner normals, linear corner colours, linear emissive, and PBR factors.
#[derive(Debug)]
struct Tri {
    v: [usize; 3],
    flat: V3,
    smooth: [V3; 3],
    color: [V3; 3],
    emissive: V3,
    metallic: f32,
    roughness: f32,
}

/// Mesh data prepared once per Run, reused for every frame.
#[derive(Debug)]
pub struct ViewMesh {
    pos: Vec<V3>,
    tris: Vec<Tri>,
    edges: Vec<(usize, usize)>,
    closed: bool,
    pub min: V3,
    pub max: V3,
}

const DEFAULT_COLOR: V3 = [0.72, 0.76, 0.82];
const DEFAULT_ROUGHNESS: f32 = 0.55;
const SMOOTH_ANGLE_DEG: f32 = 50.0;
const LINE_COLOR: V3 = [0.55, 0.78, 1.0];
const GRID_COLOR: V3 = [0.16, 0.18, 0.22];

fn srgb_to_linear(c: f32) -> f32 {
    c.clamp(0.0, 1.0).powf(2.2)
}

fn linear_to_srgb_u8(c: f32) -> u8 {
    static LUT: OnceLock<[u8; 4096]> = OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut table = [0u8; 4096];
        for (i, slot) in table.iter_mut().enumerate() {
            let lin = i as f32 / 4095.0;
            let srgb = lin.powf(1.0 / 2.2);
            *slot = (srgb * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
        table
    });
    let idx = (c.clamp(0.0, 1.0) * 4095.0 + 0.5) as usize;
    lut[idx.min(4095)]
}

fn push_f32s(buf: &mut Vec<u8>, vals: &[f32]) {
    for &v in vals {
        buf.extend_from_slice(&v.to_ne_bytes());
    }
}

impl ViewMesh {
    pub fn from_mesh(mesh: &PolyMesh) -> Option<Self> {
        let pos: Vec<V3> = mesh
            .verts
            .iter()
            .map(|v| [v.x as f32, v.y as f32, v.z as f32])
            .collect();
        if pos.is_empty() || mesh.faces.is_empty() {
            return None;
        }
        let vert_finite: Vec<bool> = pos
            .iter()
            .map(|p| p.iter().all(|c| c.is_finite()))
            .collect();

        let mut face_valid: Vec<bool> = Vec::with_capacity(mesh.faces.len());
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];

        for f in &mesh.faces {
            let valid = f.verts.len() >= 3
                && f.verts
                    .iter()
                    .all(|&v| v < pos.len() && vert_finite[v]);
            face_valid.push(valid);
            if valid {
                for &v in &f.verts {
                    let p = pos[v];
                    for k in 0..3 {
                        min[k] = min[k].min(p[k]);
                        max[k] = max[k].max(p[k]);
                    }
                }
            }
        }
        if !min.iter().all(|c| c.is_finite()) || !max.iter().all(|c| c.is_finite()) {
            return None;
        }

        // Origin-shifted Newell's method in f64 avoids precision loss on small parts far from origin.
        let mut face_n: Vec<V3> = Vec::with_capacity(mesh.faces.len());
        let mut face_unit: Vec<V3> = Vec::with_capacity(mesh.faces.len());
        for (fi, f) in mesh.faces.iter().enumerate() {
            if !face_valid[fi] {
                face_n.push([0.0; 3]);
                face_unit.push([0.0, 0.0, 1.0]);
                continue;
            }
            let origin = mesh.verts[f.verts[0]];
            let mut n = [0.0f64; 3];
            let k = f.verts.len();
            for i in 0..k {
                let a = mesh.verts[f.verts[i]] - origin;
                let b = mesh.verts[f.verts[(i + 1) % k]] - origin;
                n[0] += (a.y - b.y) * (a.z + b.z);
                n[1] += (a.z - b.z) * (a.x + b.x);
                n[2] += (a.x - b.x) * (a.y + b.y);
            }
            let nf = [n[0] as f32, n[1] as f32, n[2] as f32];
            face_unit.push(norm(nf));
            face_n.push(nf); // un-normalised: length = 2 * area
        }

        // Vertex -> adjacent valid faces.
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); pos.len()];
        for (fi, f) in mesh.faces.iter().enumerate() {
            if !face_valid[fi] {
                continue;
            }
            for &v in &f.verts {
                adj[v].push(fi as u32);
            }
        }

        let cos_lim = SMOOTH_ANGLE_DEG.to_radians().cos();
        let mut tris = Vec::new();
        let mut edges = Vec::new();
        let mut seen = HashSet::new();
        let mut half_edges: HashMap<(usize, usize), u32> = HashMap::new();

        for (fi, f) in mesh.faces.iter().enumerate() {
            if !face_valid[fi] {
                continue;
            }
            let k = f.verts.len();
            let fn_unit = face_unit[fi];
            let mat = mesh.materials.get(f.mat_id as usize);
            let base = mat
                .map(|m| [m.color[0], m.color[1], m.color[2]])
                .unwrap_or(DEFAULT_COLOR);
            let metallic = mat.map(|m| m.metallic.clamp(0.0, 1.0)).unwrap_or(0.0);
            let roughness = mat
                .map(|m| m.roughness.clamp(0.0, 1.0))
                .unwrap_or(DEFAULT_ROUGHNESS);
            let emissive = mat
                .map(|m| {
                    let s = m.emissive_strength.max(0.0);
                    [
                        srgb_to_linear(m.emissive[0]) * s,
                        srgb_to_linear(m.emissive[1]) * s,
                        srgb_to_linear(m.emissive[2]) * s,
                    ]
                })
                .unwrap_or([0.0; 3]);

            // Corner normals with an auto-smooth angle so hard CAD edges stay crisp.
            let corner: Vec<V3> = f
                .verts
                .iter()
                .map(|&v| {
                    let mut acc = [0.0f32; 3];
                    for &g in &adj[v] {
                        let gi = g as usize;
                        if dot(face_unit[gi], fn_unit) >= cos_lim {
                            acc = add(acc, face_n[gi]);
                        }
                    }
                    if dot(acc, acc) > 1e-24 {
                        norm(acc)
                    } else {
                        fn_unit
                    }
                })
                .collect();
            let col: Vec<V3> = (0..k)
                .map(|i| {
                    let c = f
                        .colors
                        .get(i)
                        .map(|c| [c[0], c[1], c[2]])
                        .unwrap_or(base);
                    [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2])]
                })
                .collect();

            // Ear-clip concave n-gons and split concave quads safely via sculta-core.
            for [c0, c1, c2] in mesh.triangulate_face_corners(fi) {
                if c0 < k && c1 < k && c2 < k {
                    tris.push(Tri {
                        v: [f.verts[c0], f.verts[c1], f.verts[c2]],
                        flat: fn_unit,
                        smooth: [corner[c0], corner[c1], corner[c2]],
                        color: [col[c0], col[c1], col[c2]],
                        emissive,
                        metallic,
                        roughness,
                    });
                }
            }

            for i in 0..k {
                let a = f.verts[i];
                let b = f.verts[(i + 1) % k];
                if a == b {
                    continue;
                }
                *half_edges.entry((a, b)).or_insert(0) += 1;
                let key = (a.min(b), a.max(b));
                if seen.insert(key) {
                    edges.push(key);
                }
            }
        }

        if tris.is_empty() {
            return None;
        }
        let closed = !half_edges.is_empty()
            && half_edges
                .iter()
                .all(|(&(a, b), &cnt)| cnt == 1 && half_edges.get(&(b, a)) == Some(&1));

        Some(Self {
            pos,
            tris,
            edges,
            closed,
            min,
            max,
        })
    }

    pub fn center(&self) -> V3 {
        scale(add(self.min, self.max), 0.5)
    }

    pub fn radius(&self) -> f32 {
        (dot(sub(self.max, self.min), sub(self.max, self.min)).sqrt() * 0.5).max(1e-3)
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Pack solid triangle vertices for GPU upload: 15 floats (60 bytes) per vertex:
    /// `pos[3], normal[3], color_linear[3], emissive_linear[3], [metallic, roughness, 0.0]`.
    pub fn solid_vertices_packed(&self, flat: bool) -> (Vec<u8>, u32) {
        let count = self.tris.len() * 3;
        let mut out = Vec::with_capacity(count * 60);
        for t in &self.tris {
            let avg_color = if flat {
                scale(add(add(t.color[0], t.color[1]), t.color[2]), 1.0 / 3.0)
            } else {
                [0.0; 3]
            };
            for k in 0..3 {
                let p = self.pos[t.v[k]];
                let n = if flat { t.flat } else { t.smooth[k] };
                let c = if flat { avg_color } else { t.color[k] };
                push_f32s(&mut out, &p);
                push_f32s(&mut out, &n);
                push_f32s(&mut out, &c);
                push_f32s(&mut out, &t.emissive);
                push_f32s(&mut out, &[t.metallic, t.roughness, 0.0]);
            }
        }
        (out, count as u32)
    }

    /// Pack wireframe edge vertices for GPU upload: 6 floats (24 bytes) per vertex:
    /// `pos[3], color_linear[3]`.
    pub fn wireframe_vertices_packed(&self) -> (Vec<u8>, u32) {
        let count = self.edges.len() * 2;
        let mut out = Vec::with_capacity(count * 24);
        for &(a, b) in &self.edges {
            push_f32s(&mut out, &self.pos[a]);
            push_f32s(&mut out, &LINE_COLOR);
            push_f32s(&mut out, &self.pos[b]);
            push_f32s(&mut out, &LINE_COLOR);
        }
        (out, count as u32)
    }

    /// Pack ground-grid line segments for GPU upload: 6 floats (24 bytes) per vertex.
    pub fn grid_vertices_packed(&self) -> (Vec<u8>, u32) {
        let segs = grid_segments(self);
        let count = segs.len() * 2;
        let mut out = Vec::with_capacity(count * 24);
        for (a, b) in segs {
            push_f32s(&mut out, &a);
            push_f32s(&mut out, &GRID_COLOR);
            push_f32s(&mut out, &b);
            push_f32s(&mut out, &GRID_COLOR);
        }
        (out, count as u32)
    }

    #[cfg(test)]
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }
}

/// Orbit camera around a target, Z up (Sculta / 3D-printing convention).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: V3,
}

impl Camera {
    pub fn fit(mesh: &ViewMesh) -> Self {
        Self {
            yaw: -55f32.to_radians(),
            pitch: 28f32.to_radians(),
            distance: (mesh.radius() * 3.2).clamp(1e-4, 1e6),
            target: mesh.center(),
        }
    }

    pub fn basis(&self) -> (V3, V3, V3, V3) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let dir = [cp * cy, cp * sy, sp]; // from target to eye
        let eye = add(self.target, scale(dir, self.distance));
        let fwd = scale(dir, -1.0);
        let mut right = cross(fwd, [0.0, 0.0, 1.0]);
        if dot(right, right) < 1e-8 {
            right = [1.0, 0.0, 0.0];
        }
        let right = norm(right);
        let up = cross(right, fwd);
        (eye, right, up, fwd)
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.55, 1.55);
    }

    pub fn pan(&mut self, dx: f32, dy: f32, view_h: f32) {
        if !dx.is_finite() || !dy.is_finite() || !view_h.is_finite() {
            return;
        }
        let (_, right, up, _) = self.basis();
        let world_per_px = 2.0 * self.distance * (FOV_Y * 0.5).tan() / view_h.max(1.0);
        self.target = add(
            self.target,
            add(scale(right, -dx * world_per_px), scale(up, dy * world_per_px)),
        );
    }

    pub fn zoom(&mut self, steps: f32) {
        if !steps.is_finite() {
            return;
        }
        let steps = steps.clamp(-50.0, 50.0);
        self.distance = (self.distance * 0.88f32.powf(steps)).clamp(1e-4, 1e6);
    }

    pub fn key_bits(&self) -> [u32; 6] {
        [
            self.yaw.to_bits(),
            self.pitch.to_bits(),
            self.distance.to_bits(),
            self.target[0].to_bits(),
            self.target[1].to_bits(),
            self.target[2].to_bits(),
        ]
    }
}

/// Reusable scratch buffers for CPU software rendering.
#[derive(Default)]
pub struct RenderBuffers {
    color: Vec<V3>,
    depth: Vec<f32>,
}

/// Render into an RGBA buffer of `w * h` pixels (allocating temporary buffers).
#[cfg(test)]
pub fn render(mesh: Option<&ViewMesh>, cam: &Camera, shading: Shading, w: u32, h: u32) -> Vec<u8> {
    let mut bufs = RenderBuffers::default();
    render_into(&mut bufs, mesh, cam, shading, w, h)
}

pub fn cap_dimensions(w: u32, h: u32, max_dim: u32) -> (u32, u32) {
    let w = w.max(1);
    let h = h.max(1);
    let peak = w.max(h);
    if peak <= max_dim {
        (w, h)
    } else {
        let scale = max_dim as f32 / peak as f32;
        (
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        )
    }
}

/// Render into an RGBA buffer reusing `bufs`.
pub fn render_into(
    bufs: &mut RenderBuffers,
    mesh: Option<&ViewMesh>,
    cam: &Camera,
    shading: Shading,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let (w_u32, h_u32) = cap_dimensions(w, h, MAX_RENDER_DIM);
    let (w, h) = (w_u32 as usize, h_u32 as usize);
    let len = w * h;
    bufs.color.resize(len, [0.0; 3]);
    bufs.depth.resize(len, f32::INFINITY);

    // Background: soft vertical gradient.
    for y in 0..h {
        let t = y as f32 / h as f32;
        let c = [
            0.045 + 0.03 * (1.0 - t),
            0.05 + 0.035 * (1.0 - t),
            0.065 + 0.045 * (1.0 - t),
        ];
        bufs.color[y * w..(y + 1) * w].fill(c);
    }

    if let Some(mesh) = mesh {
        bufs.depth.fill(f32::INFINITY);
        let (eye, right, up, fwd) = cam.basis();
        let f = 1.0 / (FOV_Y * 0.5).tan();
        let aspect = w as f32 / h as f32;
        let near = (cam.distance * 1e-3).max(1e-5);

        let to_view_pt = |p: V3| -> V3 {
            let d = sub(p, eye);
            [dot(d, right), dot(d, up), dot(d, fwd)]
        };
        let project_view = |vp: V3| -> [f32; 3] {
            let z = vp[2].max(near);
            let x = vp[0] * f / (z * aspect);
            let y = vp[1] * f / z;
            [(x * 0.5 + 0.5) * w as f32, (0.5 - y * 0.5) * h as f32, z]
        };

        let view_pos: Vec<V3> = mesh.pos.iter().map(|&p| to_view_pt(p)).collect();

        match shading {
            Shading::Wireframe => {
                draw_grid(mesh, &to_view_pt, &project_view, near, &mut bufs.color, None, w, h);
                for &(a, b) in &mesh.edges {
                    draw_clipped_line(
                        &mut bufs.color,
                        None,
                        w,
                        h,
                        near,
                        view_pos[a],
                        view_pos[b],
                        &project_view,
                        LINE_COLOR,
                        0.85,
                    );
                }
            }
            Shading::Smooth | Shading::Flat => {
                let to_view_n = |n: V3| [dot(n, right), dot(n, up), -dot(n, fwd)];
                let key = norm([-0.45, 0.6, 0.65]);
                let fill = norm([0.6, -0.2, 0.4]);
                let half_key = norm(add(key, [0.0, 0.0, 1.0]));
                let shade = |n: V3, c: V3, emissive: V3, metallic: f32, roughness: f32| -> V3 {
                    // Two-sided lighting so open meshes still read well.
                    let n = if n[2] < 0.0 { scale(n, -1.0) } else { n };
                    let d1 = dot(n, key).max(0.0);
                    let d2 = dot(n, fill).max(0.0);
                    // Fresnel rim around grazing view angles (replaces broken back-pointing vector).
                    let rim = (1.0 - n[2].clamp(0.0, 1.0)).powi(3) * 0.18;
                    let shininess = 8.0 + (1.0 - roughness).powi(2) * 120.0;
                    let spec_pow = dot(n, half_key).max(0.0).powf(shininess);
                    let spec_strength = (0.15 + 0.30 * (1.0 - roughness)) * spec_pow;
                    let spec_tint = lerp3([1.0, 1.0, 1.0], c, metallic);
                    let diff_scale = 1.0 - 0.55 * metallic;
                    let l = (0.18 + 0.72 * d1 + 0.22 * d2) * diff_scale + rim;
                    [
                        c[0] * l + spec_tint[0] * spec_strength + emissive[0],
                        c[1] * l + spec_tint[1] * spec_strength + emissive[1],
                        c[2] * l + spec_tint[2] * spec_strength + emissive[2],
                    ]
                };

                let flat = shading == Shading::Flat;
                let cull = mesh.closed;
                for t in &mesh.tris {
                    let vp = [view_pos[t.v[0]], view_pos[t.v[1]], view_pos[t.v[2]]];
                    let inside0 = vp[0][2] >= near;
                    let inside1 = vp[1][2] >= near;
                    let inside2 = vp[2][2] >= near;
                    if !inside0 && !inside1 && !inside2 {
                        continue;
                    }
                    let cs = if flat {
                        let n = to_view_n(t.flat);
                        let avg = scale(add(add(t.color[0], t.color[1]), t.color[2]), 1.0 / 3.0);
                        let c = shade(n, avg, t.emissive, t.metallic, t.roughness);
                        [c, c, c]
                    } else {
                        [
                            shade(to_view_n(t.smooth[0]), t.color[0], t.emissive, t.metallic, t.roughness),
                            shade(to_view_n(t.smooth[1]), t.color[1], t.emissive, t.metallic, t.roughness),
                            shade(to_view_n(t.smooth[2]), t.color[2], t.emissive, t.metallic, t.roughness),
                        ]
                    };

                    if inside0 && inside1 && inside2 {
                        let sp = [project_view(vp[0]), project_view(vp[1]), project_view(vp[2])];
                        fill_tri(&mut bufs.color, &mut bufs.depth, w, h, sp, cs, cull);
                    } else {
                        clip_and_fill_tri(
                            &mut bufs.color,
                            &mut bufs.depth,
                            w,
                            h,
                            near,
                            vp,
                            cs,
                            &project_view,
                            cull,
                        );
                    }
                }
                // Draw ground grid AFTER solid geometry so depth occlusion works properly.
                draw_grid(
                    mesh,
                    &to_view_pt,
                    &project_view,
                    near,
                    &mut bufs.color,
                    Some(&bufs.depth),
                    w,
                    h,
                );
            }
        }
    }

    let mut out = Vec::with_capacity(len * 4);
    for &c in &bufs.color {
        out.push(linear_to_srgb_u8(c[0]));
        out.push(linear_to_srgb_u8(c[1]));
        out.push(linear_to_srgb_u8(c[2]));
        out.push(255);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn clip_and_fill_tri(
    color: &mut [V3],
    depth: &mut [f32],
    w: usize,
    h: usize,
    near: f32,
    vp: [V3; 3],
    cs: [V3; 3],
    project_view: &dyn Fn(V3) -> [f32; 3],
    cull_backface: bool,
) {
    // Sutherland-Hodgman clip against view-space z >= near.
    let mut poly_v = [V3::default(); 4];
    let mut poly_c = [V3::default(); 4];
    let mut n = 0usize;

    for i in 0..3 {
        let j = (i + 1) % 3;
        let va = vp[i];
        let vb = vp[j];
        let ca = cs[i];
        let cb = cs[j];
        let ina = va[2] >= near;
        let inb = vb[2] >= near;
        if ina {
            poly_v[n] = va;
            poly_c[n] = ca;
            n += 1;
        }
        if ina != inb {
            let denom = vb[2] - va[2];
            if denom.abs() > 1e-12 {
                let t = ((near - va[2]) / denom).clamp(0.0, 1.0);
                poly_v[n] = lerp3(va, vb, t);
                poly_v[n][2] = near;
                poly_c[n] = lerp3(ca, cb, t);
                n += 1;
            }
        }
    }
    if n < 3 {
        return;
    }
    let p0 = project_view(poly_v[0]);
    for i in 1..(n - 1) {
        let sp = [p0, project_view(poly_v[i]), project_view(poly_v[i + 1])];
        let tc = [poly_c[0], poly_c[i], poly_c[i + 1]];
        fill_tri(color, depth, w, h, sp, tc, cull_backface);
    }
}

fn fill_tri(
    color: &mut [V3],
    depth: &mut [f32],
    w: usize,
    h: usize,
    mut p: [[f32; 3]; 3],
    mut c: [V3; 3],
    cull_backface: bool,
) {
    let mut area =
        (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    // Because screen Y increases downward while view-space Y increases upward,
    // front-facing CCW world triangles have negative 2D signed area on screen.
    if cull_backface {
        if area >= -1e-9 {
            return;
        }
    } else if area.abs() < 1e-9 {
        return;
    }
    if area < 0.0 {
        p.swap(1, 2);
        c.swap(1, 2);
        area = -area;
    }

    let minx = p
        .iter()
        .map(|q| q[0])
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let maxx_f = p
        .iter()
        .map(|q| q[0])
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(w as f32 - 1.0);
    let miny = p
        .iter()
        .map(|q| q[1])
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let maxy_f = p
        .iter()
        .map(|q| q[1])
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(h as f32 - 1.0);
    if maxx_f < 0.0 || maxy_f < 0.0 {
        return;
    }
    let (maxx, maxy) = (maxx_f as usize, maxy_f as usize);
    if minx > maxx || miny > maxy {
        return;
    }

    let inv = 1.0 / area;
    // Perspective-correct interpolation: interpolate (1/z) and (color/z), then multiply by z.
    let iz = [1.0 / p[0][2], 1.0 / p[1][2], 1.0 / p[2][2]];
    let c_iz = [scale(c[0], iz[0]), scale(c[1], iz[1]), scale(c[2], iz[2])];
    const EDGE_EPS: f32 = -1e-6;

    for y in miny..=maxy {
        let py = y as f32 + 0.5;
        for x in minx..=maxx {
            let px = x as f32 + 0.5;
            let w0 = ((p[1][0] - px) * (p[2][1] - py) - (p[2][0] - px) * (p[1][1] - py)) * inv;
            let w1 = ((p[2][0] - px) * (p[0][1] - py) - (p[0][0] - px) * (p[2][1] - py)) * inv;
            let w2 = 1.0 - w0 - w1;
            if w0 < EDGE_EPS || w1 < EDGE_EPS || w2 < EDGE_EPS {
                continue;
            }
            let inv_z = w0 * iz[0] + w1 * iz[1] + w2 * iz[2];
            if inv_z <= 0.0 || !inv_z.is_finite() {
                continue;
            }
            let z = 1.0 / inv_z;
            let i = y * w + x;
            if z < depth[i] {
                depth[i] = z;
                color[i] = [
                    (w0 * c_iz[0][0] + w1 * c_iz[1][0] + w2 * c_iz[2][0]) * z,
                    (w0 * c_iz[0][1] + w1 * c_iz[1][1] + w2 * c_iz[2][1]) * z,
                    (w0 * c_iz[0][2] + w1 * c_iz[1][2] + w2 * c_iz[2][2]) * z,
                ];
            }
        }
    }
}

fn clip_2d_liang_barsky(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    max_x: f32,
    max_y: f32,
) -> Option<(f32, f32)> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    let checks = [(-dx, x0), (dx, max_x - x0), (-dy, y0), (dy, max_y - y0)];
    for (p, q) in checks {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

#[allow(clippy::too_many_arguments)]
fn draw_clipped_line(
    color: &mut [V3],
    depth: Option<&[f32]>,
    w: usize,
    h: usize,
    near: f32,
    mut va: V3,
    mut vb: V3,
    project_view: &dyn Fn(V3) -> [f32; 3],
    c: V3,
    alpha: f32,
) {
    if va[2] < near && vb[2] < near {
        return;
    }
    if va[2] < near {
        let denom = vb[2] - va[2];
        if denom.abs() <= 1e-12 {
            return;
        }
        let t = ((near - va[2]) / denom).clamp(0.0, 1.0);
        va = lerp3(va, vb, t);
        va[2] = near;
    } else if vb[2] < near {
        let denom = va[2] - vb[2];
        if denom.abs() <= 1e-12 {
            return;
        }
        let t = ((near - vb[2]) / denom).clamp(0.0, 1.0);
        vb = lerp3(vb, va, t);
        vb[2] = near;
    }

    let pa = project_view(va);
    let pb = project_view(vb);
    if !pa.iter().all(|v| v.is_finite()) || !pb.iter().all(|v| v.is_finite()) {
        return;
    }

    let max_x = w as f32 - 1e-3;
    let max_y = h as f32 - 1e-3;
    let Some((t0, t1)) = clip_2d_liang_barsky(pa[0], pa[1], pb[0], pb[1], max_x, max_y) else {
        return;
    };

    let dx_full = pb[0] - pa[0];
    let dy_full = pb[1] - pa[1];
    let ax = pa[0] + dx_full * t0;
    let ay = pa[1] + dy_full * t0;
    let bx = pa[0] + dx_full * t1;
    let by = pa[1] + dy_full * t1;
    let iza = (1.0 - t0) / pa[2] + t0 / pb[2];
    let izb = (1.0 - t1) / pa[2] + t1 / pb[2];

    let dx = bx - ax;
    let dy = by - ay;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
    let n = steps as usize;
    for s in 0..=n {
        let t = s as f32 / steps;
        let x = (ax + dx * t) as usize;
        let y = (ay + dy * t) as usize;
        if x >= w || y >= h {
            continue;
        }
        let i = y * w + x;
        if let Some(d) = depth {
            let inv_z = (1.0 - t) * iza + t * izb;
            if inv_z <= 0.0 || !inv_z.is_finite() {
                continue;
            }
            let z = 1.0 / inv_z;
            if z > d[i] * 1.0005 {
                continue;
            }
        }
        let o = color[i];
        color[i] = [
            o[0] + (c[0] - o[0]) * alpha,
            o[1] + (c[1] - o[1]) * alpha,
            o[2] + (c[2] - o[2]) * alpha,
        ];
    }
}

fn nice_step(span: f32) -> f32 {
    let raw = (span / 10.0).max(1e-6);
    let mag = 10f32.powf(raw.log10().floor());
    let r = raw / mag;
    let m = if r < 1.5 {
        1.0
    } else if r < 3.5 {
        2.0
    } else if r < 7.5 {
        5.0
    } else {
        10.0
    };
    m * mag
}

fn grid_segments(mesh: &ViewMesh) -> Vec<(V3, V3)> {
    let span = (mesh.max[0] - mesh.min[0])
        .max(mesh.max[1] - mesh.min[1])
        .max(1e-3)
        * 1.6;
    if !span.is_finite() {
        return Vec::new();
    }
    let step = nice_step(span);
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }
    let c = mesh.center();
    let half = ((span / step / 2.0).ceil() as i32).clamp(1, 200);
    let z = mesh.min[2];
    let cx = (c[0] / step).round() * step;
    let cy = (c[1] / step).round() * step;
    let ext = half as f32 * step;
    let mut out = Vec::with_capacity(((half * 2 + 1) * 2) as usize);
    for i in -half..=half {
        let o = i as f32 * step;
        out.push(([cx + o, cy - ext, z], [cx + o, cy + ext, z]));
        out.push(([cx - ext, cy + o, z], [cx + ext, cy + o, z]));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_grid(
    mesh: &ViewMesh,
    to_view_pt: &dyn Fn(V3) -> V3,
    project_view: &dyn Fn(V3) -> [f32; 3],
    near: f32,
    color: &mut [V3],
    depth: Option<&[f32]>,
    w: usize,
    h: usize,
) {
    for (a, b) in grid_segments(mesh) {
        draw_clipped_line(
            color,
            depth,
            w,
            h,
            near,
            to_view_pt(a),
            to_view_pt(b),
            project_view,
            GRID_COLOR,
            1.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_cube() {
        let mut scene = sculta_core::Scene::new();
        sculta_lang::eval_script(&mut scene, sculta_lang::Dialect::Pipe, "a = box(10, 10, 10)")
            .expect("eval");
        let mesh = scene.merged_scene_mesh().expect("mesh");
        let vm = ViewMesh::from_mesh(&mesh).expect("view mesh");
        assert!(vm.triangle_count() >= 12);
        assert!(vm.is_closed());
        let cam = Camera::fit(&vm);
        for s in Shading::ALL {
            let px = render(Some(&vm), &cam, s, 64, 48);
            assert_eq!(px.len(), 64 * 48 * 4);
        }
    }

    #[test]
    fn concave_ngon_cutout_is_not_filled_by_fan() {
        let mut scene = sculta_core::Scene::new();
        // L-shaped concave polygon extruded in Z: vertex 0 is the inner reflex corner or outer corner;
        // fan triangulation from an outer corner fills across the notch, ear-clipping must not.
        let script = r#"
p = extrude2d([(0,0), (10,0), (10,3), (3,3), (3,10), (0,10)], 0, 2)
  | mat("bright", color=(0.95, 0.2, 0.2))
"#;
        sculta_lang::eval_script(&mut scene, sculta_lang::Dialect::Pipe, script).expect("eval");
        let mesh = scene.merged_scene_mesh().expect("mesh");
        let vm = ViewMesh::from_mesh(&mesh).expect("view mesh");
        // Look straight down from +Z at the center of the empty cutout quadrant (7, 7, 1).
        let cam = Camera {
            yaw: -90f32.to_radians(),
            pitch: 1.54,
            distance: 20.0,
            target: [7.0, 7.0, 1.0],
        };
        let px = render(Some(&vm), &cam, Shading::Flat, 64, 64);
        let center = (32 * 64 + 32) * 4;
        // Center pixel at (7, 7) must be background/grid, NOT bright red (R >> G, B).
        let (r, g, b) = (px[center], px[center + 1], px[center + 2]);
        assert!(
            r < 120 && (r as i32 - b as i32).abs() < 40,
            "concave cutout was erroneously filled: rgb=({r}, {g}, {b})"
        );
    }

    #[test]
    fn near_plane_clipping_keeps_straddling_faces_visible() {
        let mut scene = sculta_core::Scene::new();
        sculta_lang::eval_script(
            &mut scene,
            sculta_lang::Dialect::Pipe,
            "b = box(20, 4, 10) | mat(\"red\", color=(0.9, 0.2, 0.2))",
        )
        .expect("eval");
        let mesh = scene.merged_scene_mesh().expect("mesh");
        let vm = ViewMesh::from_mesh(&mesh).expect("view mesh");
        // yaw = -120° => fwd = (0.5, 0.866, 0). With eye at (-2, -5, 0) and distance = 3000 (near = 3.0),
        // the front -Y face (y = -2) has left vertices at z_view = -1.4 < near and right vertices at z_view = 8.6 > near,
        // while passing directly through screen center (vx = 0) at z_view = 3.46 > near.
        let yaw = -120f32.to_radians();
        let eye = [-2.0f32, -5.0, 0.0];
        let fwd = [-yaw.cos(), -yaw.sin(), 0.0];
        let dist = 3000.0;
        let cam_straddle = Camera {
            yaw,
            pitch: 0.0,
            distance: dist,
            target: [
                eye[0] + fwd[0] * dist,
                eye[1] + fwd[1] * dist,
                eye[2] + fwd[2] * dist,
            ],
        };
        let px = render(Some(&vm), &cam_straddle, Shading::Flat, 64, 64);
        let center = (32 * 64 + 32) * 4;
        assert!(
            px[center] > px[center + 2].saturating_add(40),
            "near-plane straddling face not rendered at center: {:?}",
            &px[center..center + 4]
        );
    }

    #[test]
    fn nan_vertex_does_not_corrupt_framebuffer() {
        let clean = sculta_core::primitives::make_box(4.0, 4.0, 4.0, 1);
        let mut with_nan = clean.clone();
        with_nan
            .verts
            .push(sculta_core::math::Vec3::new(f64::NAN, 0.0, 0.0));
        let bad_v = with_nan.verts.len() - 1;
        with_nan.add_face(vec![0, 1, bad_v], 1, None);

        let vm_clean = ViewMesh::from_mesh(&clean).expect("clean box");
        let vm_nan = ViewMesh::from_mesh(&with_nan).expect("valid box remains drawable");
        let cam = Camera::fit(&vm_clean);
        for s in Shading::ALL {
            let px_clean = render(Some(&vm_clean), &cam, s, 64, 48);
            let px_nan = render(Some(&vm_nan), &cam, s, 64, 48);
            assert_eq!(px_nan, px_clean, "NaN face altered output for {s:?}");
        }
    }

    #[test]
    fn closed_cube_backface_culling_renders_center_pixel() {
        let mut scene = sculta_core::Scene::new();
        sculta_lang::eval_script(
            &mut scene,
            sculta_lang::Dialect::Pipe,
            "b = box(4, 4, 4) | mat(\"blue\", color=(0.2, 0.5, 0.9))",
        )
        .expect("eval");
        let mesh = scene.merged_scene_mesh().expect("mesh");
        let vm = ViewMesh::from_mesh(&mesh).expect("vm");
        assert!(vm.is_closed());
        let cam = Camera::fit(&vm);
        for s in [Shading::Smooth, Shading::Flat] {
            let px = render(Some(&vm), &cam, s, 64, 64);
            let center = (32 * 64 + 32) * 4;
            assert!(
                px[center + 2] > px[center] + 30,
                "center pixel not shaded blue in {s:?}: {:?}",
                &px[center..center + 4]
            );
        }
    }

    #[test]
    fn camera_zoom_stays_bounded_and_finite() {
        let mut cam = Camera {
            yaw: 0.0,
            pitch: 0.4,
            distance: 10.0,
            target: [0.0; 3],
        };
        cam.zoom(1000.0);
        assert!(cam.distance.is_finite() && (1e-4..=1e6).contains(&cam.distance));
        cam.zoom(-1000.0);
        assert!(cam.distance.is_finite() && (1e-4..=1e6).contains(&cam.distance));
        let before = cam.distance;
        cam.zoom(f32::NAN);
        assert_eq!(cam.distance, before);
    }
}
