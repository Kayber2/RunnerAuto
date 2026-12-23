# RunnerAuto 1.3.9 — validação da revisão de interface

## Escopo

- Tema: fundo OLED, contorno Windows, paleta dos controles e tratamento do fundo das capas de Instalados. O conteúdo dos arquivos de arte é preservado.
- Jogar: mesma geometria nos estados disponível e bloqueado; sem ação de clique nem brilho verde quando bloqueado.
- Histórico: gráfico de até 12 sessões recentes conforme largura, lista completa em ordem decrescente de data; seleção usada pelo compartilhamento.
- Comparar: referência A, sessão B, diferenças B−A e percentual em relação a A (quando A é positivo). As métricas ausentes não contam como empate. Alterações de hardware e parâmetros continuam sinalizadas.
- PNG: página de 1600×900, opções de tema, prévia por página, até 16 sessões empilhadas; CSV, JSON, texto e captura preservados. Hardware permanece opcional. Fontes locais Space Grotesk, Space Mono e Doto, com inspiração nas diretrizes abertas Nothing Design (https://github.com/dominikmartn/nothing-design-skill).
- Frametime: a captura reutiliza os picos reais em intervalos de 100 ms já usados pelo monitor ao vivo. A série armazenada cobre os últimos 31,5 segundos observados (até 316 pontos); lacunas não são interpoladas. Arquivos antigos ou fontes sem a série apresentam a ausência de curva. O formato anterior de exportação JSON/CSV e o cálculo das métricas permanecem compatíveis.

## Validações executadas

| Verificação | Resultado |
| --- | --- |
| scripts/i18n_sync.py | Aprovada (2212 chaves por idioma) |
| scripts/i18n_validate.py --strict | Aprovada |
| scripts/audit_install_processing_i18n.py | Aprovada |
| scripts/audit_requested_localization.py --strict | Aprovada |
| scripts/localization/apply_preset_descriptions.py | Aprovada |
| scripts/audit_performance_profiles_i18n.py | Aprovada |
| scripts/audit_smart_game_mode_i18n.py | Aprovada |
| cargo check / cargo test | Não executados: cargo e rustc indisponíveis no ambiente |
| Inspeção visual da aplicação compilada no Windows e Linux | Não executada |

## Testes automatizados adicionados

- `header_play_keeps_same_geometry_when_disabled`: duas larguras, três idiomas e os dois temas.
- `frametime_tail_is_measured_and_bounded`: amostras limitadas, pico real e leitura de métricas antigas.
- `redesigned_pages_handle_multiple_widths_themes_and_locales`: renderização do Histórico e Comparar em quatro larguras e com ambos os temas e os três idiomas.
- `thresholds_and_exports`: dimensões do PNG, fundo correto, múltiplas sessões, igualdade da página exportada e da prévia, preservação de filtros de privacidade.

Para validar localmente com Rust instalado: `cargo check --locked` e `cargo test --locked`. A barra de título Linux é desenhada pelo gerenciador de janelas/compositor, portanto a cor final das decorações externas depende do ambiente gráfico; o aplicativo envia a preferência de tema via egui. No Windows a cor da barra e do contorno é solicitada ao DWM com fallback já existente para builds anteriores.
