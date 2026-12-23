//! # Multi Card Glow Hover
//!
//! Porte para Rust/OpenGL do efeito "Multi Card Glow Hover" de Simey (@simeydotme)
//! (<https://codepen.io/simeydotme>; original: <https://codepen.io/simeydotme/pen/gOZRrwb>).
//!
//! No original o `#cards` tem um `pointermove` que grava, em CADA `.card`, a posição do ponteiro
//! relativa ao cartão (`--mouse-x/y`) e a razão posição/tamanho (`--ratio-x/y`). No RunnerAuto,
//! a animação é isolada por cartão: somente o cartão sob o ponteiro recebe o brilho, e cartões
//! agrupadores não acendem junto com seus cartões-filhos:
//!
//! * `.card:before` — gradiente cônico arco-íris + dois gradientes radiais (`hue` e `color-dodge`),
//!   cobrindo o cartão inteiro. Só a borda de 1 px fica visível;
//! * `.card:after` — recorte de 1 px para dentro, fundo `rgb(44,44,44)` com duas camadas de
//!   glitter (`noise-top.png`), dois radiais (`color-burn` e normal), `filter: brightness(1.4)
//!   contrast(.725)` e opacidade `.925`.
//!
//! CSS não existe em egui, então as mesmas contas (modos de mistura `hue`, `color-dodge`,
//! `color-burn`, interpolação pré-multiplicada, tiles de 300 px, filtro) rodam num fragment shader
//! (`glow.frag`). Este módulo cuida do estado do grupo, das transições de 500 ms (`ease`, com os
//! mesmos `transition-delay`), da textura de glitter e do callback `egui_glow`.
//!
//! Observação: `noise-top.png` é hospedado no CodePen e não pode ser embutido; a textura é gerada
//! proceduralmente (pontos esparsos, mesma escala de 300 × 300 px, amostragem `pixelated`).

use eframe::egui::{Color32, Context, Id, LayerId, PaintCallback, Pos2, Rect, Response, Rounding, Shape, Stroke, Ui};
use eframe::egui_glow::{self, glow, glow::HasContext};
use std::sync::{Arc, Mutex};

// ───────────────────────────── constantes do CSS original ─────────────────────────────
/// `--light-size`.
pub const LIGHT_SIZE: f32 = 300.0;
/// `transition: opacity 500ms ease`.
pub const FADE_SECONDS: f32 = 0.5;
/// `#cards:hover > .card:before { transition-delay: .1s }` (entrada) — o estado base usa 0 s.
const BEFORE_DELAY_ENTER: f32 = 0.1;
/// `.card:after { transition-delay: .1s }` (saída) — com hover o atraso é 0 s.
const AFTER_DELAY_LEAVE: f32 = 0.1;
/// `#cards:hover > .card:after { opacity: .925 }`.
pub const AFTER_MAX_OPACITY: f32 = 0.925;
/// Lado do tile do glitter (`background-size: 300px 300px`).
pub const GLITTER_TILE: f32 = 300.0;


/// Borda neon discreta para o botão principal JOGAR. Desenha somente contornos; não adiciona
/// preenchimento, shader interno ou brilho sobre o texto/ícone do botão.
pub fn button_border(ui: &mut Ui, response: &Response, radius: f32, color: Color32) {
    if !is_enabled(ui.ctx()) {return;}
    let intensity = ui.ctx().animate_bool_with_time(
        response.id.with("runnerauto-play-border-glow"),
        response.hovered(),
        0.16,
    );
    if intensity <= 0.002 || !ui.is_rect_visible(response.rect) {
        return;
    }
    let painter = ui.painter();
    // Duas auras externas e uma linha nítida: apenas a borda é iluminada.
    painter.rect_stroke(
        response.rect.expand(3.2),
        Rounding::same(radius + 3.2),
        Stroke::new(5.0_f32, color.gamma_multiply(0.10 * intensity)),
    );
    painter.rect_stroke(
        response.rect.expand(1.6),
        Rounding::same(radius + 1.6),
        Stroke::new(3.0_f32, color.gamma_multiply(0.20 * intensity)),
    );
    painter.rect_stroke(
        response.rect.expand(0.6),
        Rounding::same(radius + 0.6),
        Stroke::new(1.1_f32, color.gamma_multiply(0.75 * intensity)),
    );
}

// ───────────────────────────── estado do grupo ─────────────────────────────
#[derive(Clone, Copy, Debug)]
struct GroupState {
    /// O ponteiro está sobre a área principal do conteúdo (sem diálogos/camadas acima).
    hovering: bool,
    pointer: Pos2,
}

impl Default for GroupState {
    fn default() -> Self {
        Self { hovering: false, pointer: Pos2::ZERO }
    }
}

fn state_id() -> Id {
    Id::new("runnerauto-card-glow-group")
}

fn enabled_id() -> Id {
    Id::new("runnerauto-multi-card-glow-enabled")
}

fn card_rects_id() -> Id {
    Id::new("runnerauto-card-glow-rects")
}

/// Ativa/desativa o efeito em todas as páginas. A preferência é controlada por `UserConfig`.
pub fn set_enabled(ctx: &Context, enabled: bool) {
    ctx.data_mut(|data| data.insert_temp(enabled_id(), enabled));
}

fn is_enabled(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(enabled_id())).unwrap_or(true)
}

/// `cubic-bezier(.25, .1, .25, 1)` — a curva `ease` do CSS.
pub fn css_ease(progress: f32) -> f32 {
    let x = progress.clamp(0.0, 1.0);
    let (x1, y1, x2, y2) = (0.25_f32, 0.1_f32, 0.25_f32, 1.0_f32);
    let bez = |t: f32, a: f32, b: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..28 {
        let mid = 0.5 * (lo + hi);
        if bez(mid, x1, x2) < x { lo = mid } else { hi = mid }
    }
    bez(0.5 * (lo + hi), y1, y2)
}

/// Atualiza a posição do ponteiro. A ativação é calculada individualmente em `card_shape`,
/// para que somente o cartão sob o cursor (ou a até 4 px da borda) receba luz.
pub fn update_group(ctx: &Context, group: Rect, layer: LayerId) {
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    // Ignore other top-level layers (dialogs); child UIs share their parent's layer.
    let inside = pointer.map(|pos| group.contains(pos) && ctx.layer_id_at(pos).map_or(true, |top| top == layer)).unwrap_or(false);
    let mut state = ctx.data(|d| d.get_temp::<GroupState>(state_id())).unwrap_or_default();
    if inside {
        if let Some(pos) = pointer { state.pointer = pos; }
    }
    state.hovering = inside;
    ctx.data_mut(|data| {
        data.insert_temp(state_id(), state);
        // Cada região/página começa um novo conjunto de cartões. As molduras-filhas
        // são registradas antes das molduras-pais durante a pintura egui.
        data.insert_temp(card_rects_id(), Vec::<Rect>::new());
    });
}

const CARD_PROXIMITY: f32 = 4.0;

fn distance_to_rect(rect: Rect, point: Pos2) -> f32 {
    let dx = if point.x < rect.left() { rect.left() - point.x } else if point.x > rect.right() { point.x - rect.right() } else { 0.0 };
    let dy = if point.y < rect.top() { rect.top() - point.y } else if point.y > rect.bottom() { point.y - rect.bottom() } else { 0.0 };
    (dx * dx + dy * dy).sqrt()
}

fn local_mouse(rect: Rect, pointer: Pos2) -> [f32; 2] {
    [
        (pointer.x - rect.left()).clamp(0.0, rect.width()),
        (pointer.y - rect.top()).clamp(0.0, rect.height()),
    ]
}

/// Dados enviados ao fragment shader para renderizar o glow de um cartão individual.
/// Todas as dimensões e coordenadas usam pontos lógicos do egui.
#[derive(Clone, Copy, Debug)]
struct CardParams {
    size: [f32; 2],
    mouse: [f32; 2],
    before_opacity: f32,
    after_opacity: f32,
    radius: f32,
    light_theme: bool,
    localized: bool,
}

/// Shape pronto para ser colocado atrás do conteúdo do cartão. A animação é independente por
/// cartão e só fica ativa quando o cursor está até 4 pontos da sua borda.
fn rect_contains(outer: Rect, inner: Rect) -> bool {
    outer.left() <= inner.left()
        && outer.top() <= inner.top()
        && outer.right() >= inner.right()
        && outer.bottom() >= inner.bottom()
}

fn has_hovered_child(rect: Rect, children: &[Rect], pointer: Pos2) -> bool {
    children.iter().any(|child| {
        *child != rect
            && rect_contains(rect, *child)
            && distance_to_rect(*child, pointer) <= CARD_PROXIMITY
    })
}

/// Registra cartões individuais e evita que uma moldura-pai também acenda junto ao filho.
/// Como CardFrame desenha o conteúdo antes de pedir o shader, os cartões internos já estão
/// registrados quando o contêiner externo chega aqui.
pub fn card_shape(ctx: &Context, rect: Rect, radius: f32) -> Option<Shape> {
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return None;
    }
    let mut card_rects = ctx.data(|data| data.get_temp::<Vec<Rect>>(card_rects_id())).unwrap_or_default();
    let state = ctx.data(|data| data.get_temp::<GroupState>(state_id())).unwrap_or_default();
    let has_hovered_child = state.hovering
        && has_hovered_child(rect, &card_rects, state.pointer);
    card_rects.push(rect);
    ctx.data_mut(|data| data.insert_temp(card_rects_id(), card_rects));

    if !is_enabled(ctx) {
        return None;
    }
    let is_near = state.hovering
        && !has_hovered_child
        && distance_to_rect(rect, state.pointer) <= CARD_PROXIMITY;
    let card_id = Id::new((
        "runnerauto-card-glow",
        rect.min.x.to_bits(), rect.min.y.to_bits(),
        rect.width().to_bits(), rect.height().to_bits(),
    ));
    let intensity = css_ease(ctx.animate_bool_with_time(card_id, is_near, 0.20));
    if intensity <= 0.001 {
        return None;
    }
    let params = CardParams {
        size: [rect.width(), rect.height()],
        mouse: local_mouse(rect, state.pointer),
        before_opacity: intensity,
        after_opacity: intensity * AFTER_MAX_OPACITY,
        radius,
        light_theme: !ctx.style().visuals.dark_mode,
        localized: true,
    };
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        draw(painter, info.pixels_per_point, params);
    });
    Some(Shape::Callback(PaintCallback { rect, callback: Arc::new(callback) }))
}

// ───────────────────────────── glitter procedural ─────────────────────────────
fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Textura de glitter 300 × 300 RGBA (alfa direto, não pré-multiplicado): pontos esparsos e claros
/// sobre fundo transparente, equivalente em escala ao `noise-top.png` do original.
pub fn glitter_pixels() -> Vec<u8> {
    let side = GLITTER_TILE as usize;
    let mut out = vec![0_u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let seed = hash32((y * side + x) as u32 ^ 0x9e37_79b9);
            let chance = (seed & 0xffff) as f32 / 65535.0;
            if chance > 0.06 {
                continue;
            }
            let power = hash32(seed ^ 0x85eb_ca6b);
            let strength = ((power & 0xff) as f32 / 255.0).powf(1.6);
            let tint = hash32(power ^ 0xc2b2_ae35);
            let (tr, tg, tb) = (
                (tint & 0xff) as f32 / 255.0,
                ((tint >> 8) & 0xff) as f32 / 255.0,
                ((tint >> 16) & 0xff) as f32 / 255.0,
            );
            let at = (y * side + x) * 4;
            out[at] = (255.0 * (0.82 + 0.18 * tr)) as u8;
            out[at + 1] = (255.0 * (0.82 + 0.18 * tg)) as u8;
            out[at + 2] = (255.0 * (0.82 + 0.18 * tb)) as u8;
            out[at + 3] = (255.0 * (0.4 + 0.6 * strength)) as u8;
        }
    }
    out
}

// ───────────────────────────── OpenGL ─────────────────────────────
const VERTEX_SHADER: &str = include_str!("glow.vert");
const FRAGMENT_SHADER: &str = include_str!("glow.frag");

struct Resources {
    program: glow::Program,
    vao: Option<glow::VertexArray>,
    vbo: glow::Buffer,
    noise: glow::Texture,
    a_pos: u32,
    u_size: Option<glow::UniformLocation>,
    u_mouse: Option<glow::UniformLocation>,
    u_before: Option<glow::UniformLocation>,
    u_after: Option<glow::UniformLocation>,
    u_localized: Option<glow::UniformLocation>,
    u_light: Option<glow::UniformLocation>,
    u_radius: Option<glow::UniformLocation>,
    u_ppp: Option<glow::UniformLocation>,
    u_tile: Option<glow::UniformLocation>,
    u_noise: Option<glow::UniformLocation>,
    u_theme_light: Option<glow::UniformLocation>,
}

enum GlState {
    Uninitialised,
    Ready(Resources),
    Failed,
}

static GL_STATE: Mutex<GlState> = Mutex::new(GlState::Uninitialised);

fn compile(gl: &glow::Context, version: &egui_glow::ShaderVersion, kind: u32, source: &str) -> Result<glow::Shader, String> {
    let header = format!(
        "{}\n#define NEW_SHADER_INTERFACE {}\n",
        version.version_declaration(),
        if version.is_new_shader_interface() { 1 } else { 0 }
    );
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, &format!("{header}{source}"));
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) {
            Ok(shader)
        } else {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            Err(log)
        }
    }
}

fn create_resources(gl: &glow::Context) -> Result<Resources, String> {
    let version = egui_glow::ShaderVersion::get(gl);
    unsafe {
        let vertex = compile(gl, &version, glow::VERTEX_SHADER, VERTEX_SHADER)?;
        let fragment = compile(gl, &version, glow::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
        let program = gl.create_program()?;
        gl.attach_shader(program, vertex);
        gl.attach_shader(program, fragment);
        gl.link_program(program);
        let linked = gl.get_program_link_status(program);
        gl.detach_shader(program, vertex);
        gl.detach_shader(program, fragment);
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
        if !linked {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(log);
        }
        let a_pos = gl.get_attrib_location(program, "a_pos").ok_or("a_pos ausente")?;

        // Quad unitário (tira de triângulos): (0,0) é o canto superior esquerdo do cartão.
        let quad: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let vbo = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(quad.as_ptr() as *const u8, std::mem::size_of_val(&quad));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);

        // Sem VAO (GL 2.1 antigo) o desenho usa os ponteiros de atributo diretamente.
        let vao = gl.create_vertex_array().ok();

        let noise = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(noise));
        // `image-rendering: pixelate` ⇒ vizinho mais próximo. O wrap é feito com fract() no shader.
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        let side = GLITTER_TILE as i32;
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            side,
            side,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            Some(&glitter_pixels()),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);

        Ok(Resources {
            a_pos,
            u_size: gl.get_uniform_location(program, "u_size"),
            u_mouse: gl.get_uniform_location(program, "u_mouse"),
            u_before: gl.get_uniform_location(program, "u_before"),
            u_after: gl.get_uniform_location(program, "u_after"),
            u_localized: gl.get_uniform_location(program, "u_localized"),
            u_light: gl.get_uniform_location(program, "u_light"),
            u_radius: gl.get_uniform_location(program, "u_radius"),
            u_ppp: gl.get_uniform_location(program, "u_ppp"),
            u_tile: gl.get_uniform_location(program, "u_tile"),
            u_noise: gl.get_uniform_location(program, "u_noise"),
            u_theme_light: gl.get_uniform_location(program, "u_theme_light"),
            program,
            vao,
            vbo,
            noise,
        })
    }
}

fn draw(painter: &egui_glow::Painter, pixels_per_point: f32, params: CardParams) {
    let gl: &glow::Context = painter.gl();
    let mut guard = GL_STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if matches!(*guard, GlState::Uninitialised) {
        *guard = match create_resources(gl) {
            Ok(resources) => GlState::Ready(resources),
            Err(error) => {
                eprintln!("RA-GLOW-001: efeito de brilho desativado ({error})");
                GlState::Failed
            }
        };
    }
    let GlState::Ready(res) = &*guard else { return };
    // O tile dos gradientes é 300 px, ou o próprio cartão quando ele é maior (evita emendas).
    let tile = [GLITTER_TILE.max(params.size[0]), GLITTER_TILE.max(params.size[1])];
    unsafe {
        gl.use_program(Some(res.program));
        gl.uniform_2_f32(res.u_size.as_ref(), params.size[0], params.size[1]);
        gl.uniform_2_f32(res.u_mouse.as_ref(), params.mouse[0], params.mouse[1]);
        gl.uniform_1_f32(res.u_before.as_ref(), params.before_opacity);
        gl.uniform_1_f32(res.u_after.as_ref(), params.after_opacity);
        gl.uniform_1_f32(res.u_localized.as_ref(), if params.localized {1.} else {0.});
        gl.uniform_1_f32(res.u_light.as_ref(), if params.localized {220.} else {LIGHT_SIZE});
        gl.uniform_1_f32(res.u_radius.as_ref(), params.radius);
        gl.uniform_1_f32(res.u_ppp.as_ref(), pixels_per_point);
        gl.uniform_2_f32(res.u_tile.as_ref(), tile[0], tile[1]);
        gl.uniform_1_i32(res.u_noise.as_ref(), 0);
        gl.uniform_1_f32(res.u_theme_light.as_ref(), if params.light_theme { 1.0 } else { 0.0 });

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(res.noise));
        if let Some(vao) = res.vao {
            gl.bind_vertex_array(Some(vao));
        }
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(res.vbo));
        gl.enable_vertex_attrib_array(res.a_pos);
        gl.vertex_attrib_pointer_f32(res.a_pos, 2, glow::FLOAT, false, 8, 0);
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.disable_vertex_attrib_array(res.a_pos);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        if res.vao.is_some() {
            gl.bind_vertex_array(None);
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_ease_matches_the_reference_curve() {
        assert!(css_ease(0.0).abs() < 1e-4);
        assert!((css_ease(1.0) - 1.0).abs() < 1e-4);
        // `ease` do CSS: valor conhecido em 50 % ≈ 0,8024.
        assert!((css_ease(0.5) - 0.8024).abs() < 0.01, "{}", css_ease(0.5));
        assert!(css_ease(0.25) > 0.25, "a curva ease arranca mais rápido que a linear");
    }

    #[test]
    fn glitter_is_sparse_and_deterministic() {
        let a = glitter_pixels();
        let b = glitter_pixels();
        assert_eq!(a, b);
        assert_eq!(a.len(), 300 * 300 * 4);
        let lit = a.chunks(4).filter(|p| p[3] > 0).count();
        assert!((2_000..8_000).contains(&lit), "{lit} pontos");
    }
}


#[cfg(test)]
mod multi_card_mapping_tests {
    use super::{distance_to_rect, local_mouse, CARD_PROXIMITY};
    use eframe::egui::{pos2, vec2, Rect};

    #[test]
    fn only_cards_near_the_pointer_are_eligible_for_glow() {
        let card = Rect::from_min_size(pos2(100.0, 100.0), vec2(220.0, 140.0));
        assert_eq!(distance_to_rect(card, pos2(180.0, 150.0)), 0.0);
        assert!(distance_to_rect(card, pos2(323.0, 150.0)) <= CARD_PROXIMITY);
        assert!(distance_to_rect(card, pos2(325.0, 150.0)) > CARD_PROXIMITY);
    }

    #[test]
    fn cursor_maps_to_the_nearest_point_on_a_card() {
        let card = Rect::from_min_size(pos2(100.0, 100.0), vec2(220.0, 140.0));
        assert_eq!(local_mouse(card, pos2(180.0, 150.0)), [80.0, 50.0]);
        assert_eq!(local_mouse(card, pos2(500.0, 80.0)), [220.0, 0.0]);
    }
}


#[cfg(test)]
mod individual_card_hover_tests {
    use super::*;

    #[test]
    fn nested_card_is_the_only_hover_target() {
        let outer = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(400.0, 300.0));
        let inner = Rect::from_min_max(Pos2::new(20.0, 30.0), Pos2::new(180.0, 90.0));
        let pointer = Pos2::new(80.0, 60.0);
        assert!(rect_contains(outer, inner));
        assert!(distance_to_rect(inner, pointer) <= CARD_PROXIMITY);
        assert!(distance_to_rect(outer, pointer) <= CARD_PROXIMITY);
        assert!(has_hovered_child(outer, &[inner], pointer));
        assert!(!has_hovered_child(outer, &[inner], Pos2::new(250.0, 200.0)));
        assert_ne!(inner, outer);
    }

    #[test]
    fn unrelated_cards_are_not_nested() {
        let left = Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(100.0, 100.0));
        let right = Rect::from_min_size(Pos2::new(120.0, 0.0), eframe::egui::vec2(100.0, 100.0));
        assert!(!rect_contains(left, right));
        assert!(!rect_contains(right, left));
    }
}

#[test]
fn scrolled_editor_rows_receive_glow_in_both_themes() {
    for dark in [true,false] {
        let ctx=egui::Context::default();
        ctx.set_visuals(if dark {egui::Visuals::dark()}else{egui::Visuals::light()});
        let viewport=Rect::from_min_size(Pos2::ZERO,egui::vec2(900.,620.));
        let mut active=false;
        for frame in 0..4 {
            let _=ctx.run(egui::RawInput {
                screen_rect:Some(viewport),
                time:Some(frame as f64*0.2),
                events:vec![egui::Event::PointerMoved(Pos2::new(300.,350.))],
                ..Default::default()
            },|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    update_group(ctx,ui.clip_rect(),ui.layer_id());
                    for index in 0..18 {
                        let rect=Rect::from_min_size(Pos2::new(30.,index as f32*100.-900.),egui::vec2(650.,88.));
                        let glow=card_shape(ctx,rect,12.).is_some();
                        if index==12{active=glow;}else{assert!(!glow);}
                    }
                });
            });
        }
        assert!(active);
    }
}

pub(crate) fn local_card(ui:&Ui,rect:Rect,key:Id,reduced:bool)->Option<Shape>{
 if !is_enabled(ui.ctx())|| !ui.is_rect_visible(rect){return None;}
 let ctx=ui.ctx();
 let hover=ui.is_enabled() && ctx.pointer_hover_pos().is_some_and(|p| rect.intersect(ui.clip_rect()).contains(p) && ctx.layer_id_at(p).map_or(true, |top| top == ui.layer_id()));
 let id=key.with("local-light");
 let at=id.with("mouse");
 if hover{if let Some(pos)=ctx.pointer_hover_pos(){ctx.data_mut(|d|d.insert_temp(at,local_mouse(rect,pos)));}}
 let intensity=if reduced{if hover{1.}else{0.}}else{css_ease(ctx.animate_bool_with_time(id,hover,FADE_SECONDS))};
 if intensity<=0.001{return None;}
 let params=CardParams{size:[rect.width(),rect.height()],mouse:ctx.data(|d|d.get_temp(at))?,before_opacity:intensity,after_opacity:intensity*AFTER_MAX_OPACITY,radius:20.,light_theme:!ctx.style().visuals.dark_mode,localized:true};
 let callback=egui_glow::CallbackFn::new(move|info,painter|draw(painter,info.pixels_per_point,params));
 Some(Shape::Callback(PaintCallback{rect,callback:Arc::new(callback)}))
}
