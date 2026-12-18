# Integrações modulares e execução sem launchers de terceiros

## Regra de execução

O RunnerAuto não deve abrir a interface gráfica dos launchers upstream. Cada integração possui um adaptador isolado; nenhuma falha de runtime pode acionar um launcher gráfico como fallback. Os formatos/configurações são aplicados somente quando documentados e validados.

## Arquitetura

- `src/project_registry.rs`: IDs estáveis, upstream, executável, GPUs e capacidades.
- `src/integrations/mod.rs`: contrato `PortAdapter`, contexto de execução, validação de caminhos, logs, ambiente e criação do processo.
- `src/integrations/<projeto>.rs`: plano de execução e aplicação de configurações do projeto.
- `src/port_bundle.rs`: pacote JSON versionado multiport.

Para adicionar um projeto, criar o adaptador, registrá-lo em `adapter_for` e declarar a integração em `EXTERNAL_PROJECTS`. Não colocar regras específicas novas no `main.rs`, exceto a ligação mínima da interface a recursos declarados no registro.

## Estado dos adaptadores

| Projeto | Executável usado pelo RunnerAuto | Configurações realmente aplicadas | Limites conhecidos |
|---|---|---|---|
| MiniXS | `MiniXS.exe play <game> --series-s/x --fps <n>` | Series S/X, FPS; DLSS por `--dlss <modo>` na NVIDIA | FSR, Frame Generation e modo de janela permanecem no menu F1/F10; o RunnerAuto não envia variáveis não documentadas. |
| VODKA | `vodka.exe run <game> --execute --console series-s/x` | FPS; DLSS em NVIDIA ou FSR em AMD. Frame Generation DLSS no perfil NVIDIA; em Radeon fica desligado conforme orientação upstream | NVIDIA e Radeon RDNA2+ são aceitas. AMD é experimental e só libera releases estáveis v0.7.0+; Intel não é habilitada. |
| JAXE | `jaxe.exe` por adaptador próprio | Perfil Series S/X pelo plano CLI atual | Preset gráfico, upscaling, Frame Generation e modo janela não são editados pelo RunnerAuto. |
| Project-Kovak | `kovak.exe` por adaptador próprio | Execução direta e pastas de dados/cache | AMD upstream é experimental; Intel não habilitada. Opções gráficas sem formato verificável permanecem nativas. |
| SHADDER v10 | `shadder-v10-engine.exe` por adaptador próprio | Abas internas de organização e seleção do runtime | Presets, upscaling, VRAM, iluminação e mods são configurados no menu F10 em jogo; o RunnerAuto não inventa um arquivo de preset. |
| Sherex AMD | `JOGAR-sem-launcher.cmd/.bat` por `cmd.exe` | Perfil Sherex armazenado pelo módulo `sherex_profile` | O pacote é recusado se não incluir o script sem launcher; nenhuma GUI é usada como substituto. |

## GPUs

- MiniXS: AMD e NVIDIA.
- VODKA: NVIDIA e AMD Radeon RDNA2+ experimental; Windows x64 e AVX2 obrigatórios.
- JAXE e Sherex AMD: AMD.
- Project-Kovak: NVIDIA e AMD (AMD experimental).
- SHADDER: AMD e NVIDIA; Intel Arc não é inferida apenas pela presença do backend XeSS.

## Pacotes JSON

O pacote transporta IDs, versão, GPU e presets portáveis. Não contém executáveis, saves, arquivos do jogo ou caminhos absolutos. Itens sem formato portátil entram como metadados nativos. A importação valida a seleção inteira antes de aplicar qualquer alteração.

## Verificação

Os testes unitários estão no código-fonte. Não foi possível executar `cargo test` ou compilar nesta sessão porque `cargo`, `rustc` e `rustfmt` não estão instalados no ambiente. A validação final de comandos requer as releases executáveis upstream; o código-fonte do RunnerAuto não inclui os binários dos projetos.
