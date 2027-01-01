precision highp float;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec2 size;
varying vec2 v_coords;

uniform vec3 color;
uniform float thickness;
uniform vec4 radius;
uniform float scale;
uniform float base;
uniform float fade_below;
// one column for each light
uniform mat4 lights; // where it hits the outline, how far it reaches, brightness
uniform mat4 light_colors; // and the strength of the reflection
uniform mat4 light_lamps; // where it is, its range, falloff
uniform mat4 light_reflections; // color, how far it reaches
uniform vec4 light_softness; // no column, just one number for each
uniform vec4 light_streaks; // how far it is in its round, or -1 for none
uniform vec4 light_hues; // how far the rainbow has moved, which is drawn for a color of -1

float rounding_alpha(vec2 coords, vec2 size, vec4 radius) {
    vec2 center;
    float r;

    if (coords.x < radius.x && coords.y < radius.x) {
        r = radius.x;
        center = vec2(r, r);
    } else if (size.x - radius.y < coords.x && coords.y < radius.y) {
        r = radius.y;
        center = vec2(size.x - r, r);
    } else if (size.x - radius.z < coords.x && size.y - radius.z < coords.y) {
        r = radius.z;
        center = vec2(size.x - r, size.y - r);
    } else if (coords.x < radius.w && size.y - radius.w < coords.y) {
        r = radius.w;
        center = vec2(r, size.y - r);
    } else {
        return 1.0;
    }

    float dist = distance(coords, center);
    float half_px = 0.5 / scale;
    return 1.0 - smoothstep(r - half_px, r + half_px, dist);
}

float glow(vec2 coords, vec2 middle, float reach, float softness) {
    return 1.0 - smoothstep(mix(0.98, 0.1, softness), 1.0, distance(coords, middle) / reach);
}

// The inverse-square law for a lamp that hangs in front of the screen
float arrives(vec2 coords, vec4 lamp) {
    vec2 away = (coords - lamp.xy) / lamp.z;
    return pow(1.0 + dot(away, away), -lamp.w);
}

// The way around the outline to this point, clockwise from the upper left corner
float along(vec2 coords) {
    // a round corner is stretched to a sharp one, so there is no jump in it
    float r = max(max(radius.x, radius.y), max(radius.z, radius.w));
    vec2 inner = clamp(coords, min(vec2(r), size / 2.0), max(size - vec2(r), size / 2.0));
    vec2 away = coords - inner;
    vec2 at = inner + away * r / max(max(abs(away.x), abs(away.y)), 0.001);
    bool upper_right = at.x * size.y > at.y * size.x;
    return upper_right ? at.x + at.y : 2.0 * (size.x + size.y) - at.x - at.y;
}

vec3 rainbow(float hue) {
    return clamp(abs(fract(hue + vec3(0.0, 2.0, 1.0) / 3.0) * 6.0 - 3.0) - 1.0, 0.0, 1.0);
}

// Bright where the outline faces a light, with a fainter reflection opposite.
// Where lights meet it gets brighter, and their colors mix.
vec4 glint(vec2 coords) {
    vec3 colors = vec3(0.0);
    float sum = 0.0;
    float dark = 1.0;
    float way = along(coords);
    float half_way = size.x + size.y;
    for (int i = 0; i < 4; i++) {
        vec4 light = lights[i];
        vec4 color = light_colors[i];
        vec4 back = light_reflections[i];
        if (light.w > 0.0) {
            float facing = glow(coords, light.xy, light.z, light_softness[i]);
            float opposite = color.w * glow(coords, size - light.xy, back.w, light_softness[i]);
            if (light_streaks[i] >= 0.0 || color.r < 0.0) {
                float from_light = abs(way - along(light.xy));
                from_light = min(from_light, 2.0 * half_way - from_light);
                if (light_streaks[i] >= 0.0) {
                    // on both sides from the light to the opposite end, and then a break
                    float width = light.z * 0.5;
                    float middle = mix(-width, half_way + width, light_streaks[i] / 0.7);
                    float streak = 1.0 - smoothstep(0.0, width, abs(from_light - middle));
                    facing = max(facing, streak);
                    color.rgb = mix(color.rgb, vec3(1.0), 0.5 * streak);
                }
                vec3 hues = rainbow(from_light / light.z - light_hues[i]);
                if (color.r < 0.0)
                    color.rgb = hues;
                if (back.r < 0.0)
                    back.rgb = hues;
            }
            float shine = light.w * arrives(coords, light_lamps[i]) * max(facing, opposite);
            if (shine > 0.0)
                colors += shine * (color.rgb * facing + back.rgb * opposite) / (facing + opposite);
            sum += shine;
            dark *= 1.0 - shine;
        }
    }
    return sum > 0.0 ? vec4(colors / sum, 1.0 - dark) : vec4(0.0);
}

void main() {
    vec2 location = v_coords * size;

    float outer_alpha = rounding_alpha(v_coords * size, size, radius);
    float inner_alpha = 1.0;

    if (thickness > 0.0) {
        location -= vec2(thickness);
        vec2 inner_size = size - vec2(thickness * 2.0);
        if (0.0 <= location.x && location.x <= inner_size.x
                && 0.0 <= location.y && location.y <= inner_size.y)
        {
            vec4 inner_radius = radius - vec4(thickness);
            inner_alpha = 1.0 - rounding_alpha(location, inner_size, inner_radius);
        }
    }

    // colors are premultiplied
    vec4 line_color = vec4(color, alpha) * base;
    float line_alpha = outer_alpha * inner_alpha;
    line_alpha *= 1.0 - smoothstep(1.0 - fade_below, 1.4 - fade_below, v_coords.y);
    if (thickness > 0.0 && line_alpha > 0.0) {
        vec4 shine = glint(v_coords * size);
        line_color = mix(line_color, vec4(shine.rgb, 1.0) * alpha, shine.a);
    }
    vec4 mix_color = line_color * line_alpha;

    #if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        mix_color = vec4(0.0, 0.3, 0.0, 0.2) + mix_color * 0.8;
    #endif

    gl_FragColor = mix_color;
}
