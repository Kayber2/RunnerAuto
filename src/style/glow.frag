// Multi Card Glow Hover (simeydotme · https://codepen.io/simeydotme/pen/gOZRrwb)
// Porte do CSS para GLSL. Todas as cores ficam em sRGB "gamma", como no navegador; a saída é
// pré-multiplicada (o egui mistura com ONE, ONE_MINUS_SRC_ALPHA).
//
//   .card:before -> beforeColor()  (cônico `hue` + radiais `color-dodge`, cobre o cartão todo)
//   .card:after  -> afterColor()   (inset 1px, glitter + radiais, brightness/contrast)
#ifdef GL_ES
    precision highp float;
#endif

#if NEW_SHADER_INTERFACE
    in vec2 v_pos;
    out vec4 f_color;
    #define gl_FragColor f_color
    #define texture2D texture
#else
    varying vec2 v_pos;
#endif

uniform vec2 u_size;      // tamanho do cartão (px CSS)
uniform vec2 u_mouse;     // --mouse-x / --mouse-y
uniform float u_before;   // opacidade final de :before
uniform float u_after;    // opacidade final de :after (já com o .925)
uniform float u_localized;
uniform float u_light;    // --light-size
uniform float u_radius;   // border-radius do cartão
uniform float u_ppp;      // pixels físicos por ponto (suavização de borda)
uniform vec2 u_tile;      // tamanho do tile dos gradientes de :after
uniform sampler2D u_noise;
uniform float u_theme_light; // 0 = dark UI, 1 = light UI

const float PI2 = 6.28318530718;
const float GLITTER = 300.0;

vec3 rgb8(float r, float g, float b) { return vec3(r, g, b) / 255.0; }

// ───────────── modos de mistura (W3C Compositing and Blending) ─────────────
float lum(vec3 c) { return dot(c, vec3(0.3, 0.59, 0.11)); }

vec3 clipColor(vec3 c) {
    float l = lum(c);
    float n = min(min(c.r, c.g), c.b);
    float x = max(max(c.r, c.g), c.b);
    if (n < 0.0) c = l + (c - l) * l / (l - n);
    if (x > 1.0) c = l + (c - l) * (1.0 - l) / (x - l);
    return c;
}
vec3 setLum(vec3 c, float l) { return clipColor(c + (l - lum(c))); }
float sat(vec3 c) { return max(max(c.r, c.g), c.b) - min(min(c.r, c.g), c.b); }
vec3 setSat(vec3 c, float s) {
    float mx = max(max(c.r, c.g), c.b);
    float mn = min(min(c.r, c.g), c.b);
    if (mx > mn) return (c - mn) * s / (mx - mn);
    return vec3(0.0);
}
vec3 blendHue(vec3 cb, vec3 cs) { return setLum(setSat(cs, sat(cb)), lum(cb)); }

float dodge1(float cb, float cs) {
    if (cb <= 0.0) return 0.0;
    if (cs >= 1.0) return 1.0;
    return min(1.0, cb / (1.0 - cs));
}
vec3 blendDodge(vec3 cb, vec3 cs) { return vec3(dodge1(cb.r, cs.r), dodge1(cb.g, cs.g), dodge1(cb.b, cs.b)); }

float burn1(float cb, float cs) {
    if (cb >= 1.0) return 1.0;
    if (cs <= 0.0) return 0.0;
    return 1.0 - min(1.0, (1.0 - cb) / cs);
}
vec3 blendBurn(vec3 cb, vec3 cs) { return vec3(burn1(cb.r, cs.r), burn1(cb.g, cs.g), burn1(cb.b, cs.b)); }

// Composição geral: backdrop b e fonte s com alfa (cores NÃO pré-multiplicadas); `mixed` = B(cb, cs).
vec4 composite(vec4 b, vec4 s, vec3 mixed) {
    float ao = s.a + b.a * (1.0 - s.a);
    vec3 co = s.a * (1.0 - b.a) * s.rgb + s.a * b.a * mixed + (1.0 - s.a) * b.a * b.rgb;
    if (ao <= 0.0) return vec4(0.0);
    return vec4(co / ao, ao);
}

// ───────────── conic-gradient(from 0deg at mouse, …) ─────────────
vec3 seg(float t, float t0, float t1, vec3 c0, vec3 c1) { return mix(c0, c1, (t - t0) / (t1 - t0)); }

vec3 conicRainbow(float t) {
    vec3 c0 = rgb8(255.0, 189.0, 140.0);  // #FFBD8C
    vec3 c1 = rgb8(253.0, 133.0, 133.0);  // #FD8585
    vec3 c2 = rgb8(248.0, 130.0, 255.0);  // #F882FF
    vec3 c3 = rgb8(135.0, 133.0, 254.0);  // #8785FE
    vec3 c4 = rgb8(154.0, 252.0, 255.0);  // #9AFCFF
    vec3 c5 = rgb8(153.0, 253.0, 156.0);  // #99FD9C
    vec3 c6 = rgb8(255.0, 253.0, 132.0);  // #FFFD84
    if (t < 0.11) return seg(t, 0.00, 0.11, c0, c1);
    if (t < 0.15) return c1;
    if (t < 0.27) return seg(t, 0.15, 0.27, c1, c2);
    if (t < 0.31) return c2;
    if (t < 0.42) return seg(t, 0.31, 0.42, c2, c3);
    if (t < 0.46) return c3;
    if (t < 0.55) return seg(t, 0.46, 0.55, c3, c4);
    if (t < 0.59) return c4;
    if (t < 0.70) return seg(t, 0.59, 0.70, c4, c5);
    if (t < 0.74) return c5;
    if (t < 0.87) return seg(t, 0.74, 0.87, c5, c6);
    if (t < 0.91) return c6;
    return seg(t, 0.91, 1.00, c6, c0);
}

// ───────────── .card:before ─────────────
vec3 beforeColor(vec2 p) {
    vec2 d = p - u_mouse;
    float radius = u_light * 1.5;
    float t = length(d) / radius;

    // camada 3 (base): radial-gradient(transparent, rgb(33,22,44) 60%, rgb(20,20,20) 120%)
    vec4 l3;
    if (t < 0.6) {
        l3 = vec4(rgb8(33.0, 22.0, 44.0), t / 0.6);                    // interpolação pré-multiplicada
    } else if (t < 1.2) {
        l3 = vec4(mix(rgb8(33.0, 22.0, 44.0), rgb8(20.0, 20.0, 20.0), (t - 0.6) / 0.6), 1.0);
    } else {
        l3 = vec4(rgb8(20.0, 20.0, 20.0), 1.0);
    }

    // camada 2: radial-gradient(rgba(255,255,255,.7), rgba(0,0,0,.5) 50%)  · color-dodge
    float u = min(t / 0.5, 1.0);
    float a2 = mix(0.7, 0.5, u);
    vec4 l2 = vec4(vec3(0.7 * (1.0 - u) / a2), a2);
    vec4 back = composite(l3, l2, blendDodge(l3.rgb, l2.rgb));

    // camada 1: conic-gradient arco-íris · hue (fonte opaca)
    float angle = atan(d.x, -d.y) / PI2;
    if (angle < 0.0) angle += 1.0;
    vec3 conic = conicRainbow(angle);
    vec3 hue = blendHue(back.rgb, conic);
    return (1.0 - back.a) * conic + back.a * hue;
}

// ───────────── .card:after ─────────────
vec3 afterColor(vec2 pa, vec2 box) {
    vec2 ratio = u_mouse / u_size;                // --ratio-x / --ratio-y (sem clamp)
    vec3 cb = mix(rgb8(44.0, 44.0, 44.0), vec3(0.965), u_theme_light); // surface base por tema

    // camada 4: glitter, deslocado 3px*ratio, mistura normal
    vec2 uv4 = fract((pa - 3.0 * ratio) / GLITTER);
    vec4 g4 = texture2D(u_noise, uv4);
    cb = (1.0 - g4.a) * cb + g4.a * g4.rgb;

    // camada 3: glitter centralizado · color-dodge
    vec2 uv3 = fract((pa - 0.5 * (box - vec2(GLITTER))) / GLITTER);
    vec4 g3 = texture2D(u_noise, uv3);
    cb = (1.0 - g3.a) * cb + g3.a * blendDodge(cb, g3.rgb);

    // gradientes dentro do tile (background-size, position: center); ponteiro = % do tile
    vec2 q = mod(pa - 0.5 * (box - u_tile), u_tile);
    float t = min(length(q - u_tile * ratio) / u_light, 1.0);

    // camada 2: radial-gradient(#252525cc, rgb(16,16,16)) · color-burn  (pré-multiplicado)
    vec3 p0 = mix(vec3(37.0 / 255.0) * 0.8, vec3(0.91), u_theme_light);
    vec3 p1 = mix(vec3(16.0 / 255.0), vec3(0.78), u_theme_light);
    float a2 = mix(mix(0.8, 1.0, t), mix(0.42, 0.58, t), u_theme_light);
    vec3 c2 = mix(p0, p1, t) / a2;
    cb = (1.0 - a2) * cb + a2 * blendBurn(cb, c2);

    // camada 1: radial-gradient(rgba(0,0,0,.75), black) · normal
    float a1 = mix(mix(0.75, 1.0, t), mix(0.12, 0.30, t), u_theme_light);
    vec3 darkened = (1.0 - a1) * cb;
    vec3 lightened = mix(cb, vec3(1.0), a1);
    cb = mix(darkened, lightened, u_theme_light);

    // Filtro do original no tema escuro; acabamento claro com contraste mais suave no tema claro.
    vec3 dark_filter = clamp(clamp(cb * 1.4, 0.0, 1.0) * 0.725 + 0.5 * (1.0 - 0.725), 0.0, 1.0);
    vec3 light_filter = clamp(cb * 1.04 + vec3(0.012), 0.0, 1.0);
    cb = mix(dark_filter, light_filter, u_theme_light);
    return cb;
}

// Máscara de retângulo arredondado com 1 px físico de suavização.
float roundedMask(vec2 p, vec2 size, float radius) {
    vec2 half_size = 0.5 * size;
    float r = clamp(radius, 0.0, min(half_size.x, half_size.y));
    vec2 q = abs(p - half_size) - half_size + vec2(r);
    float dist = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
    return clamp(0.5 - dist * u_ppp, 0.0, 1.0);
}

void main() {
    vec2 p = v_pos;
    vec2 pa = p - vec2(1.0);          // :after -> inset: 1px
    vec2 box = u_size - vec2(2.0);

    float sb = u_before * roundedMask(p, u_size, u_radius);
    float sa = u_after * roundedMask(pa, box, u_radius - 1.0);

    vec3 prem = beforeColor(p) * sb;
    float alpha = sb;
    prem = afterColor(pa, box) * sa + prem * (1.0 - sa);
    alpha = sa + alpha * (1.0 - sa);

    float falloff = u_localized > 0.5 ? 1.0 - smoothstep(0.0, u_light, length(p - u_mouse)) : 1.0;
    gl_FragColor = vec4(prem, alpha) * falloff;
}
