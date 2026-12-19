# Presets portáveis por projeto

O RunnerAuto oferece exportação e importação de presets JSON por projeto na **Biblioteca Local**.

## Operações

- **Exportar preset JSON** grava um arquivo escolhido pelo usuário.
- **Importar preset JSON** lê e valida o arquivo, apresenta uma confirmação com nome, ID e release do projeto e só aplica depois da confirmação explícita.

## Identidade e compatibilidade

Cada documento usa o identificador `runnerauto.port-preset`, versão de esquema `2` (a importação também aceita documentos legados de esquema `1`), e contém a identidade do projeto: ID upstream, nome do projeto e versão exata da release. A importação exige correspondência exata dos três campos com a instalação selecionada. Não há importação cruzada entre projetos ou versões de release.

O documento também registra a versão do RunnerAuto e a data RFC 3339 da exportação. O tamanho máximo é 2 MiB. O esquema `2` acrescenta grupos e contagens por categoria ao preset LARP; documentos legados de esquema `1` continuam aceitos. Campos desconhecidos são recusados no envelope e nos payloads tipados; as opções conhecidas são validadas contra os valores aceitos pelo RunnerAuto. Opções personalizadas do INI são limitadas a nomes de seção/chave seguros e valores sem controles ou quebras de linha antes de qualquer gravação.

## Escopo dos dados

O JSON inclui somente opções suportadas pelo sistema de preset do projeto. Ele não inclui executáveis, saves, diretórios locais, caminhos de jogos, credenciais ou arquivos originais do jogo.

- LarpCity, LarpCity Neo, Larp AMD e Larp Zer0 AMD: todas as opções catalogadas pelo Editor de Configurações, inclusive `borderless` (modo janela), `frame_generation`, `frame_generator`, `frame_rate` (limite de FPS), `upscaler`, `upscaler_mode`, `upscaler_sharpening` e as opções de controles, HUD, memória, quadros, qualidade, sombras e texturas. Também são incluídas as opções personalizadas desconhecidas que já constam no `settings.ini`; cada item recebe sua categoria e o JSON inclui a contagem por categoria. Caminhos locais, como diretório de cache personalizado, são omitidos ou redefinidos para o padrão.
- MiniXS e VODKA: perfil de motor mantido pelo RunnerAuto (console, upscaler e limite de FPS).
- Sherex AMD: opções gráficas reconhecidas do perfil Sherex.
- JAXE: seletor de perfil Series S/X atualmente exposto pelo RunnerAuto.

## Proteção durante a importação

O `settings.ini` LARP é copiado para um backup versionado antes da alteração quando já existe. Para projetos externos, o preset atual é exportado para `Documentos/RunnerAuto/Presets/Backups` antes de aplicar o novo, com fallback para `RunnerAuto/Backups/Presets`. Se o backup obrigatório falhar, a importação é interrompida.

Após a validação, a UI pede confirmação antes de sobrescrever as opções. Cancelar não modifica nenhuma configuração. O resultado ou a falha aparece no toast e na central de notificações do RunnerAuto.


## Pacotes de múltiplos projetos

Para marcar vários cartões da Biblioteca Local e exportar/importar um único arquivo, consulte [Pacotes JSON da Biblioteca Local](PACOTES-PORTS-JSON.md). O pacote multiport usa envelope separado (`runnerauto.installed-ports`, esquema 1) e incorpora os presets individuais somente quando o RunnerAuto é responsável por suas configurações.
