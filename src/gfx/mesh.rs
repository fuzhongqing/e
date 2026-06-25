//! GPU-resident indexed triangle meshes.
//!
//! A `Mesh` is a cheap-to-clone `Arc` handle around vertex + index buffers
//! living on the GPU. Primitive builders are CPU-side helpers that allocate
//! and upload in one step.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use super::color::Color;
use super::gpu::Gpu;
use crate::math::Vec3;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl Vertex {
    pub fn new(position: Vec3, normal: Vec3, color: Color) -> Self {
        Self {
            position: [position.x, position.y, position.z],
            normal: [normal.x, normal.y, normal.z],
            color: [
                color.r() as f32 / 255.0,
                color.g() as f32 / 255.0,
                color.b() as f32 / 255.0,
            ],
        }
    }

    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: std::mem::size_of::<[f32; 6]>() as wgpu::BufferAddress,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x3,
            },
        ],
    };
}

struct MeshInner {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
}

#[derive(Clone)]
pub struct Mesh {
    inner: Arc<MeshInner>,
}

impl Mesh {
    pub fn new(gpu: &Gpu, vertices: &[Vertex], indices: &[u32]) -> Self {
        debug_assert!(indices.len().is_multiple_of(3), "indices must be a multiple of 3");
        let vertex_buffer = gpu.device().create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("e:mesh:vertex"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = gpu.device().create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("e:mesh:index"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            inner: Arc::new(MeshInner {
                vertex_buffer,
                index_buffer,
                index_count: indices.len() as u32,
            }),
        }
    }

    pub(crate) fn vertex_buffer(&self) -> &wgpu::Buffer { &self.inner.vertex_buffer }
    pub(crate) fn index_buffer(&self) -> &wgpu::Buffer { &self.inner.index_buffer }
    pub(crate) fn index_count(&self) -> u32 { self.inner.index_count }

    // ─── Primitives ────────────────────────────────────────────────────────

    /// Unit cube centered at the origin. Each face has its own solid color and
    /// outward-facing normals so it renders correctly with directional lighting.
    pub fn cube(gpu: &Gpu) -> Self {
        let h = 0.5;
        let red = Color::rgb(220, 60, 60);
        let green = Color::rgb(60, 200, 90);
        let blue = Color::rgb(70, 130, 230);
        let yellow = Color::rgb(230, 200, 60);
        let purple = Color::rgb(180, 80, 200);
        let cyan = Color::rgb(60, 200, 200);

        let p = |x, y, z| Vec3::new(x, y, z);
        let face = |a, b, c, d, n: Vec3, col: Color| {
            [
                Vertex::new(a, n, col),
                Vertex::new(b, n, col),
                Vertex::new(c, n, col),
                Vertex::new(d, n, col),
            ]
        };

        let mut vertices = Vec::with_capacity(24);
        // +X
        vertices.extend(face(
            p(h, -h, -h), p(h,  h, -h), p(h,  h,  h), p(h, -h,  h),
            Vec3::new(1.0, 0.0, 0.0), red,
        ));
        // -X
        vertices.extend(face(
            p(-h, -h,  h), p(-h,  h,  h), p(-h,  h, -h), p(-h, -h, -h),
            Vec3::new(-1.0, 0.0, 0.0), green,
        ));
        // +Y
        vertices.extend(face(
            p(-h,  h, -h), p(-h,  h,  h), p( h,  h,  h), p( h,  h, -h),
            Vec3::new(0.0, 1.0, 0.0), blue,
        ));
        // -Y
        vertices.extend(face(
            p(-h, -h,  h), p(-h, -h, -h), p( h, -h, -h), p( h, -h,  h),
            Vec3::new(0.0, -1.0, 0.0), yellow,
        ));
        // +Z
        vertices.extend(face(
            p(-h, -h,  h), p( h, -h,  h), p( h,  h,  h), p(-h,  h,  h),
            Vec3::new(0.0, 0.0, 1.0), purple,
        ));
        // -Z
        vertices.extend(face(
            p( h, -h, -h), p(-h, -h, -h), p(-h,  h, -h), p( h,  h, -h),
            Vec3::new(0.0, 0.0, -1.0), cyan,
        ));

        let mut indices = Vec::with_capacity(36);
        for face_idx in 0..6_u32 {
            let base = face_idx * 4;
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Self::new(gpu, &vertices, &indices)
    }

    /// Flat plane on Y=0, sized `size × size`, split into `cells × cells` quads
    /// alternating between two colors. Normals point +Y.
    pub fn checker_plane(gpu: &Gpu, size: f32, cells: u32, light: Color, dark: Color) -> Self {
        assert!(cells > 0, "plane must have at least one cell");
        let cell = size / cells as f32;
        let origin = -size * 0.5;
        let up = Vec3::new(0.0, 1.0, 0.0);

        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for cz in 0..cells {
            for cx in 0..cells {
                let color = if (cx + cz) % 2 == 0 { light } else { dark };
                let x0 = origin + cx as f32 * cell;
                let z0 = origin + cz as f32 * cell;
                let x1 = x0 + cell;
                let z1 = z0 + cell;
                let base = vertices.len() as u32;
                vertices.push(Vertex::new(Vec3::new(x0, 0.0, z0), up, color));
                vertices.push(Vertex::new(Vec3::new(x1, 0.0, z0), up, color));
                vertices.push(Vertex::new(Vec3::new(x1, 0.0, z1), up, color));
                vertices.push(Vertex::new(Vec3::new(x0, 0.0, z1), up, color));
                // CCW when viewed from +Y
                indices.extend_from_slice(&[base, base + 3, base + 2, base, base + 2, base + 1]);
            }
        }
        Self::new(gpu, &vertices, &indices)
    }

    /// Square-base pyramid with apex at +Y. Each side has its own flat normal.
    pub fn pyramid(gpu: &Gpu, base: f32, height: f32, color: Color) -> Self {
        let h = base * 0.5;
        let apex = Vec3::new(0.0, height, 0.0);
        let bl = Vec3::new(-h, 0.0, -h);
        let br = Vec3::new( h, 0.0, -h);
        let fr = Vec3::new( h, 0.0,  h);
        let fl = Vec3::new(-h, 0.0,  h);

        // Each side: 3 vertices with the face normal.
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut push_tri = |a: Vec3, b: Vec3, c: Vec3, color: Color| {
            let n = (b - a).cross(c - a).normalized();
            let base = vertices.len() as u32;
            vertices.push(Vertex::new(a, n, color));
            vertices.push(Vertex::new(b, n, color));
            vertices.push(Vertex::new(c, n, color));
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        };

        push_tri(apex, fl, fr, color); // front
        push_tri(apex, fr, br, color); // right
        push_tri(apex, br, bl, color); // back
        push_tri(apex, bl, fl, color); // left

        // base, normal -Y, CCW when viewed from below
        let down = Vec3::new(0.0, -1.0, 0.0);
        let base_color = color;
        let base_v = vertices.len() as u32;
        vertices.push(Vertex::new(bl, down, base_color));
        vertices.push(Vertex::new(br, down, base_color));
        vertices.push(Vertex::new(fr, down, base_color));
        vertices.push(Vertex::new(fl, down, base_color));
        indices.extend_from_slice(&[base_v, base_v + 1, base_v + 2, base_v, base_v + 2, base_v + 3]);

        Self::new(gpu, &vertices, &indices)
    }

    /// UV sphere centered at the origin. `segments` = longitudinal divisions
    /// (around the equator), `rings` = latitudinal divisions (pole to pole).
    /// `segments >= 3`, `rings >= 2`.
    pub fn sphere(gpu: &Gpu, radius: f32, segments: u32, rings: u32, color: Color) -> Self {
        let (vertices, indices) = build_sphere(radius, segments, rings, color);
        Self::new(gpu, &vertices, &indices)
    }

    /// Capsule along the Y axis: a cylinder of `length` capped by hemispheres
    /// of `radius` on both ends. Total height = `length + 2 * radius`.
    /// `rings` is the number of latitudinal divisions **per hemisphere**.
    pub fn capsule(
        gpu: &Gpu,
        radius: f32,
        length: f32,
        segments: u32,
        rings: u32,
        color: Color,
    ) -> Self {
        let (vertices, indices) = build_capsule(radius, length, segments, rings, color);
        Self::new(gpu, &vertices, &indices)
    }

    /// Cylinder along the Y axis with flat top and bottom caps. Total height = `height`.
    pub fn cylinder(gpu: &Gpu, radius: f32, height: f32, segments: u32, color: Color) -> Self {
        let (vertices, indices) = build_cylinder(radius, height, segments, color);
        Self::new(gpu, &vertices, &indices)
    }

    /// Hexagonal prism sitting on Y=0 with its top at Y=`height`. `size` is the
    /// distance from center to a vertex. `orientation` controls whether the
    /// top of the hex (looking down +Y) is a pointy vertex or a flat edge.
    pub fn hex(
        gpu: &Gpu,
        size: f32,
        height: f32,
        orientation: crate::hex::HexOrientation,
        color: Color,
    ) -> Self {
        let (vertices, indices) = build_hex(size, height, orientation, color);
        Self::new(gpu, &vertices, &indices)
    }
}

// ─── Pure geometry generators (no GPU required, unit-testable) ──────────────

fn build_sphere(radius: f32, segments: u32, rings: u32, color: Color) -> (Vec<Vertex>, Vec<u32>) {
    assert!(segments >= 3, "sphere needs at least 3 segments");
    assert!(rings >= 2, "sphere needs at least 2 rings");
    use std::f32::consts::PI;

    let mut vertices = Vec::with_capacity(((rings + 1) * segments) as usize);
    for i in 0..=rings {
        let phi = (i as f32) * PI / (rings as f32); // 0 (top) to PI (bottom)
        let y = phi.cos() * radius;
        let r = phi.sin() * radius;
        for j in 0..segments {
            let theta = (j as f32) * 2.0 * PI / (segments as f32);
            let pos = Vec3::new(r * theta.cos(), y, r * theta.sin());
            // For poles `pos` is zero-length; fall back to Y so we always emit a unit normal.
            let normal = if pos.length_squared() > f32::EPSILON {
                pos / radius
            } else if i == 0 {
                Vec3::Y
            } else {
                Vec3::new(0.0, -1.0, 0.0)
            };
            vertices.push(Vertex::new(pos, normal, color));
        }
    }

    let mut indices = Vec::with_capacity((rings * segments * 6) as usize);
    for i in 0..rings {
        for j in 0..segments {
            let next_j = (j + 1) % segments;
            let curr = i * segments + j;
            let next = i * segments + next_j;
            let below = (i + 1) * segments + j;
            let next_below = (i + 1) * segments + next_j;
            indices.extend_from_slice(&[curr, next_below, below, curr, next, next_below]);
        }
    }
    (vertices, indices)
}

fn build_capsule(
    radius: f32,
    length: f32,
    segments: u32,
    rings: u32,
    color: Color,
) -> (Vec<Vertex>, Vec<u32>) {
    assert!(segments >= 3, "capsule needs at least 3 segments");
    assert!(rings >= 2, "capsule needs at least 2 rings per hemisphere");
    use std::f32::consts::PI;

    let half_len = length * 0.5;
    // Top hemisphere uses ring indices 0..=rings (rings+1 latitudes).
    // Bottom hemisphere uses ring indices rings+1..=2*rings+1 (another rings+1 latitudes).
    // The top equator (i = rings) and bottom equator (i = rings+1) sit at y=±half_len —
    // the cylinder section is the connection between those two rings.
    let total_rings = 2 * rings + 1;

    let mut vertices = Vec::with_capacity(((total_rings + 1) * segments) as usize);
    for i in 0..=total_rings {
        let (phi, y_offset) = if i <= rings {
            // top hemisphere: phi in [0, π/2]
            let phi = (i as f32) * (PI * 0.5) / (rings as f32);
            (phi, half_len)
        } else {
            // bottom hemisphere: phi in [π/2, π]
            let bot_i = i - (rings + 1);
            let phi = PI * 0.5 + (bot_i as f32) * (PI * 0.5) / (rings as f32);
            (phi, -half_len)
        };
        let y = phi.cos() * radius + y_offset;
        let r = phi.sin() * radius;
        let center = Vec3::new(0.0, y_offset, 0.0);
        for j in 0..segments {
            let theta = (j as f32) * 2.0 * PI / (segments as f32);
            let pos = Vec3::new(r * theta.cos(), y, r * theta.sin());
            let to_surface = pos - center;
            let normal = if to_surface.length_squared() > f32::EPSILON {
                to_surface / radius
            } else if i == 0 {
                Vec3::Y
            } else {
                Vec3::new(0.0, -1.0, 0.0)
            };
            vertices.push(Vertex::new(pos, normal, color));
        }
    }

    let mut indices = Vec::with_capacity((total_rings * segments * 6) as usize);
    for i in 0..total_rings {
        for j in 0..segments {
            let next_j = (j + 1) % segments;
            let curr = i * segments + j;
            let next = i * segments + next_j;
            let below = (i + 1) * segments + j;
            let next_below = (i + 1) * segments + next_j;
            indices.extend_from_slice(&[curr, next_below, below, curr, next, next_below]);
        }
    }
    (vertices, indices)
}

fn build_cylinder(
    radius: f32,
    height: f32,
    segments: u32,
    color: Color,
) -> (Vec<Vertex>, Vec<u32>) {
    assert!(segments >= 3, "cylinder needs at least 3 segments");
    use std::f32::consts::PI;

    let half_h = height * 0.5;
    let up = Vec3::Y;
    let down = -Vec3::Y;

    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Side surface — duplicated rings (top + bottom) with horizontal normals so
    // the seam between body and caps shows a hard lighting edge, not a smear.
    let side_top = vertices.len() as u32;
    for j in 0..segments {
        let theta = (j as f32) * 2.0 * PI / (segments as f32);
        let normal = Vec3::new(theta.cos(), 0.0, theta.sin());
        vertices.push(Vertex::new(
            Vec3::new(radius * theta.cos(), half_h, radius * theta.sin()),
            normal,
            color,
        ));
    }
    let side_bot = vertices.len() as u32;
    for j in 0..segments {
        let theta = (j as f32) * 2.0 * PI / (segments as f32);
        let normal = Vec3::new(theta.cos(), 0.0, theta.sin());
        vertices.push(Vertex::new(
            Vec3::new(radius * theta.cos(), -half_h, radius * theta.sin()),
            normal,
            color,
        ));
    }
    for j in 0..segments {
        let next_j = (j + 1) % segments;
        let t0 = side_top + j;
        let t1 = side_top + next_j;
        let b0 = side_bot + j;
        let b1 = side_bot + next_j;
        indices.extend_from_slice(&[t0, b1, b0, t0, t1, b1]);
    }

    // Top cap: triangle fan around a center vertex. Normals point +Y so it's lit flat.
    let top_center = vertices.len() as u32;
    vertices.push(Vertex::new(Vec3::new(0.0, half_h, 0.0), up, color));
    let top_ring = vertices.len() as u32;
    for j in 0..segments {
        let theta = (j as f32) * 2.0 * PI / (segments as f32);
        vertices.push(Vertex::new(
            Vec3::new(radius * theta.cos(), half_h, radius * theta.sin()),
            up,
            color,
        ));
    }
    for j in 0..segments {
        let next_j = (j + 1) % segments;
        // CCW when viewed from +Y → outward (+Y) face.
        indices.extend_from_slice(&[top_center, top_ring + next_j, top_ring + j]);
    }

    // Bottom cap, mirrored.
    let bot_center = vertices.len() as u32;
    vertices.push(Vertex::new(Vec3::new(0.0, -half_h, 0.0), down, color));
    let bot_ring = vertices.len() as u32;
    for j in 0..segments {
        let theta = (j as f32) * 2.0 * PI / (segments as f32);
        vertices.push(Vertex::new(
            Vec3::new(radius * theta.cos(), -half_h, radius * theta.sin()),
            down,
            color,
        ));
    }
    for j in 0..segments {
        let next_j = (j + 1) % segments;
        indices.extend_from_slice(&[bot_center, bot_ring + j, bot_ring + next_j]);
    }

    (vertices, indices)
}

fn build_hex(
    size: f32,
    height: f32,
    orientation: crate::hex::HexOrientation,
    color: Color,
) -> (Vec<Vertex>, Vec<u32>) {
    use std::f32::consts::PI;
    use crate::hex::HexOrientation;

    let angle_offset = match orientation {
        HexOrientation::PointyTop => PI / 6.0,
        HexOrientation::FlatTop => 0.0,
    };
    let corner = |i: u32, y: f32| -> Vec3 {
        let angle = angle_offset + (i as f32) * PI / 3.0;
        Vec3::new(size * angle.cos(), y, size * angle.sin())
    };

    let up = Vec3::new(0.0, 1.0, 0.0);
    let down = Vec3::new(0.0, -1.0, 0.0);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Top cap (triangle fan around center, +Y normal).
    let top_center = vertices.len() as u32;
    vertices.push(Vertex::new(Vec3::new(0.0, height, 0.0), up, color));
    let top_ring = vertices.len() as u32;
    for i in 0..6 {
        vertices.push(Vertex::new(corner(i, height), up, color));
    }
    for i in 0..6 {
        let next_i = (i + 1) % 6;
        // CCW from above: center → next → current.
        indices.extend_from_slice(&[top_center, top_ring + next_i, top_ring + i]);
    }

    // Bottom cap (-Y normal, opposite winding).
    let bot_center = vertices.len() as u32;
    vertices.push(Vertex::new(Vec3::new(0.0, 0.0, 0.0), down, color));
    let bot_ring = vertices.len() as u32;
    for i in 0..6 {
        vertices.push(Vertex::new(corner(i, 0.0), down, color));
    }
    for i in 0..6 {
        let next_i = (i + 1) % 6;
        indices.extend_from_slice(&[bot_center, bot_ring + i, bot_ring + next_i]);
    }

    // Six side faces, each with its own outward (horizontal) normal so the
    // hex shows clean lighting facets like a stone pillar.
    for i in 0..6 {
        let next_i = (i + 1) % 6;
        let t0 = corner(i, height);
        let t1 = corner(next_i, height);
        let b0 = corner(i, 0.0);
        let b1 = corner(next_i, 0.0);
        // Outward normal = direction from origin to face midpoint, projected to XZ.
        let mid_x = (t0.x + t1.x) * 0.5;
        let mid_z = (t0.z + t1.z) * 0.5;
        let len = (mid_x * mid_x + mid_z * mid_z).sqrt().max(1e-6);
        let normal = Vec3::new(mid_x / len, 0.0, mid_z / len);

        let base = vertices.len() as u32;
        vertices.push(Vertex::new(t0, normal, color)); // base + 0
        vertices.push(Vertex::new(t1, normal, color)); // base + 1
        vertices.push(Vertex::new(b1, normal, color)); // base + 2
        vertices.push(Vertex::new(b0, normal, color)); // base + 3
        // Outward CCW winding: [t0,b1,b0] and [t0,t1,b1].
        indices.extend_from_slice(&[
            base, base + 2, base + 3,
            base, base + 1, base + 2,
        ]);
    }

    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex_normal(v: &Vertex) -> Vec3 {
        Vec3::new(v.normal[0], v.normal[1], v.normal[2])
    }

    #[test]
    fn sphere_geometry_counts() {
        let (verts, idx) = build_sphere(1.0, 8, 4, Color::WHITE);
        // (rings + 1) latitudes × segments longitudes
        assert_eq!(verts.len(), 5 * 8);
        // rings × segments quads × 6 indices each
        assert_eq!(idx.len(), 4 * 8 * 6);
    }

    #[test]
    fn sphere_normals_are_unit_length() {
        let (verts, _) = build_sphere(2.5, 12, 8, Color::WHITE);
        for v in &verts {
            let n = vertex_normal(v);
            assert!(
                (n.length() - 1.0).abs() < 1e-4,
                "non-unit normal: {} (length {})",
                format_args!("({}, {}, {})", n.x, n.y, n.z),
                n.length()
            );
        }
    }

    #[test]
    fn capsule_geometry_counts() {
        let (verts, idx) = build_capsule(1.0, 2.0, 6, 3, Color::WHITE);
        let total_rings = 2 * 3 + 1; // 7
        assert_eq!(verts.len(), ((total_rings + 1) * 6) as usize);
        assert_eq!(idx.len(), (total_rings * 6 * 6) as usize);
    }

    #[test]
    fn capsule_total_height_matches_formula() {
        let (verts, _) = build_capsule(1.0, 2.0, 6, 3, Color::WHITE);
        let max_y = verts.iter().map(|v| v.position[1]).fold(f32::NEG_INFINITY, f32::max);
        let min_y = verts.iter().map(|v| v.position[1]).fold(f32::INFINITY, f32::min);
        // Total height = length + 2*radius = 2 + 2*1 = 4
        assert!((max_y - 2.0).abs() < 1e-5);
        assert!((min_y - -2.0).abs() < 1e-5);
    }

    #[test]
    fn cylinder_geometry_counts() {
        let (verts, idx) = build_cylinder(1.0, 2.0, 8, Color::WHITE);
        // Side: 2 rings × 8 verts. Each cap: 1 center + 8 ring = 9. Total: 16 + 9 + 9 = 34.
        assert_eq!(verts.len(), 34);
        // Side: 8 quads × 6 = 48. Each cap: 8 triangles × 3 = 24. Total: 48 + 24 + 24 = 96.
        assert_eq!(idx.len(), 96);
    }

    #[test]
    fn cylinder_side_normals_are_horizontal() {
        let (verts, _) = build_cylinder(1.5, 3.0, 12, Color::WHITE);
        // First 2 * segments vertices are the side. Their normals must be horizontal (y == 0).
        for v in &verts[..24] {
            assert!(v.normal[1].abs() < 1e-5, "side normal not horizontal: {:?}", v.normal);
        }
    }

    #[test]
    fn hex_geometry_counts() {
        use crate::hex::HexOrientation;
        let (verts, idx) = build_hex(1.0, 0.5, HexOrientation::PointyTop, Color::WHITE);
        // 1 top center + 6 top corners + 1 bot center + 6 bot corners + 6 sides × 4 = 38.
        assert_eq!(verts.len(), 38);
        // 6 top tris × 3 + 6 bot tris × 3 + 6 sides × 2 tris × 3 = 18 + 18 + 36 = 72.
        assert_eq!(idx.len(), 72);
    }

    #[test]
    fn hex_side_normals_are_horizontal() {
        use crate::hex::HexOrientation;
        let (verts, _) = build_hex(1.0, 0.5, HexOrientation::FlatTop, Color::WHITE);
        // Top cap = 7 verts, bottom cap = 7 verts, side verts start at index 14.
        for v in &verts[14..] {
            assert!(v.normal[1].abs() < 1e-5, "side normal not horizontal: {:?}", v.normal);
        }
    }
}
