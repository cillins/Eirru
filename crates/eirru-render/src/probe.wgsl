// Top row RGB, bottom row CMY. The non-aligned width also exercises row padding.
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corners = array(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3));
    return vec4f(corners[i], 0, 1);
}

@fragment
fn fragment(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let primary = array(vec3f(1, 0, 0), vec3f(0, 1, 0), vec3f(0, 0, 1))[u32(p.x)];
    return vec4f(select(primary, vec3f(1) - primary, p.y > 1.0), 1);
}
