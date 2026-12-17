// Quad unitário: a_pos (0,0) = canto superior esquerdo do cartão, (1,1) = inferior direito.
// O viewport do callback já é o retângulo do cartão.
#if NEW_SHADER_INTERFACE
    #define I in
    #define O out
#else
    #define I attribute
    #define O varying
#endif

#ifdef GL_ES
    precision highp float;
#endif

uniform vec2 u_size;
I vec2 a_pos;
O vec2 v_pos;

void main() {
    gl_Position = vec4(2.0 * a_pos.x - 1.0, 1.0 - 2.0 * a_pos.y, 0.0, 1.0);
    v_pos = a_pos * u_size;
}
