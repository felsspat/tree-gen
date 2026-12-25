shader_type spatial;
// DEFINES
render_mode specular_disabled, skip_vertex_transform;
// Trees far away: one quad per tree turned to the camera, on which
// the fragment shader draws the crown: a lumpy round or (CONE) pointed outline, lit as a ball or
// a cone by the sun through its normals, clumps of leaves lighter and darker, darker below and
// inside. Two triangles instead of a 20-face crown, and from above it is round, not a pointed
// cone seen from its tip.
// Instance as the other levels: the transform scales the tree (crown radius sideways, height
// upwards), COLOR is the crown's colour. UV: the quad's corner (−1..1). BOTTOM: where the crown
// begins (share of the height).

// How far the crown's outline reaches beyond its radius at most (lumps).
const float REACH = 1.22;

// As in `tree.gdshader`: this level begins at `reach.z` and ends at `reach.w`.
uniform vec4 reach = vec4(90.0, 300.0, 1000.0, 5000.0);
uniform float metres = 1.0;
uniform vec4 haze = vec4(0.0);
// What lies between trees and eye, worked out by the game: a picture as large as the screen,
// colour times cover and cover, and how much of it counts (0: none).
uniform sampler2D cover : hint_default_transparent, filter_linear, repeat_disable;
uniform float covered = 0.0;

varying vec2 quad;
varying float seed;
// How much the camera looks down on the tree (0 level, 1 straight down).
varying float down;
varying float far_off;

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
		mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	// Where the far level takes over, a little different for every tree.
	float ends = reach.z * (0.9 + 0.2 * INSTANCE_CUSTOM.y);
	far_off = distance(foot, MAIN_CAM_INV_VIEW_MATRIX[3].xyz) * metres;
	// Some shrink away early, all are gone at the end.
	float size = far_off < ends ? 0.0 : 1.0 - smoothstep(0.6 + 0.3 * INSTANCE_CUSTOM.y, 1.0, far_off / reach.w);
	float r = size * length(MODEL_MATRIX[0].xyz);
	float h = size * length(MODEL_MATRIX[1].xyz);
	vec3 up = normalize(MODEL_MATRIX[1].xyz);
	vec3 centre = foot + up * h * (BOTTOM + 1.0) * 0.5;
	float half_h = h * (1.0 - BOTTOM) * 0.5;
	vec3 to_cam = normalize(CAMERA_POSITION_WORLD - centre);
	down = clamp(abs(dot(to_cam, up)), 0.0, 1.0);
	// The crown's outline seen from the camera: its height shrinks to its radius from above.
	float hy = sqrt(half_h * half_h * (1.0 - down * down) + r * r * down * down);
	vec3 c = (VIEW_MATRIX * vec4(centre, 1.0)).xyz;
	// Upright on the screen; drawn a little in front of its middle, so the hills and houses
	// round it cut the crown as a ball, not as a plane through its middle.
	vec3 toward = normalize(-c);
	VERTEX = c + toward * r * 0.5 + vec3(UV.x * r * REACH, UV.y * hy * REACH, 0.0);
	NORMAL = vec3(0.0, 0.0, 1.0);
	quad = UV * REACH;
	seed = INSTANCE_CUSTOM.y;
}

void fragment() {
	vec2 p = quad;
	float ang = atan(p.y, p.x);
	// Lumps along the outline: a few big and some small, different per tree.
	float lumps = 0.6 * noise(vec2(ang * 1.6 + seed * 40.0, seed * 7.0))
			+ 0.4 * noise(vec2(ang * 7.0 + seed * 13.0, seed * 3.0));
	float edge = 0.84 + 0.36 * lumps;
	float d = length(p);
	vec3 n;
#ifdef CONE
	// From the side a cone (narrow at the top), from above round.
	float y = clamp(p.y, -1.0, 1.0);
	float width = mix(0.08 + 0.92 * (1.0 - y) * 0.5, 1.0, down);
	float side = abs(p.x) / max(width, 1e-3);
	float in_cone = mix(max(side, abs(p.y)), d, down);
	float shape = in_cone / edge;
	float zc = sqrt(max(1.0 - side * side, 0.0));
	n = mix(normalize(vec3(sign(p.x) * side, 0.45, zc + 0.05)),
			normalize(vec3(p, sqrt(max(1.0 - d * d, 0.0)))), down);
#else
	float shape = d / edge;
	n = normalize(vec3(p, sqrt(max(1.0 - min(d * d, 1.0), 0.0)) + 0.05));
#endif
	// Clumps of leaves: lighter and darker, the normal bent a little with them.
	vec2 q = p * 3.2 + seed * 17.0;
	float clumps = 0.65 * noise(q) + 0.35 * noise(q * 2.7);
	vec2 bump = vec2(noise(q + 5.1), noise(q + 9.7)) - 0.5;
	n = normalize(n + vec3(bump * 0.7, 0.0));
	float w = fwidth(shape);
	ALPHA = clamp((1.0 - shape) / max(w, 1e-4) + 0.5, 0.0, 1.0);
	ALPHA_SCISSOR_THRESHOLD = 0.5;
	// No alpha to coverage: with it Godot leaves the crowns out of the depth the haze reads.
	NORMAL = n;
	// Darker below and inside, as the full trees (`tree.gdshader`).
	float below = mix(0.6, 1.15, clamp(p.y * 0.5 + 0.5, 0.0, 1.0));
	float inside = mix(0.75, 1.0, smoothstep(0.2, 0.9, d));
	vec3 col = COLOR.rgb * below * mix(inside, 1.0, down) * mix(0.4, 1.55, clumps);
	// As dark as the twigs of the middle level, with the shade between them.
	col *= vec3(0.67, 0.68, 0.79);
	col *= mix(vec3(1.0), vec3(1.08, 1.04, 0.85), smoothstep(0.55, 0.8, clumps));
	float clear = exp(-haze.w * far_off);
	ALBEDO = col * clear;
	BACKLIGHT = col * 0.35 * clear;
	EMISSION = haze.rgb * (1.0 - clear);
	if (covered > 0.0) {
		vec4 before = textureLod(cover, SCREEN_UV, 0.0) * covered;
		ALBEDO *= 1.0 - before.a;
		BACKLIGHT *= 1.0 - before.a;
		EMISSION = EMISSION * (1.0 - before.a) + before.rgb;
	}
	ROUGHNESS = 0.95;
}
