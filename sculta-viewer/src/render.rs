//! Small CPU rasterizer for previewing Sculta meshes.
//!
//! Keeps the app light: no GPU pipeline of our own, works with every iced
//! backend (wgpu or the tiny-skia software fallback).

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

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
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
/// corner normals and a colour per corner.
struct Tri {
    v: [usize; 3],
    flat: V3,
    smooth: [V3; 3],
    color: [V3; 3],
}

/// Mesh data prepared once per Run, reused for every frame.
pub struct ViewMesh {
    pos: Vec<V3>,
    tris: Vec<Tri>,
    edges: Vec<(usize, usize)>,
    pub min: V3,
    pub max: V3,
}

const DEFAULT_COLOR: V3 = [0.72, 0.76, 0.82];
const SMOOTH_ANGLE_DEG: f32 = 50.0;

fn srgb_to_linear(c: f32) -> f32 {
    c.clamp(0.0, 1.0).powf(2.2)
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
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &pos {
            if !p.iter().all(|c| c.is_finite()) {
                continue;
            }
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        if !min[0].is_finite() {
            return None;
        }

        // Face normals (Newell's method handles n-gons) and area weights.
        let mut face_n: Vec<V3> = Vec::with_capacity(mesh.faces.len());
        for f in &mesh.faces {
            let mut n = [0.0f32; 3];
            let k = f.verts.len();
            for i in 0..k {
                let a = pos.get(f.verts[i]).copied().unwrap_or_default();
                let b = pos.get(f.verts[(i + 1) % k]).copied().unwrap_or_default();
                n[0] += (a[1] - b[1]) * (a[2] + b[2]);
                n[1] += (a[2] - b[2]) * (a[0] + b[0]);
                n[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            face_n.push(n); // un-normalised: length = 2 * area
        }

        // Vertex -> adjacent faces.
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); pos.len()];
        for (fi, f) in mesh.faces.iter().enumerate() {
            for &v in &f.verts {
                if let Some(a) = adj.get_mut(v) {
                    a.push(fi as u32);
                }
            }
        }

        let cos_lim = SMOOTH_ANGLE_DEG.to_radians().cos();
        let mut tris = Vec::new();
        let mut edges = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for (fi, f) in mesh.faces.iter().enumerate() {
            let k = f.verts.len();
            if k < 3 || f.verts.iter().any(|&v| v >= pos.len()) {
                continue;
            }
            let fn_unit = norm(face_n[fi]);
            let base = mesh
                .materials
                .get(f.mat_id as usize)
                .map(|m| [m.color[0], m.color[1], m.color[2]])
                .unwrap_or(DEFAULT_COLOR);

            // Corner normals with an auto-smooth angle so hard CAD edges stay crisp.
            let corner: Vec<V3> = f
                .verts
                .iter()
                .map(|&v| {
                    let mut acc = [0.0f32; 3];
                    for &g in &adj[v] {
                        let gn = face_n[g as usize];
                        if dot(norm(gn), fn_unit) >= cos_lim {
                            acc = add(acc, gn);
                        }
                    }
                    norm(acc)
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

            for i in 1..k - 1 {
                tris.push(Tri {
                    v: [f.verts[0], f.verts[i], f.verts[i + 1]],
                    flat: fn_unit,
                    smooth: [corner[0], corner[i], corner[i + 1]],
                    color: [col[0], col[i], col[i + 1]],
                });
            }
            for i in 0..k {
                let a = f.verts[i];
                let b = f.verts[(i + 1) % k];
                let key = (a.min(b), a.max(b));
                if seen.insert(key) {
                    edges.push(key);
                }
            }
        }

        Some(Self {
            pos,
            tris,
            edges,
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
            distance: mesh.radius() * 3.2,
            target: mesh.center(),
        }
    }

    fn basis(&self) -> (V3, V3, V3, V3) {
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
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.55, 1.55);
    }

    pub fn pan(&mut self, dx: f32, dy: f32, view_h: f32) {
        let (_, right, up, _) = self.basis();
        let world_per_px = 2.0 * self.distance * (FOV_Y * 0.5).tan() / view_h.max(1.0);
        self.target = add(
            self.target,
            add(scale(right, -dx * world_per_px), scale(up, dy * world_per_px)),
        );
    }

    pub fn zoom(&mut self, steps: f32) {
        self.distance = (self.distance * 0.88f32.powf(steps)).max(1e-4);
    }
}

const FOV_Y: f32 = 0.6; // radians, ~34 degrees

/// Render into an RGBA buffer of `w * h` pixels.
pub fn render(mesh: Option<&ViewMesh>, cam: &Camera, shading: Shading, w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let mut color = vec![[0.0f32; 3]; w * h];
    // Background: soft vertical gradient.
    for y in 0..h {
        let t = y as f32 / h as f32;
        let c = [
            0.045 + 0.03 * (1.0 - t),
            0.05 + 0.035 * (1.0 - t),
            0.065 + 0.045 * (1.0 - t),
        ];
        color[y * w..(y + 1) * w].fill(c);
    }

    if let Some(mesh) = mesh {
        let mut depth = vec![f32::INFINITY; w * h];
        let (eye, right, up, fwd) = cam.basis();
        let f = 1.0 / (FOV_Y * 0.5).tan();
        let aspect = w as f32 / h as f32;
        let near = cam.distance * 1e-3;

        let project = |p: V3| -> Option<[f32; 3]> {
            let d = sub(p, eye);
            let z = dot(d, fwd);
            if z < near {
                return None;
            }
            let x = dot(d, right) * f / (z * aspect);
            let y = dot(d, up) * f / z;
            Some([
                (x * 0.5 + 0.5) * w as f32,
                (0.5 - y * 0.5) * h as f32,
                z,
            ])
        };

        let screen: Vec<Option<[f32; 3]>> = mesh.pos.iter().map(|&p| project(p)).collect();

        // Ground grid under the model.
        draw_grid(mesh, &project, &mut color, &mut depth, w, h);

        match shading {
            Shading::Wireframe => {
                let line = [0.55, 0.78, 1.0];
                for &(a, b) in &mesh.edges {
                    if let (Some(pa), Some(pb)) = (screen[a], screen[b]) {
                        draw_line(&mut color, None, w, h, pa, pb, line, 0.85);
                    }
                }
            }
            Shading::Smooth | Shading::Flat => {
                let to_view = |n: V3| [dot(n, right), dot(n, up), -dot(n, fwd)];
                let key = norm([-0.45, 0.6, 0.65]);
                let fill = norm([0.6, -0.2, 0.4]);
                let rim = norm([0.0, 0.3, -1.0]);
                let shade = |n: V3, c: V3| -> V3 {
                    // Two-sided lighting so open meshes still read well.
                    let n = if n[2] < 0.0 { scale(n, -1.0) } else { n };
                    let d1 = dot(n, key).max(0.0);
                    let d2 = dot(n, fill).max(0.0);
                    let d3 = dot(n, rim).max(0.0);
                    let h = norm(add(key, [0.0, 0.0, 1.0]));
                    let spec = dot(n, h).max(0.0).powf(40.0) * 0.25;
                    let l = 0.18 + 0.72 * d1 + 0.22 * d2 + 0.12 * d3;
                    [c[0] * l + spec, c[1] * l + spec, c[2] * l + spec]
                };
                let flat = shading == Shading::Flat;
                for t in &mesh.tris {
                    let (Some(p0), Some(p1), Some(p2)) =
                        (screen[t.v[0]], screen[t.v[1]], screen[t.v[2]])
                    else {
                        continue;
                    };
                    let cs = if flat {
                        let n = to_view(t.flat);
                        let avg = scale(add(add(t.color[0], t.color[1]), t.color[2]), 1.0 / 3.0);
                        let c = shade(n, avg);
                        [c, c, c]
                    } else {
                        [
                            shade(to_view(t.smooth[0]), t.color[0]),
                            shade(to_view(t.smooth[1]), t.color[1]),
                            shade(to_view(t.smooth[2]), t.color[2]),
                        ]
                    };
                    fill_tri(&mut color, &mut depth, w, h, [p0, p1, p2], cs);
                }
            }
        }
    }

    // Linear -> sRGB, pack.
    let mut out = Vec::with_capacity(w * h * 4);
    for c in color {
        for ch in c {
            let v = ch.clamp(0.0, 1.0).powf(1.0 / 2.2);
            out.push((v * 255.0 + 0.5) as u8);
        }
        out.push(255);
    }
    out
}

fn fill_tri(
    color: &mut [V3],
    depth: &mut [f32],
    w: usize,
    h: usize,
    p: [[f32; 3]; 3],
    c: [V3; 3],
) {
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if area.abs() < 1e-9 {
        return;
    }
    let minx = p.iter().map(|q| q[0]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
    let maxx = p.iter().map(|q| q[0]).fold(f32::NEG_INFINITY, f32::max).ceil().min(w as f32 - 1.0);
    let miny = p.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
    let maxy = p.iter().map(|q| q[1]).fold(f32::NEG_INFINITY, f32::max).ceil().min(h as f32 - 1.0);
    if maxx < 0.0 || maxy < 0.0 {
        return;
    }
    let (maxx, maxy) = (maxx as usize, maxy as usize);
    let inv = 1.0 / area;
    // Interpolate 1/z for correct depth ordering under perspective.
    let iz = [1.0 / p[0][2], 1.0 / p[1][2], 1.0 / p[2][2]];
    for y in miny..=maxy {
        let py = y as f32 + 0.5;
        for x in minx..=maxx {
            let px = x as f32 + 0.5;
            let w0 = ((p[1][0] - px) * (p[2][1] - py) - (p[2][0] - px) * (p[1][1] - py)) * inv;
            let w1 = ((p[2][0] - px) * (p[0][1] - py) - (p[0][0] - px) * (p[2][1] - py)) * inv;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let z = 1.0 / (w0 * iz[0] + w1 * iz[1] + w2 * iz[2]);
            let i = y * w + x;
            if z < depth[i] {
                depth[i] = z;
                color[i] = [
                    w0 * c[0][0] + w1 * c[1][0] + w2 * c[2][0],
                    w0 * c[0][1] + w1 * c[1][1] + w2 * c[2][1],
                    w0 * c[0][2] + w1 * c[1][2] + w2 * c[2][2],
                ];
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    color: &mut [V3],
    depth: Option<&[f32]>,
    w: usize,
    h: usize,
    a: [f32; 3],
    b: [f32; 3],
    c: V3,
    alpha: f32,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
    if steps > 20000.0 {
        return;
    }
    let n = steps as usize;
    for s in 0..=n {
        let t = s as f32 / steps;
        let x = a[0] + dx * t;
        let y = a[1] + dy * t;
        if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
            continue;
        }
        let i = y as usize * w + x as usize;
        if let Some(d) = depth {
            let z = 1.0 / ((1.0 - t) / a[2] + t / b[2]);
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
    let raw = span / 10.0;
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

fn draw_grid(
    mesh: &ViewMesh,
    project: &dyn Fn(V3) -> Option<[f32; 3]>,
    color: &mut [V3],
    depth: &mut [f32],
    w: usize,
    h: usize,
) {
    let span = (mesh.max[0] - mesh.min[0]).max(mesh.max[1] - mesh.min[1]).max(1e-3) * 1.6;
    let step = nice_step(span);
    let c = mesh.center();
    let half = (span / step / 2.0).ceil() as i32;
    let z = mesh.min[2];
    let cx = (c[0] / step).round() * step;
    let cy = (c[1] / step).round() * step;
    let ext = half as f32 * step;
    let line = [0.16, 0.18, 0.22];
    for i in -half..=half {
        let o = i as f32 * step;
        let segs = [
            ([cx + o, cy - ext, z], [cx + o, cy + ext, z]),
            ([cx - ext, cy + o, z], [cx + ext, cy + o, z]),
        ];
        for (a, b) in segs {
            if let (Some(pa), Some(pb)) = (project(a), project(b)) {
                draw_line(color, Some(depth), w, h, pa, pb, line, 1.0);
            }
        }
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
        let cam = Camera::fit(&vm);
        for s in Shading::ALL {
            let px = render(Some(&vm), &cam, s, 64, 48);
            assert_eq!(px.len(), 64 * 48 * 4);
        }
    }
}
