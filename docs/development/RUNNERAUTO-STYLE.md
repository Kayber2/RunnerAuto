# RunnerAuto Style 2.0

Padrão visual único do RunnerAuto. Os valores abaixo vivem como constantes em `src/style/`
(`metrics.rs`, `typography.rs`, `color.rs`, `layout.rs`). Todo controle novo deve usá-las em vez de números soltos.

## Princípio

- **Controles interativos e marcadores são pílulas**: raio = metade da altura.
- **Cartões e painéis** mantêm cantos de 16 px; cartões de linha de configuração usam `row_card_frame`.
- Texto técnico em **Space Mono** (caixa alta nos rótulos), texto corrido em **Space Grotesk**, números de destaque em **Doto**.
- Um único acento (`pal.success`) para estado ativo; vermelho (`pal.accent`) só para ações destrutivas.

## Alturas e formas

| Elemento | Constante | Valor | Forma |
| --- | --- | --- | --- |
| Botão (`nd::button`, `button_full`) | `CONTROL_HEIGHT` | 32 px | pílula |
| Botão denso (`button_dense`) | `CONTROL_HEIGHT_DENSE` | 28 px | pílula |
| Seletor de opções (`nd::segmented`) | `CONTROL_HEIGHT` | 32 px | pílula + segmento ativo em pílula |
| Select flutuante (`nd::select_menu`) | `SELECT_HEIGHT` / `SELECT_WIDTH` | campo de 24 px / 156 px (cabeçalho: 104 px) | pílula + painel de opções em cartões |
| Marcador (`nd::chip`, `chip_dense`, `badge`) | `MARKER_HEIGHT` | 22 px | pílula |
| Aba (`nd::nav_tab`) | `TAB_HEIGHT` | 36 px | pílula (ativa com fundo, hover com contorno) |
| Switch (`nd::toggle`) | `SWITCH_WIDTH` × `SWITCH_HEIGHT` | 44 × 24 px (área clicável 28 px) | pílula, polegar circular |
| Widgets nativos do egui (botão simples, DragValue, itens de lista) | `WIDGET_RADIUS` | 12 px | pílula |

`chip` e `chip_dense` têm o mesmo tamanho e a mesma fonte (Space Mono 10): existem separados só por compatibilidade.

## Espaçamento

`SP_XS` 4 · `SP_SM` 8 · `SP_MD` 16 · `SP_LG` 24 · `SP_XL` 32 · `SP_2XL` 48.
Cartões de linha (`row_card_frame`): margem 24 px nas laterais e 16 px em cima/embaixo.

## Barra de rolagem

Sempre flutuante (`ScrollStyle::floating()`), para que o conteúdo nunca se desloque quando ela aparece.

## Carrossel de projetos

Proporção `PROJECT_CARD_ASPECT` = 0,75. Tamanho, espaço e setas saem só de `project_gallery_metrics`.
Os controles laterais usam área clicável responsiva de 34–44 px, anel circular de aproximadamente
30–36 px e afastamento de 8–14 px dos cards. O chevron acompanha a altura da faixa.

## Como criar um controle novo

1. Escolha a altura na tabela acima; não invente outra.
2. Raio = `altura / 2` (ou `WIDGET_RADIUS` para widgets nativos do egui).
3. Selects sempre por `nd::select_menu` + `nd::SelectOption`; o campo fechado mantém `SELECT_HEIGHT` e o menu usa painel flutuante com título, descrição, ícone e/ou amostra de cor. A largura do painel pode ultrapassar a do campo sem alterar o layout do controle fechado. O componente é nativo de Rust/egui e adapta a referência [UI Action Menu Dropdown](https://codepen.io/simeydotme/pen/myVddQO) à `Palette` do RunnerAuto.
4. Marcadores sempre por `nd::chip` ou `nd::badge`.


## Cartões sólidos e fundo Aurora

`style::card_frame`, `style::row_card_frame` e `style::list_card_frame` usam `CardFrame` com
superfícies sólidas guiadas pela paleta do tema. Cartões agrupadores usam `surface`; cartões internos
usam `surface_raised`, mantendo hierarquia e contraste sem transparência, blur ou camadas de vidro.

Em Preferências → Aparência, o usuário pode escolher uma imagem de fundo nos formatos suportados,
sem efeito de vidro nos cartões. Sem imagem personalizada, o Aurora procedural padrão é usado. Com
imagem própria, o fundo usa preenchimento `cover` (preserva a proporção e recorta somente o excedente)
e recebe um overlay configurável (cor HEX e opacidade de 0–100%). O fundo é renderizado antes dos
painéis; os cartões permanecem sólidos e legíveis sobre qualquer imagem.


## Cabeçalhos das páginas de Preferências

- Títulos de conteúdo usam `caps_accent` (`pal.success`), que no tema escuro corresponde a `#13F9C0`.
- Páginas com um ajuste principal usam `settings_header`: ícone em bloco discreto, título técnico e, quando necessário, uma descrição curta.
- O painel de conteúdo mantém a largura total disponível do fundo `#1A1A1A`; cartões e campos internos não devem encolher conforme o tamanho do texto.
- Valores de diretório somente leitura usam `value_field_frame`; selects que representam uma escolha principal podem ocupar toda a largura do cartão.

## Preferências → Support

A aba Support usa um cartão interno `surface_raised` recuado 16 px do painel externo quando há
imagem personalizada. O conteúdo mantém 32 px de margem horizontal e vertical: título e descrição à
esquerda, xícara de 72 px e botão Ko-fi à direita, com aviso legal separado por um divisor no rodapé.
As dimensões específicas ficam centralizadas como `SUPPORT_*` em `src/style/metrics.rs`; em janelas
estreitas, a composição passa para uma única coluna sem comprimir o botão.


## Créditos de efeitos

- **Multi Card Glow Hover**: conceito e efeito original por Simey (`@simeydotme`), no
  [perfil de Simey no CodePen](https://codepen.io/simeydotme) (original: [pen gOZRrwb](https://codepen.io/simeydotme/pen/gOZRrwb)). O RunnerAuto contém uma adaptação própria
  em Rust/OpenGL (`src/style/glow.rs` e `src/style/glow.frag`); este crédito identifica a inspiração
  original e não atribui a autoria do CodePen ao projeto RunnerAuto.
