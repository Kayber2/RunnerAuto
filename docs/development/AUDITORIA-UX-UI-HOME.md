## Correção adicional V5 — controles e reserva de altura do carrossel

As setas usam a altura real da faixa de cartões e têm o ícone centralizado no retângulo completo. A seção reserva explicitamente no layout pai a altura dos cartões mais 8px, antes de iniciar os painéis. Isso elimina dependência do alinhamento cruzado de widgets de 44px e evita sobreposição dos painéis sobre os cartões.

# Auditoria UX/UI — RunnerAuto 1.0.0

**Escopo:** página inicial, carrossel de projetos, colunas Versões / Perfil / Hardware, navegação, acessibilidade e clareza dos dados.

**Base:** captura enviada pelo usuário e implementação em `src/main.rs`, `src/home_panels.rs`, `src/style/` e `src/benchmarks.rs`.

## 1. Resultado

A Home mantém a identidade escura, técnica e minimalista do RunnerAuto, com verde como acento de ação. A coluna Hardware distingue os dados detectados no computador das referências de benchmark cadastradas manualmente no código-fonte.

## 2. Alterações implementadas

| Área | Alteração aplicada | Resultado esperado |
|---|---|---|
| Carrossel | Cabeçalho/contador removidos; setas compactas alinhadas ao centro dos cards; cinco projetos cabem na largura interna da referência; folga inferior reduzida. | Composição compacta, sem espaço vazio excessivo ou sobreposição com as colunas. |
| Transição | Deslocamento horizontal interpolado; respeita movimento reduzido; arraste, roda e trackpad preservados. | Mudança de projeto mais fluida sem perder orientação espacial. |
| Seleção | Marcador verde com check, contorno de foco e nome acessível para o projeto. | Seleção identificável sem depender somente da cor. |
| Teclado | Setas esquerda/direita navegam quando card ou seta da galeria está com foco; o foco acompanha a seleção. | Carrossel utilizável sem mouse. |
| Botões | Estados de foco mais evidentes nos controles de ícone. | Feedback visual consistente para navegação por teclado. |
| Rolagem da página | Barra vertical visível quando necessária e pista discreta “ROLE PARA VER MAIS” enquanto há conteúdo abaixo da dobra. | Continuidade da tela mais perceptível. |
| Hardware local | A GPU detectada aparece em bloco próprio, identificada como hardware deste PC. | Evita confundir a GPU local com configurações/testes de outra máquina. |
| Referências do projeto | FPS médio, estabilidade, gráficos, história, VRAM e RAM são lidos de `data/benchmarks.json`. | Os indicadores não são apresentados como telemetria ao vivo. |
| Origem e atualização | A interface identifica `data/benchmarks.json` como fonte manual embutida e explica que é necessário reconstruir o app após editar o arquivo. | A origem dos dados estáticos fica explícita; nenhuma data de consulta de rede é inventada. |
| Metodologia | Tooltips informam que os valores são referências e não atribuem metodologia não declarada; `N/A` é preservado. | Menos ambiguidade sem inventar critérios de terceiros. |
| Acessibilidade | Tiles de métricas recebem nome acessível (rótulo, valor, unidade e explicação) e foco não interativo para teclado/leitor de tela. | Melhor exposição semântica dos cards desenhados manualmente. |
| Idioma | Selos genéricos dos projetos localizados para PT-BR, EN e ES. | Linguagem mais consistente, preservando nomes de marcas e projetos. |
| Perfil MiniXS | Explica Series S/X (`--series-s` / `--series-x`) e FPS (`--fps`). O seletor de upscaling sem efeito foi removido; campo legado permanece para compatibilidade de `settings.json`. | Interface só oferece configurações realmente encaminhadas à integração. |
| Perfil / execução VODKA | Opções são ocultadas e substituídas por aviso; JOGAR fica desabilitado e a rotina bloqueia qualquer fallback para outro projeto enquanto a integração não existe. | Não oferece ajustes sem efeito nem inicia acidentalmente um projeto diferente. |

### Ajuste final de posicionamento conforme a referência visual

A referência final não utiliza uma linha de título/paginação para o carrossel: os cartões começam diretamente abaixo do cabeçalho principal. Por isso, a Home removeu o título “PROJETOS” e o contador da galeria. As setas usam uma área compacta de 32px de largura por 44px de altura, com 2px de distância até os cartões, e ficam centralizadas verticalmente. Os cards passam a encolher proporcionalmente em janelas desktop compactas, mantendo cinco projetos visíveis sempre que a largura permitir. A altura segue a proporção de 70% da largura. A faixa reserva somente uma folga curta inferior antes das colunas Versões / Perfil / Hardware, eliminando o grande vazio vertical sem permitir sobreposição.

## 3. Origem e interpretação dos dados

- **GPU detectada:** vem da detecção local do RunnerAuto e identifica o adaptador deste computador.
- **FPS médio, estabilidade, gráficos, história e memória:** consumidos do JSON local `data/benchmarks.json`. O valor é preservado como número ou texto (`N/A`, faixas e estimativas). Nenhum deles representa medição ao vivo do computador atual.
- **Atualização futura:** o parser de `src/benchmarks.rs` aceita o mesmo esquema JSON independentemente da origem, permitindo adicionar uma API sem refazer a interface.
- **Dados embutidos:** perfil estático de referência incluído no aplicativo para alguns projetos. Não recebe timestamp da consulta online, pois isso poderia sugerir incorretamente que o valor foi atualizado naquele momento.
- **Ausência de dados:** aparece como `--`, sem estimativa inventada.

As fontes consultadas são indicadas nos tooltips e no rodapé do bloco de referências. A metodologia externa não é detalhada além do que o código/fonte publica; por isso a interface não atribui interpretação mais específica ao indicador.

## 4. Recomendações ainda dependentes de trabalho externo

1. **Metodologia dos benchmarks:** documentar a origem e o método de cálculo de estabilidade, gráficos e história quando esses dados forem formalizados pelos projetos. O RunnerAuto não deve reinterpretar os critérios enquanto isso não estiver disponível.
2. **Validação visual em execução:** revisar a Home em monitor 16:9, notebook, janela dividida e largura compacta. A lógica de breakpoints é mantida, mas a renderização precisa ser conferida no Windows com o tamanho/DPI reais.
3. **Integração VODKA:** só reexibir os controles de perfil e habilitar JOGAR quando o comando CLI e o encaminhamento dos parâmetros tiverem sido implementados e testados.
4. **Upscaling MiniXS:** reintroduzir o controle somente quando houver argumento/flag documentado e validado no executável. O campo legado é preservado para não quebrar configurações já salvas.

## 5. Verificações desta entrega

- Revisão estática dos trechos modificados e da documentação.
- Conferência dos textos PT-BR/EN/ES, das labels de acessibilidade e da ausência de timestamp nos dados embutidos.
- O arquivo `settings.json` legado continua compatível: o campo `upscaler` do preset não foi removido do modelo serializado.
- Na Home, o projeto VODKA não pode cair na rota genérica de inicialização de LARP: há uma guarda no comando e o controle visual é desabilitado. Em outras telas, o botão JOGAR volta a representar a instalação ativa do RunnerAuto, sem herdar acidentalmente a seleção do catálogo.
- **Limitação do ambiente:** não há `cargo`, `rustc` ou `rustfmt` instalado neste ambiente; portanto não foi possível executar `cargo test --locked`, compilar o binário nem formatar com `rustfmt`.
- Antes de distribuir um build, execute no ambiente Windows de desenvolvimento: `cargo fmt --check` e `cargo test --locked`. Depois, faça a validação visual da Home e confira teclado/arraste com movimento reduzido ligado e desligado.
