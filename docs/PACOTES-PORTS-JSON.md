# Pacotes JSON da Biblioteca Local

A Biblioteca Local permite marcar vários projetos e exportar/importar um único pacote JSON. O recurso fica no módulo isolado `src/port_bundle.rs`; a UI apenas seleciona as instalações e encaminha os dados ao módulo e aos adaptadores de preset existentes.

## Conteúdo do pacote

O envelope usa o identificador `runnerauto.installed-ports`, esquema `1`, data RFC 3339 e versão do RunnerAuto. Cada entrada registra o ID upstream estável, nome, versão da release, GPU e a origem responsável pelas configurações.

- Quando o preset é gerenciado pelo RunnerAuto, a entrada leva o preset validado do próprio projeto.
- Quando as opções pertencem ao launcher oficial, a entrada registra apenas identidade, versão e GPU. Ela não inventa nem serializa um formato paralelo de configuração.
- Executáveis, instaladores, saves, credenciais, diretórios e caminhos absolutos locais não fazem parte do pacote.

O pacote aceita até 64 projetos e tem limite de 16 MiB. Campos desconhecidos, versões de esquema não suportadas, entradas duplicadas para o mesmo projeto/release/GPU, metadados inválidos e presets incompatíveis são recusados.

## Importação segura

A importação possui duas fases. Primeiro, o arquivo inteiro é lido e validado; depois, cada entrada é associada a uma instalação local usando ID upstream, nome, release exata e GPU. Não há associação por nome de pasta, correspondência aproximada ou troca entre AMD e NVIDIA. Itens sem correspondência aparecem na prévia e são ignorados. Para adaptadores externos que usam um perfil global compartilhado entre GPUs/instalações, variantes do mesmo projeto precisam carregar payloads idênticos; divergências são recusadas antes de qualquer gravação.

Antes de qualquer escrita, todos os presets aplicáveis são validados novamente e os arquivos que serão alterados são preservados. Os presets externos recebem backup JSON versionado; `settings.ini` recebe cópia anterior. Se uma etapa falhar, o RunnerAuto restaura a configuração em memória e tenta repor os arquivos originais. Os backups permanecem disponíveis para recuperação manual.

A tela de confirmação lista configurações aplicáveis, itens mantidos no launcher oficial e projetos sem correspondência. Cancelar não modifica configurações. Pacotes que contenham somente itens gerenciados pelo launcher oficial não executam escrita externa.

## Integração de novos projetos

`src/project_registry.rs` centraliza identidade, diretório, executável, GPUs suportadas, modo de seleção do jogo, adaptador de configurações e recursos de saves/cache/presets. Para acrescentar um projeto:

1. Adicione o projeto ao enum `HomeProjectCard` e informe seu rótulo e slug.
2. Registre uma entrada única em `EXTERNAL_PROJECTS`, com GPUs confirmadas pelo upstream e recursos realmente implementados.
3. Implemente ou reutilize o adaptador de configuração; use `NativeLauncher` quando o upstream não oferecer interface pública e estável para edição externa.
4. Acrescente validação tipada, identidade estável e testes para o preset, quando o projeto aceitar troca de configurações.
5. Acrescente testes de descoberta, GPU, gerenciamento de arquivos e importação/exportação.

A Biblioteca Local, as ações de gerenciamento e a importação/exportação consultam o registro em vez de manter listas independentes por projeto. A inclusão de uma entrada no registro não prova suporte a Intel Arc: esse backend só deve ser declarado quando a documentação/release do projeto confirmar compatibilidade funcional.
