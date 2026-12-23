# RunnerAuto 1.3.3 — dependências no Windows x64

Verificação de 19/12/2026. A tabela cobre os pacotes estáveis consultados. O número do SDK vem da exportação D3D12SDKVersion do motor. A coluna XeSS-FG indica que o projeto tem um caminho de geração de quadros identificável. O simples uso de XeSS para aumentar a resolução não foi considerado evidência. A execução depende da placa, do driver e da versão instalada.

| Projeto | Versão consultada | Agility SDK | XeSS-FG | Evidência |
|---|---|---:|---|---|
| [LarpCity](https://git.larpcity.xyz/larpcity/larp) | [v1.3.1](https://git.larpcity.xyz/larpcity/larp/releases/tag/v1.3.1) | 620 | Sem opção confirmada | settings.rs, opções de geração |
| [LarpCity Neo](https://git.larpcity.xyz/larpcity/larpcity-neo) | [neo-t13](https://git.larpcity.xyz/larpcity/larpcity-neo/releases/tag/neo-t13) | 620 | Sem opção confirmada | src/game/settings.cpp, opções de geração |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd) | [v1.0.1](https://github.com/Gatewayzero/larp-zer0-amd/releases/tag/v1.0.1) | 620 | Sim | start.ps1 e bibliotecas Intel |
| [Larp AMD](https://git.gtahub.st/github/iceboerg00--larp-amd) | [amd-4.7.4](https://git.gtahub.st/github/iceboerg00--larp-amd/releases/tag/amd-4.7.4) | 620 | Sim | settings.rs e bin/launch2.ps1 |
| [Clancy](https://github.com/ka1qux/clancy-larp) | [v1.10.0](https://github.com/ka1qux/clancy-larp/releases/tag/v1.10.0) | 620 | Sim | docs/environment-variables.md, CLANCY_XESS_FG=2 |
| [Radeon City](https://github.com/Motatech2009/RadeonCity) | [v0.6.0](https://github.com/Motatech2009/RadeonCity/releases/tag/v0.6.0) | 621 | Sim | RUNTIME/vodka-radeoncity-0.6.1.exe, LARP_XESS_FG e mensagens de geração |
| [MiniXS](https://git.gtahub.st/github/Androtim--MiniVI) | [v2.2.1](https://git.gtahub.st/github/Androtim--MiniVI/releases/tag/v2.2.1) | 620 | Sem opção confirmada | crates/larp-game/src/settings.rs |
| [VODKA](https://github.com/skuza-oss/vodka) | [v0.8.1](https://github.com/skuza-oss/vodka/releases/tag/v0.8.1) | 620 | Sim | settings.rs, frame_generator |
| [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna) | [v1.4.2](https://git.gtahub.st/github/VGLALALA--vodka-rdna/releases/tag/v1.4.2) | 620 | Sim | settings.rs, frame_generator |
| [Sherex AMD](https://github.com/lyrio4148-code/Sherex-AMD) | [2.5.28](https://github.com/lyrio4148-code/Sherex-AMD/releases/tag/2.5.28) | 621 | Sim | settings.rs e DLLs Intel |
| [JAXE](https://git.gtahub.st/MrEikka/jaxe) | [v2026.12.18.16](https://git.gtahub.st/MrEikka/jaxe/releases/tag/v2026.12.18.16) | 621 | Sim | jaxe.ps1, settings.rs e xefg.rs, JAXE_XESS_FG=2 |
| [Project-Kovak](https://git.gtahub.st/github/wagnur--Project-Kovak) | [v0.8.0](https://git.gtahub.st/github/wagnur--Project-Kovak/releases/tag/v0.8.0) | 620 | Sim | engine/title/src/settings.rs |
| [SHADDER](https://github.com/shadder6/SHADDER) | [v11.5](https://github.com/shadder6/SHADDER/releases/tag/v11.5) | 620 | Sim | settings.rs e DLLs Intel |

## Reparar uma instalação

Feche o jogo e escolha **Instalados → Reparar dependências** no cartão. É necessário ter uma instalação gerenciada no Windows, com GPU identificada. Pastas vinculadas ficam fora do reparo. A janela acompanha cada componente. Acesse o arquivo runnerauto-runtime-preparation.log na pasta de logs do projeto para investigar falhas.

O RunnerAuto verifica o SDK do executável e os hashes das DLLs previstas em src/integrations/runtimes.rs e scripts/runtime-prep. O conjunto depende do projeto e da GPU. Inclui D3D12 e FSR, além de SDL3, DLSS, Streamline e Intel XeSS quando previstos. Os arquivos ausentes ou divergentes podem exigir internet e PowerShell. Um SDK diferente do previsto interrompe a preparação. Os arquivos de save e presets ficam fora dessa operação. Se faltar o executável do motor, reinstale o projeto.

O pacote do JAXE analisado não incluía o conjunto Intel completo. O RunnerAuto prepara as DLLs e usa o modo xess 2x com a geração convencional desligada para evitar duas rotas simultâneas. Clancy também recebe uma variável específica. Para Radeon City a evidência é do binário distribuído, com confiança menor que uma execução no hardware.

## Validação

Os pacotes foram inspecionados sem executar os motores. Os downloads de referência dos manifestos foram verificados por SHA-256. O teste windows_release_layouts usa RUNNERAUTO_FIXTURES e espera os arquivos abaixo. Os demais testes de pacotes indicam seus próprios arquivos no código e também usam RUNNERAUTO_ZER0_FIXTURES. Os arquivos de terceiros não estão incluídos.

```text
MiniXS.exe
v0.8.1/vodka-win64.zip
v1.4.2/vodka-rdna-win64.zip
Sherex-AMD-2.5.28-win64.zip
jaxe-v2026.12.18.16.zip
kovak-win64.zip
SHADDER-v11.5-Windows.zip
```

### SHA-256 dos pacotes analisados

```text
LarpCity  cc0a6fc2a5e7551d432a38a36b60c4f24f2aca9f9630ce2b7064aab55f50fa50
LarpCity Neo  e1796e1663ce10a6c74f608e41871666000c7518f460d526f929774c3843778e
Larp Zer0 AMD  44aad6647eed77a5205cdbf02da12d2572fe2797462043e69825961cc566aa58
Larp AMD  1772b62d63a89a7c2e8fe85d65cc4e100f298ec2b8088d387006bc4c9e9ed1f8
Clancy  65cb7b1b3cd9cc69a6ce540bacc11ff5fef71fd8621d9a3d860d4b33b7d373ea
Radeon City  a27e7839dae0e75b990be8ddc19cc98d107e50f9f9cf01feedb9af1365f4fef3
MiniXS  4b449af4ed1ec949a95cc10d3236e14208c269f391ff5dd54030f4c98e47e584
VODKA  e12bd35aa927ef22825e6ae130b85f83de66baf06bf6e869c755f0d3662de040
VODKA RDNA  0e1db53d40d2387439790892173f18acefb10cf8129b2a948c064a3f1a0ed4d1
Sherex AMD  dcb5388e2999ce4a3df2cf6da3d2ab4a8e2029ad244e8b0a176092aec5370226
JAXE  56086ef863e5b0199a7b2f24f812133b26033c2a37906509aacdad9342a3ed90
Project-Kovak  afd3f71b446390a0e42800575c296c38af9160c1aa26a769d9fda8ef4260cf03
SHADDER  e719aaae8833d30d24d3777ad12e12ec24653ea2302bc0951d3aed29cbc6912c
```
