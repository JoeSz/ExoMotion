// "Improve the picture", for the graphics card (mpv calls that a user shader). The steps and their numbers are those of ExoImageViewer, src/edit/enhance.rs: white
// balance, haze, light, local contrast, color, a little sharpening; all of it measured in the picture itself. What is another thing in a film:
// every picture is measured anew, on the card, and every measure is a smooth one (no "the 200 lightest points"), so that nothing flickers while little changes.
// @NAMES@ become numbers in src/improve.rs, and the part COMMON goes before each pass.

//#COMMON
#define HAZE @HAZE@
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
float most(vec3 c) { return max(c.r, max(c.g, c.b)); }
float least(vec3 c) { return min(c.r, min(c.g, c.b)); }
float strong(vec3 c) { return most(c) > 0.0 ? (most(c) - least(c)) / most(c) : 0.0; }
vec3 balanced(vec3 c, vec3 gains) { return min(c * (1.0 + (gains - 1.0) * (1.0 - smoothstep(0.8, 1.0, most(c)))), 1.0); }
vec3 cleared(vec3 c, float clear, vec3 air) { return clamp((c - air) / clamp(clear, 0.35, 1.0) + air, 0.0, 1.0); }

//#PASS SMALL HOOKED 256 W
// A small copy: everything is measured on it.
vec4 hook() {
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 8; y++) {
        for (int x = 0; x < 8; x++) { sum += HOOKED_tex(HOOKED_pos + (vec2(float(x), float(y)) - 3.5) / 8.0 * vec2(1.0 / 256.0, HOOKED_size.x / HOOKED_size.y / 256.0)).rgb; }
    }
    sum = clamp(sum / 64.0, 0.0, 1.0);
    return vec4(sum, luma(sum));
}

//#PASS TINY SMALL 48 27
vec4 hook() {
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 6; y++) {
        for (int x = 0; x < 6; x++) { sum += SMALL_tex(SMALL_pos + (vec2(float(x), float(y)) - 2.5) / 6.0 / vec2(48.0, 27.0)).rgb; }
    }
    return vec4(sum / 36.0, 1.0);
}

//#PASS GAINS TINY 1 1
// Is there a cast of color? Only what is nearly grey tells it.
vec4 hook() {
    vec3 sum = vec3(0.0);
    float greys = 0.0, all = 0.0001;
    for (int y = 0; y < 27; y++) {
        for (int x = 0; x < 48; x++) {
            vec3 c = TINY_tex((vec2(float(x), float(y)) + 0.5) / vec2(48.0, 27.0)).rgb;
            float counts = smoothstep(0.05, 0.11, most(c)) * (1.0 - smoothstep(0.94, 0.99, most(c)));
            float grey = counts * (1.0 - smoothstep(0.17, 0.27, strong(c)));
            sum += c * grey;
            greys += grey;
            all += counts;
        }
    }
    float sure = smoothstep(0.04, 0.25, greys / all) * @WHITE_BALANCE@;
    vec3 gains = clamp(1.0 + (dot(sum, vec3(1.0 / 3.0)) / max(sum, 0.0001) - 1.0) * sure, 0.9, 1.1);
    return vec4(greys > 0.001 ? gains / luma(gains) : vec3(1.0), 1.0);
}

//#PASS HAZY TINY,GAINS 48 27
// How light the darkest thing around is. (Not one light thing in front of something dark.)
vec4 hook() {
    vec3 gains = GAINS_tex(vec2(0.5)).rgb, c = balanced(TINY_tex(TINY_pos).rgb, gains);
    float dark = 1.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) { dark = min(dark, least(balanced(TINY_texOff(vec2(float(x), float(y))).rgb, gains))); }
    }
    return vec4(c, dark);
}

//#PASS AIR HAZY 1 1
// The color of the air: that of the haziest places. (Compared with the haziest one: otherwise the numbers become too small for the card.)
vec4 hook() {
    float top = 0.0, whole = 0.0;
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 27; y++) {
        for (int x = 0; x < 48; x++) { top = max(top, HAZY_tex((vec2(float(x), float(y)) + 0.5) / vec2(48.0, 27.0)).a); }
    }
    for (int y = 0; y < 27; y++) {
        for (int x = 0; x < 48; x++) {
            vec4 one = HAZY_tex((vec2(float(x), float(y)) + 0.5) / vec2(48.0, 27.0));
            float counts = exp(60.0 * (one.a - top));
            sum += one.rgb * counts;
            whole += counts;
        }
    }
    return vec4(clamp(sum / whole, 0.5, 1.0), 1.0);
}

//#PASS DARK_H SMALL,GAINS,AIR 256 W
vec4 hook() {
    vec3 gains = GAINS_tex(vec2(0.5)).rgb, air = AIR_tex(vec2(0.5)).rgb;
    float dark = 1.0;
    for (int x = -6; x <= 6; x++) { dark = min(dark, least(balanced(SMALL_texOff(vec2(float(x), 0.0)).rgb, gains) / air)); }
    return vec4(dark, luma(balanced(SMALL_tex(SMALL_pos).rgb, gains)), 0.0, 1.0);
}

//#PASS DARK DARK_H 256 W
// How clear the view is: x; the light: y.
vec4 hook() {
    float dark = 1.0;
    for (int y = -6; y <= 6; y++) { dark = min(dark, DARK_H_texOff(vec2(0.0, float(y))).x); }
    float light = DARK_H_tex(DARK_H_pos).y, clear = 1.0 - HAZE * min(dark, 1.0);
    return vec4(light, clear, light * clear, light * light);
}

//#BLUR DARK_A DARK 9.0 x
//#BLUR DARK_B DARK_A 9.0 y
//#PASS CLEAR_0 DARK_B 256 W
// (A "guided filter": smooth, but with the edges of the light.)
vec4 hook() {
    vec4 mean = DARK_B_tex(DARK_B_pos);
    float a = (mean.z - mean.x * mean.y) / (max(mean.w - mean.x * mean.x, 0.0) + 0.001);
    return vec4(a, mean.y - a * mean.x, 0.0, 1.0);
}
//#BLUR CLEAR_A CLEAR_0 9.0 x
//#BLUR CLEAR CLEAR_A 9.0 y

//#PASS LIGHT SMALL,GAINS,AIR,CLEAR 256 W
// The light without the haze: x, and squared: y; how strong the color is: z.
vec4 hook() {
    vec3 c = balanced(SMALL_tex(SMALL_pos).rgb, GAINS_tex(vec2(0.5)).rgb);
    vec4 map = CLEAR_tex(CLEAR_pos);
    c = cleared(c, map.x * luma(c) + map.y, AIR_tex(vec2(0.5)).rgb);
    float light = luma(c);
    return vec4(light, light * light, strong(c), 1.0);
}
//#BLUR LIGHT_A LIGHT 8.0 x
//#BLUR LIGHT_B LIGHT_A 8.0 y
//#PASS BASE_0 LIGHT_B 256 W
vec4 hook() {
    vec4 mean = LIGHT_B_tex(LIGHT_B_pos);
    float different = max(mean.y - mean.x * mean.x, 0.0), a = different / (different + 0.012);
    return vec4(a, mean.x - a * mean.x, 0.0, 1.0);
}
//#BLUR BASE_A BASE_0 8.0 x
//#BLUR BASE BASE_A 8.0 y

//#PASS BELOW LIGHT 32 1
// How much of the picture is darker than 1/32, 2/32 ... (What is quite black is a bar beside the film, and does not count.)
vec4 hook() {
    float limit = (floor(LIGHT_pos.x * 32.0) + 1.0) / 32.0, sum = 0.0, whole = 0.0001;
    for (int y = 0; y < 27; y++) {
        for (int x = 0; x < 48; x++) {
            float light = LIGHT_tex((vec2(float(x), float(y)) + 0.5) / vec2(48.0, 27.0)).x, counts = smoothstep(0.002, 0.012, light);
            sum += counts * clamp((limit - light) * 32.0 + 0.5, 0.0, 1.0);
            whole += counts;
        }
    }
    return vec4(sum / whole, 0.0, 0.0, 1.0);
}

//#PASS CURVE BELOW,LIGHT 1 1
// Black point, white point, exponent; and how much more color.
float darker(float part) {
    float before = 0.0;
    for (int i = 0; i < 32; i++) {
        float now = BELOW_tex(vec2((float(i) + 0.5) / 32.0, 0.5)).x;
        if (now >= part) { return (float(i) + clamp((part - before) / max(now - before, 0.00001), 0.0, 1.0)) / 32.0; }
        before = now;
    }
    return 1.0;
}
vec4 hook() {
    float black = min(darker(0.004), 0.12) * 0.6, white = max(darker(0.996), @WHITE_FROM@);
    white += min(0.15 * (1.0 - white), 0.1 * white);
    float sum = 0.0, color = 0.0, whole = 0.0001;
    for (int y = 0; y < 27; y++) {
        for (int x = 0; x < 48; x++) {
            vec4 one = LIGHT_tex((vec2(float(x), float(y)) + 0.5) / vec2(48.0, 27.0));
            float counts = smoothstep(0.002, 0.012, one.x);
            sum += counts * clamp((one.x - black) / (white - black), 0.0, 1.0);
            color += counts * one.z;
            whole += counts;
        }
    }
    float middle = clamp(0.5 * (clamp((darker(0.5) - black) / (white - black), 0.0, 1.0) + sum / whole), 0.01, 0.95);
    float wanted = middle + (@TARGET@ - middle) * @TOWARD@;
    return vec4(black, white, clamp(log(wanted) / log(middle), @EXPONENT_FROM@, @EXPONENT_TO@), @VIBRANCE@ * clamp(0.30 / max(color / whole, 0.01), 0.7, 1.9));
}

//#LAST HOOKED,GAINS,AIR,CLEAR,BASE,CURVE
vec4 curve;
float lit(float x) {
    x = pow(clamp((x - curve.x) / (curve.y - curve.x), 0.0, 1.0), curve.z);
    x += @SHADOWS@ * x * pow(1.0 - x, 3.0) * 1.6;
    x -= @HIGHLIGHTS@ * x * x * x * (1.0 - x) * 1.6;
    return x + (x * x * (3.0 - 2.0 * x) - x) * @CONTRAST@;
}
float skin(vec3 c, float much) {
    if (!(c.r > c.g && c.g > c.b)) { return 0.0; }
    float hue = (c.g - c.b) / (c.r - c.b);
    return smoothstep(0.1, 0.25, hue) * (1.0 - smoothstep(0.65, 0.85, hue)) * smoothstep(0.1, 0.2, much) * (1.0 - smoothstep(0.6, 0.75, much));
}
vec4 hook() {
    vec4 whole = HOOKED_tex(HOOKED_pos);
    vec3 old = clamp(whole.rgb, 0.0, 1.0);
    float around = luma(HOOKED_texOff(vec2(-1.0, 0.0)).rgb) + luma(HOOKED_texOff(vec2(1.0, 0.0)).rgb) + luma(HOOKED_texOff(vec2(0.0, -1.0)).rgb) + luma(HOOKED_texOff(vec2(0.0, 1.0)).rgb);
    float edge = luma(old) - around / 4.0;
    edge = clamp(edge, -0.06, 0.06) * smoothstep(0.004, 0.02, abs(edge));
    curve = CURVE_tex(vec2(0.5));
    // Only what was at the limit before may be there again.
    float top = max(most(old), 0.985);
    vec3 c = balanced(old, GAINS_tex(vec2(0.5)).rgb);
    vec4 map = CLEAR_tex(CLEAR_pos);
    c = cleared(c, map.x * luma(c) + map.y, AIR_tex(vec2(0.5)).rgb);
    float light = luma(c);
    map = BASE_tex(BASE_pos);
    float base = clamp(map.x * light + map.y, 0.0, 1.0), detail = light - base;
    // Weak differences are noise or a smooth sky: they are not made stronger.
    float more = 1.0 + (@DETAIL@ - 1.0) * smoothstep(0.004, 0.03, abs(detail));
    float raised = lit(base);
    float wanted = (raised + detail * more * clamp(raised / max(base, 0.01), 0.6, 2.2) + edge * @SHARPEN@) * smoothstep(0.0, 0.03, light);
    // The last tenth before white is bent, so light areas keep their drawing.
    float new_light = wanted <= 0.92 ? max(wanted, 0.0) : 0.92 + 0.08 * (1.0 - exp(-(wanted - 0.92) / 0.08));
    float ratio = new_light / max(light, 0.004), much = strong(c);
    // Nearly grey things stay grey; pale colors gain more than strong ones; skin gains little.
    float gain = (1.4 * (1.0 - much) * (1.0 - much) + 0.25) * smoothstep(0.03, 0.16, much);
    float k = min(pow(max(ratio, 0.0001), ratio > 1.0 ? 0.8 : 0.9), 3.0) * (1.0 + curve.w * gain * (1.0 - 0.7 * skin(c, much)));
    // As much color as fits: a channel that is cut off would change the hue.
    vec3 color = c - light;
    if (most(color) > 0.0) { k = min(k, max(top - new_light, 0.0) / most(color)); }
    if (least(color) < 0.0) { k = min(k, new_light / -least(color)); }
    return vec4(mix(old, clamp(new_light + color * k, 0.0, 1.0), @STRENGTH@), whole.a);
}
