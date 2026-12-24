struct Uniforms {
    camera: mat4x4f,
    light_camera: mat4x4f,
    key_and_texel: vec4f,
    inverse_camera: mat4x4f,
    eye_and_focal: vec4f,
}
@group(0) @binding(0) var<uniform> scene: Uniforms;
@group(0) @binding(1) var shadows: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var camera_depth: texture_depth_2d;

struct Input {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) albedo: f32,
    @location(3) origin_sin: vec4f,
    @location(4) scale_cos: vec4f,
    @location(5) tint: vec3f,
    @location(6) rotation_xyzw: vec4f,
}
struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) albedo: f32,
    @location(3) @interpolate(flat) tint: vec3f,
}

fn rotate_y(v: vec3f, s: f32, c: f32) -> vec3f {
    return vec3f(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

// The same local-to-world orientation is used by light, depth and colour passes.
fn orient(v: Input, local: vec3f) -> vec3f {
    let p = rotate_y(local, v.origin_sin.w, v.scale_cos.w);
    let q = v.rotation_xyzw;
    let t = 2.0 * cross(q.xyz, p);
    return p + q.w * t + cross(q.xyz, t);
}

fn position(v: Input) -> vec3f {
    return orient(v, v.position * v.scale_cos.xyz) + v.origin_sin.xyz;
}

@vertex
fn shadow_vertex(v: Input) -> @builtin(position) vec4f {
    return scene.light_camera * vec4f(position(v), 1.0);
}

@vertex
fn depth_vertex(v: Input) -> @builtin(position) vec4f {
    return scene.camera * vec4f(position(v), 1.0);
}

@vertex
fn clay_vertex(v: Input) -> Surface {
    var out: Surface;
    out.world = position(v);
    out.clip = scene.camera * vec4f(out.world, 1.0);
    out.normal = normalize(orient(v, v.normal / v.scale_cos.xyz));
    out.albedo = v.albedo;
    out.tint = v.tint;
    return out;
}

// Offset the receiver along its normal to avoid shadow acne. NDC is Y-up,
// while the shadow texture, like the exported PNG, is addressed from the top.
fn light_visibility(world: vec3f, normal: vec3f) -> f32 {
    let bias = scene.key_and_texel.w * 0.72;
    let clip = scene.light_camera * vec4f(world + normal * bias, 1.0);
    let uv = clip.xy * vec2f(0.5, -0.5) + vec2f(0.5);
    let step = 1.0 / f32(textureDimensions(shadows).x);
    var total = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2f(f32(x), f32(y)) * step;
            total += textureSampleCompareLevel(shadows, shadow_sampler, uv + offset, clip.z);
        }
    }
    return total / 9.0;
}

// Screen-space ambient occlusion at a fixed metric radius. Reconstruct each
// neighbour in world space so parallel surfaces and distant walls stay clean.
// A deterministic spiral avoids frame-to-frame variation or a noise texture.
fn contact_occlusion(v: Surface, n: vec3f) -> f32 {
    let size = vec2i(textureDimensions(camera_depth));
    let radius = 0.30;
    let extent = clamp(radius * scene.eye_and_focal.w * v.clip.w, 2.0, 96.0);
    var direction = vec2f(1.0, 0.0);
    let rotation = mat2x2f(vec2f(-0.737369, 0.675490), vec2f(-0.675490, -0.737369));
    var occlusion = 0.0;
    for (var i = 0; i < 40; i++) {
        direction = rotation * direction;
        let t = (f32(i) + 0.5) / 40.0;
        let pixel = vec2i(floor(v.clip.xy + direction * (1.0 + t * t * extent)));
        if (any(pixel < vec2i(0)) || any(pixel >= size)) { continue; }
        let z = textureLoad(camera_depth, pixel, 0);
        if (z == 1.0) { continue; }
        let ndc = ((vec2f(pixel) + 0.5) / vec2f(size) - 0.5) * vec2f(2.0, -2.0);
        let neighbour = scene.inverse_camera * vec4f(ndc, z, 1.0);
        let delta = neighbour.xyz / neighbour.w - v.world;
        let distance = max(0.0001, length(delta));
        let horizon = max(dot(delta, n) / distance - 0.055, 0.0);
        occlusion += horizon * (1.0 - smoothstep(0.0, radius, distance));
    }
    return clamp(occlusion / 40.0, 0.0, 0.4);
}

@fragment
fn clay_fragment(v: Surface) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let view = normalize(scene.eye_and_focal.xyz - v.world);
    let key = max(0.0, dot(n, scene.key_and_texel.xyz));
    let occlusion = contact_occlusion(v, n);
    let ambient = (0.33 + 0.115 * n.y) * (1.0 - occlusion * 1.85);
    let rim = 0.065 * pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 3.0);
    let value = v.albedo * (ambient + 0.77 * key * light_visibility(v.world, n)) + rim;
    return vec4f(v.tint * (value * (1.0 - 0.74 * occlusion)), 1.0);
}

// Solid per-actor colours with soft diffuse modelling. Ground contact comes
// from the actual column and set geometry, without animated sole decals.
@fragment
fn director_fragment(v: Surface) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let key = dot(n, scene.key_and_texel.xyz);
    let shadow = light_visibility(v.world, n);
    let ambient = 0.71 + 0.09 * n.y + 0.16 * key;
    let direct = 0.21 * max(key, 0.0) * shadow;
    let contact = 1.0 - 1.3 * contact_occlusion(v, n);
    return vec4f(v.tint * v.albedo * (ambient + direct) * contact, 1.0);
}

// Unlit silhouettes and softly modelled volumes share the same depth-tested
// vertex path. No sampled textures, contact shading, specular highlights or
// projected shadows enter these frames. All tones are linear, encoded to sRGB.
@fragment
fn reference_fragment(v: Surface) -> @location(0) vec4f {
    let n = normalize(v.normal);
    let diffuse = 0.84 + 0.34 * dot(n, scene.key_and_texel.xyz);
    // Separate successive wall planes, especially the view through an opening.
    // No screen-space cutoffs or changing light on the moving subjects.
    let distance = 1.0 / max(0.00001, v.clip.w * scene.eye_and_focal.w);
    let wall = 0.42 + 0.39 * smoothstep(0.85, 2.05, distance);
    let prop = mix(-v.albedo, 0.63, smoothstep(2.1, 3.6, distance));
    let surface = select(v.albedo, select(prop, wall, v.albedo < -0.9), v.albedo < 0.0);
    let value = surface * mix(1.0, diffuse, scene.key_and_texel.w);
    return vec4f(vec3f(value), 1.0);
}
