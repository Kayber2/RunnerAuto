# Revisão de privacidade, mídia e licenças — RunnerAuto 1.3.9

**Data:** 23 de dezembro de 2026  
**Escopo:** source `RunnerAuto-1.3.9-Source.zip` recebido para revisão.  
**Nota:** esta é uma revisão técnica do conteúdo do pacote, não uma certificação jurídica nem uma auditoria de segurança independente.

## Alterações feitas

- `assets/import-save.gif`: a demonstração mostrava um caminho local com nome de usuário e o identificador de um perfil no seletor de pastas. O caminho do modal foi substituído por `C:\Games\Example\data\Profile\saves`; o identificador exibido no breadcrumb, na busca e no campo de seleção foi generalizado como `Profile`.
- A animação `assets/import-save.gif` mantém 149 quadros, 1100 × 768 pixels e duração total de 16.550 ms. A sequência e o loop foram preservados.
- `build_windows.log` e `build_cargo_output.log`: o segmento de caminho local com o nome de usuário foi substituído por `%USERPROFILE%`. Os arquivos de log foram mantidos.
- `src/main.rs`: o teste `responsive_header_layout` agora verifica a presença do rótulo visual completo em 1920 px. Em larguras menores, o cabeçalho pode selecionar intencionalmente a navegação compacta por ícones; `compact_nav` mantém o rótulo via `WidgetInfo` e dica de ponteiro. O teste não foi desativado.
- `src/main.rs`: o peso de traço foi declarado como `1.0_f32`, eliminando o aviso de inferência futura observado no log anterior.
- Conferida a implementação compartilhada de `hero_art`: no tema claro, o palco grafite fica limitado à área de cada ilustração; o bitmap original não tem o brilho convertido em transparência e os textos continuam sobre a superfície clara. O mesmo componente atende todos os projetos com arte hero.
- As traduções inline foram alinhadas às entradas autoritativas dos catálogos; quatro chaves usadas pela Home foram adicionadas aos módulos locais e o catálogo agregado foi regenerado.

Nenhum documento ou arquivo original foi removido.

## Inventário visual e metadados

- Foram inventariados 114 arquivos de imagem/animação entre `assets/` e `docs/`, incluindo os três GIFs de demonstração e as capturas de interface/documentação.
- As 34 artes em `assets/cards/art/` foram inspecionadas visualmente em conjunto. As capturas de Benchmarks e Instalados foram verificadas visualmente como material de demonstração/documentação; os caminhos apresentados são exemplos genéricos, não caminhos de usuário.
- Os GIFs `assets/demo.gif`, `assets/smart-presets.gif` e `assets/import-save.gif` foram revisados visualmente. Após a alteração, o GIF de importação não exibe o caminho do usuário nem o identificador pessoal do diretório de perfil.
- `assets/cards/art/larp_more_better.webp` e `assets/cards/art/victory_bogdy.webp` contêm metadados EXIF de software (`Picasa`), orientação, dimensões e identificadores opacos de imagem. A leitura não revelou GPS, coordenadas, nome de usuário ou data/localização pessoal. Os metadados foram mantidos porque não continham informação pessoal identificável evidente.
- O identificador `7952987A` permanece no código e na documentação técnica como identificador do título/perfil esperado pela integração de saves. Ele não é o caminho pessoal removido do GIF.
- A varredura textual não encontrou token de acesso, chave privada ou credencial em claro nos arquivos de texto examinados. Isso não substitui um scanner de segredos em todo o histórico Git nem análise de binários.

## Licenças e procedência

- O repositório contém textos de licença para as fontes incluídas e para PresentMon, além de `LICENSES/PORTS-AUTORES.md` com créditos, links e referências de licenças dos motores externos.
- A documentação identifica Larp More Better como GPL-3.0-or-later e Victory Bogdy como GPL-3.0 para o código dos respectivos motores; os pacotes externos são baixados separadamente e devem preservar seus próprios `LICENSE`, `NOTICE` e avisos de terceiros.
- **Pendência importante:** não foi localizada, neste source, uma atribuição/licença individual para cada arte em `assets/cards/art/` (34 arquivos). A licença do código do RunnerAuto, Larp More Better ou Victory Bogdy não deve ser presumida como licença dessas ilustrações. Antes de redistribuir publicamente as artes, registre o autor/procedência e a autorização/licença de cada conjunto, ou substitua as imagens sem procedência comprovada por arte com licença documentada.
- A auditoria automática de dependências Rust depende do cache local do Cargo. Este ambiente não possui o cache das crates e não permite confirmar todos os textos legais de dependências. No ambiente de publicação, execute `cargo fetch --locked` e depois `python tools/audit_licenses.py`; revise o relatório `LICENSES/DEPENDENCIAS-NAO-LOCALIZADAS.md` antes de montar a distribuição. O relatório existente foi preservado.

## Estado dos testes

Os validadores Python de localização foram executados após as alterações: 2.216 entradas em cada idioma; 950 chaves `tr()` sem conflitos ou lacunas; zero notificações brutas candidatas; zero inconsistências entre catálogos modulares e agregado. Os módulos de instalação, perfis, Smart Game Mode e docking também passaram. `scripts/test_translation_audit.py` passou após a correção das divergências preexistentes.

O log fornecido anteriormente registra 433 testes Rust aprovados, um teste com falha (`responsive_header_layout`) e sete testes ignorados. A falha estava vinculada à expectativa de rótulo visível no ponto em que o cabeçalho pode trocar para navegação compacta por ícones.

A alteração do teste e do literal `f32` foi feita no source. **Não foi possível executar `cargo test` ou `cargo check` nesta sessão porque `cargo` e `rustc` não estão instalados no ambiente de revisão.** Portanto, o resultado pós-correção precisa ser confirmado no ambiente Windows/Linux do projeto antes da publicação.

## Recomendação de liberação

Não publicar um novo instalador/Release até que:

1. `cargo test` e `cargo check --locked` passem no ambiente de build;
2. a auditoria de licenças das crates seja repetida com o cache Cargo preenchido;
3. seja documentada a procedência/licença das 34 artes de projeto em `assets/cards/art/`.

A auditoria automática sem alertas, isoladamente, não certifica privacidade nem direitos de distribuição.
