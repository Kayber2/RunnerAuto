# Integração VODKA — RunnerAuto

## Compatibilidade de GPU

O VODKA oferece suporte a **NVIDIA** e **AMD Radeon RDNA 2+**. No RunnerAuto, NVIDIA usa DLSS; Radeon usa FSR e é classificada como experimental pelo upstream. Em AMD, o catálogo libera apenas releases estáveis v0.7.0 ou posteriores e a detecção do modelo precisa confirmar RDNA 2 ou mais recente. Intel não é habilitada. Windows x64 e CPU com AVX2 são obrigatórios.

## Execução e configurações

- Execução sem GUI: `vodka.exe run <game_scarlett_master.exe> --execute --console series-s/x`.
- Dados e cache são isolados pelos diretórios `LARP_DATA_DIR` e `LARP_CACHE_DIR`.
- O adaptador atualiza `data/7952987A/settings.ini` de forma preservadora, aplicando FPS e o provider de upscaling correspondente à GPU: `dlss` em NVIDIA e `fsr` em AMD. As demais chaves são mantidas.
- Frame Generation DLSS é exposto no perfil NVIDIA. Em Radeon RDNA 2+ (suporte experimental), o RunnerAuto remove um `frame_generator` antigo e mantém `frame_generation = off`, seguindo a recomendação da release v0.7.5 de iniciar com Frame Generation desligado.

## Integridade

O arquivo anterior é preservado antes da troca. A atualização usa arquivo temporário e rollback se a publicação falhar. Se o `settings.ini` estiver ilegível, a execução é interrompida sem substituí-lo.

## Upstream

Código e releases: https://github.com/skuza-oss/vodka/releases. Espelho Forgejo: https://git.gtahub.st/github/skuza-oss--vodka/releases. Consulte a documentação e notas de cada release antes de atualizar a integração.
