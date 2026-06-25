// e — basic forward-shaded vertex/fragment pipeline.
//
// Group 0 → per-frame uniforms (camera + lighting).
// Group 1 → per-draw uniform (model matrix + tint), indexed by dynamic offset.

struct CameraUniform {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: CameraUniform;

// Up to MAX_LIGHTS directional lights, plus scene-wide ambient.
const MAX_LIGHTS: u32 = 4u;

struct DirLight {
    direction: vec4<f32>, // .xyz = unit direction, .w = intensity
    color: vec4<f32>,     // .rgb = light color, .a unused
}

struct LightUniform {
    ambient: vec4<f32>,                  // .x = ambient strength 0..1
    count: vec4<u32>,                    // .x = active light count, [0, MAX_LIGHTS]
    lights: array<DirLight, 4>,          // MAX_LIGHTS
}
@group(0) @binding(1) var<uniform> light: LightUniform;

struct DrawUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    tint: vec4<f32>,                     // material color, multiplied with vertex color
}
@group(1) @binding(0) var<uniform> draw: DrawUniform;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
}

struct VsOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec3<f32>,
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let world_position = draw.model * vec4<f32>(in.position, 1.0);
    let world_normal = (draw.normal_matrix * vec4<f32>(in.normal, 0.0)).xyz;
    var out: VsOut;
    out.clip_position = camera.view_proj * world_position;
    out.world_normal = world_normal;
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let ambient = light.ambient.x;
    let count = min(light.count.x, MAX_LIGHTS);

    // Sum diffuse contribution from each active light.
    var diffuse: vec3<f32> = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < count; i = i + 1u) {
        let L = light.lights[i];
        let dir = normalize(L.direction.xyz);
        let intensity = L.direction.w;
        let lambert = max(dot(n, -dir), 0.0) * intensity;
        diffuse = diffuse + lambert * L.color.rgb;
    }

    let surface = in.color * draw.tint.rgb;
    let lit = surface * (vec3<f32>(ambient) + diffuse);
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
