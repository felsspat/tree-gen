shader_type spatial;
// DEFINES
render_mode specular_disabled, cull_disabled;
// Trees: instances of a tree per kind. COLOR: the crown's colour (linear, per
// instance). INSTANCE_CUSTOM: the trunk's radius per crown radius, a number by chance. UV.x: −1 on the trunk,
// −2 on branches, else how far out in the crown (0 middle, 1 outside); UV.y: height within the
// crown (0 at its bottom). UV2: place in the twigs' picture, on wood the share round the stem.
// CUSTOM0: the point a vertex belongs to and the tree's height in crown radii as made, plus RANK for
// every level it goes before the last. LEVEL (`grown.rs`): 0 closest (every twig, up to `reach.x`),
// 1 near (a third of them, larger, up to `reach.y`), 2 middle (half of those, larger again, up to
// `reach.z`).
// No level is swapped at once: by the distance where the next one takes over, a level has turned
// into it (twigs shrunk away or grown by GROW).

// How far the levels reach, metres; metres per unit of the picture.
uniform vec4 reach = vec4(90.0, 300.0, 1000.0, 5000.0);
uniform float metres = 1.0;
// Air between the tree and the eye: its light, and how much it swallows per metre.
uniform vec4 haze = vec4(0.0);
// What lies between trees and eye, worked out by the game: a picture as large as the screen,
// colour times cover and cover, and how much of it counts (0: none).
uniform sampler2D cover : hint_default_transparent, filter_linear, repeat_disable;
uniform float covered = 0.0;
// How hard the wind blows (0 still .. 1 storm), set from the weather.
uniform float wind = 0.3;
uniform sampler2D leaves : hint_default_white, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D bark : source_color, hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;
varying vec2 wood;

// Place for clumps of leaves: in the tree itself, so that nothing swims when the picture's origin moves.
varying vec3 within;
varying float far_off;

float hash(vec3 p) {
	p = fract(p * 0.3183099 + 0.1);
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

float noise(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x),
			mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
			mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x),
			mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	vec3 foot = MODEL_MATRIX[3].xyz;
	// From the picture's camera, also while the shadows are drawn.
	float away = distance(foot, MAIN_CAM_INV_VIEW_MATRIX[3].xyz) * metres;
	far_off = away;
	float chance = INSTANCE_CUSTOM.y;
	bool gone = false;
#if LEVEL == 0
	gone = away >= reach.x;
	float turned = smoothstep(reach.x * 0.55, reach.x * 0.98, away);
#elif LEVEL == 1
	gone = away < reach.x || away >= reach.y;
	float turned = smoothstep(reach.y * 0.55, reach.y * 0.98, away);
#else
	// Where the far level takes over, a little different for every tree.
	float ends = reach.z * (0.9 + 0.2 * chance);
	gone = away < reach.y || away >= ends;
	float turned = 0.0;
#endif
	if (gone) {
		VERTEX = vec3(0.0);
	} else {
		float early = floor(CUSTOM0.w / RANK);
		// The first to go from this level are those that are in no later one.
		bool goes = early > 1.5 - float(LEVEL);
		vec3 off = VERTEX - CUSTOM0.xyz;
		float slim = length(MODEL_MATRIX[1].xyz) / length(MODEL_MATRIX[0].xyz)
				/ (CUSTOM0.w - early * RANK);
		if (UV.x < -0.5) {
			off *= INSTANCE_CUSTOM.x * BARK_SCALE * (goes ? 1.0 - turned : 1.0);
			// The bark's picture is about a metre wide.
			float girth = 6.28 * INSTANCE_CUSTOM.x * length(MODEL_MATRIX[0].xyz) * metres;
			wood = vec2(UV2.x * (UV.x < -1.5 ? 1.0 : floor(girth + 1.0)),
					VERTEX.y * length(MODEL_MATRIX[1].xyz) * metres);
		} else {
			// Slimmer or wider trees than the one made: the twigs keep their shape, a little
			// larger where there is more crown to cover.
			float more = clamp(sqrt(slim), 0.8, 1.5);
			off *= vec3(more, more / slim, more) * (goes ? 1.0 - turned : mix(1.0, GROW, turned));
		}
#if LEVEL == 0
		if (IN_SHADOW_PASS) {
			// Only this level casts shadows: they thin out before the next one takes over.
			off *= 1.0 - smoothstep(reach.x * 0.6, reach.x * 0.97, away);
		}
#endif
		VERTEX = CUSTOM0.xyz + off;
		// The instance stretches the tree (crown radius sideways, height upwards); Godot turns
		// normals by the plain matrix, so divide by the stretch twice to get the true normals.
		float sx = length(MODEL_MATRIX[0].xyz) * metres;
		float sy = length(MODEL_MATRIX[1].xyz) * metres;
		NORMAL = normalize(NORMAL / vec3(sx * sx, sy * sy, sx * sx));
		// Sway: the crown (and branches) bend with the wind in slow gusts; leaves flutter. The trunk stands still.
		if (UV.x > -0.5 || UV.x < -1.5) {
			float t = TIME;
			float phase = chance * 6.28;
			float gust = 0.6 + 0.4 * sin(t * 0.37 + phase * 0.3);
			float bend = clamp(UV.y + 0.3, 0.0, 1.3);
			float amp = wind * gust * (0.04 + 0.012 * sy) * bend;
			vec3 w = vec3(sin(t * 1.3 + phase) + 0.35 * sin(t * 2.9 + phase * 1.7),
					0.0, 0.6 * sin(t * 1.1 + phase * 1.3)) * amp;
			if (UV.x > -0.5) {
				float h = hash(VERTEX * 7.0);
				w += vec3(sin(t * 7.0 + h * 40.0), sin(t * 9.0 + h * 30.0), cos(t * 8.0 + h * 20.0))
						* (0.025 + 0.04 * wind) * wind;
			}
			VERTEX += w / vec3(sx, sy, sx);
		}
	}
	within = VERTEX * vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[0].xyz)) * metres
			+ INSTANCE_CUSTOM.y * 80.0;
}

void fragment() {
	float a = 1.0;
	// Cards are seen from both sides but lit as the crown they belong to.
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
	vec3 tint = vec3(1.0);
	if (UV.x > -0.5) {
		vec4 t = texture(leaves, UV2);
		// Mipmaps average the leaves' edges away; give coverage back the farther they are.
		// Worked out by hand: browsers (WebGL 2) know no textureQueryLod.
		vec2 texel = UV2 * vec2(textureSize(leaves, 0));
		vec2 across = dFdx(texel);
		vec2 down = dFdy(texel);
		float lod = 0.5 * log2(max(max(dot(across, across), dot(down, down)), 1e-6));
		a = t.a * (1.0 + 0.25 * max(lod - 1.0, 0.0));
		// A card seen from its edge would be a streak: it thins out before.
		vec3 flat_n = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
		a *= smoothstep(0.08, 0.42, abs(dot(flat_n, VIEW)));
		// The photograph as a factor on the tree's colour, in linear light.
		tint = pow(t.rgb * 2.0, vec3(2.0));
	}
	ALPHA = a;
	ALPHA_SCISSOR_THRESHOLD = 0.5;
#if LEVEL < 2
	// Not far away: with alpha to coverage Godot leaves the crowns out of the depth the haze reads.
	ALPHA_ANTIALIASING_EDGE = 0.25;
	ALPHA_TEXTURE_COORDINATE = UV2 * 1024.0;
#endif
	if (UV.x < -0.5) {
		ALBEDO = texture(bark, wood).rgb * 0.55;
	} else {
		// Darker inside and below, where less light gets into the crown; clumps of leaves
		// (noise about half a metre and two metres across) lighter and darker.
		float inside = mix(0.72, 1.0, smoothstep(0.35, 1.0, UV.x));
		float below = mix(0.78, 1.12, clamp(UV.y, 0.0, 1.0));
		float clumps = 0.65 * noise(within * 1.8) + 0.35 * noise(within * 0.5);
		// Single leaves carry the light; the clumps' noise matters less.
		clumps = mix(clumps, 0.5, 0.5);
		vec3 c = COLOR.rgb * inside * below * mix(0.72, 1.2, clumps);
		c *= tint;
		// Sunlit clumps a little more yellow.
		c *= mix(vec3(1.0), vec3(1.08, 1.04, 0.85), smoothstep(0.55, 0.8, clumps));
		ALBEDO = c;
		// Light through the leaves is brighter and yellower than light thrown back by them.
		BACKLIGHT = c * vec3(0.95, 0.80, 0.30);
	}
	float clear = exp(-haze.w * far_off);
	ALBEDO *= clear;
	BACKLIGHT *= clear;
	EMISSION = haze.rgb * (1.0 - clear);
	if (covered > 0.0) {
		vec4 before = textureLod(cover, SCREEN_UV, 0.0) * covered;
		ALBEDO *= 1.0 - before.a;
		BACKLIGHT *= 1.0 - before.a;
		EMISSION = EMISSION * (1.0 - before.a) + before.rgb;
	}
	ROUGHNESS = 0.95;
}
