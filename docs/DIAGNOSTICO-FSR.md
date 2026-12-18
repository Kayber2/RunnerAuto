# Geração de quadros e caminhos das DLLs

Revisão de 18/12/2026. A análise compara o código de inicialização do RunnerAuto com o material disponível dos projetos. Versões anteriores podem usar layouts diferentes.

| Projeto | Evidência consultada | Comportamento |
|---|---|---|
| [Project-Kovak v0.8.0](https://git.gtahub.st/github/wagnur--Project-Kovak/releases) | `engine/renderer/src/ffx.rs`, `desktop/src-tauri/src/process.rs` | O RunnerAuto passa `KOVAK_FSR_PATH`. |
| [VODKA](https://github.com/skuza-oss/vodka) | README e `crates/larp-gpu/src/ffx.rs` | O RunnerAuto passa `LARP_FSR_PATH`. |
| [JAXE](https://git.gtahub.st/MrEikka/jaxe) | `release/jaxe.ps1`, `crates/jaxe-gpu/src/ffx.rs` | O RunnerAuto passa `JAXE_FSR_PATH` a partir da pasta de jaxe.exe. |
| [SHADDER](https://github.com/shadder6/SHADDER) | `shadder-launcher/Program.cs` | O RunnerAuto passa `LARP_FSR_PATH` a partir da pasta do motor. |
| [Sherex AMD](https://github.com/lyrio4148-code/Sherex-AMD) | `.sherex/package/JOGAR-sem-launcher.cmd` | O script já configura `LARP_FSR_PATH`. |
| [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) | `apps/larp/src/play.rs` | O comando play já procura o runtime local. |
| [Larp AMD](https://git.gtahub.st/github/iceboerg00--larp-amd) | `docs/setup-and-quickstart.md` | Os scripts Series S e X configuram o ambiente. |
| LarpCity e LarpCity Neo | `src/ops.rs` do RunnerAuto | O programa chama o script da instalação. Não foi possível confirmar o conteúdo dos scripts nos repositórios externos. |

## Verificação no Windows

1. Compile o RunnerAuto e feche qualquer sessão anterior. Para o Kovak, use **Armazenamento → Preparar dependências** se a pasta fsr estiver incompleta.
2. Selecione FSR e 2x no Kovak. Abra pelo botão **Jogar** e confira o menu F10. A variável deve apontar para a pasta fsr ao lado do executável.
3. Consulte `logs/AMD/Project-Kovak/v0.8.0/runnerauto-kovak-launch.log` na instalação padrão AMD. Procure a última sessão e a linha `KOVAK_FSR_PATH=`. A mensagem `Missing or empty local runtime` identifica arquivos ausentes ou vazios.
4. Se o caminho estiver correto e houver erro de carregamento, confira a versão do pacote, assinatura das DLLs, driver e mensagem do motor. O registro do caminho não comprova que a GPU gerou quadros.

A rotina comum em `src/integrations/graphics_paths.rs` fornece caminhos locais apenas ao processo iniciado. Para os quatro motores diretos, ela também identifica XeSS e DLSS e, quando compatível, Streamline. Sem o carregador local mantém a configuração herdada. A correção não copia bibliotecas entre projetos. No JAXE e no SHADDER o reparo automático existente cobre Direct3D 12. Se faltarem as DLLs FSR, verifique o pacote oficial da versão instalada.
