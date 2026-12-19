# Projetos integrados e compatibilidade

A integração e a disponibilidade dependem das releases publicadas pelos mantenedores upstream. Verifique sempre as notas e os requisitos da versão escolhida.

| Projeto | Compatibilidade integrada | Observações |
|---|---|---|
| LarpCity (`larpcity/larp`) | Windows AMD/NVIDIA; Linux/Proton quando o upstream publicar um pacote correspondente | Edição principal. |
| LarpCity Neo (`larpcity/larpcity-neo`) | Windows AMD/NVIDIA conforme assets publicados | Experimental, instalada separadamente do LarpCity principal. |
| LARP AMD (`iceboerg00/larp-amd`) | AMD Radeon conforme release | Fork independente com seus próprios termos e changelog. |
| [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd/releases) | Windows x64 · AVX2 · Radeon RDNA 2–4 / NVIDIA | Gatewayzero. ZIP oficial com Agility SDK, FSR, XeSS e modelos DLSS. Os recursos dependem da GPU e do driver. |
| MiniXS (`Androtim/MiniXS`) | Windows x64, AMD e NVIDIA | Consulta as releases oficiais e baixa automaticamente o asset `MiniXS.exe`; MiniXS-Launcher é complementar. |
| VODKA (`skuza-oss/vodka`) | Windows x64, NVIDIA ou AMD Radeon RDNA2+ experimental; CPU AVX2 obrigatória | Usa `vodka.exe` e o asset `vodka-win64.zip`; aplica FPS, DLSS em NVIDIA ou FSR em AMD no `settings.ini`. Em AMD, somente releases estáveis v0.7.0+ são listadas. |
| [VODKA RDNA](https://github.com/VGLALALA/vodka-rdna/releases) | Windows x64 · AMD Radeon RDNA2+ · AVX2 | VGLALALA · `vodka-rdna-win64.zip` · FSR · Agility SDK 1.620.2 |
| Sherex AMD (`lyrio4148-code/Sherex-AMD`) | Windows x64, AMD Radeon | Mantém scripts e componentes do pacote upstream. |
| JAXE (`MrEikka/jaxe`, Forgejo) | Windows, AMD Radeon RX 6000 ou mais recente | Executa por CLI; manter os notices do pacote. |
| Project-Kovak (`git.gtahub.st/github/wagnur--Project-Kovak`) | Windows x64, NVIDIA; AMD Radeon experimental | RunnerAuto usa o runtime `kovak.exe`; não abre `kovak-launcher.exe`. Não oferece controles gráficos sem formato verificável. |
| SHADDER v10.0 (`shadder6/SHADDER`) | Windows x64, NVIDIA e AMD | RunnerAuto usa `shadder-v10-engine.exe`; não abre `Shadder.exe`. Os presets avançados são ajustados no menu F10 em jogo. Intel Arc não é habilitada sem confirmação explícita do upstream. |

O RunnerAuto não garante que toda release futura continue compatível. O repositório upstream é a fonte de verdade para requisitos, hashes, limitações e notas de versão.

## Independência e licenças

Cada projeto mantém autor, mantenedor, marca e licença próprios. A licença MIT do RunnerAuto não cobre esses projetos. Consulte `LICENSES/PORTS-AUTORES.md` e mantenha os arquivos `LICENSE`, `NOTICE` e `THIRD-PARTY-NOTICES` recebidos no pacote.

## VODKA RDNA

Escolha AMD e abra VODKA RDNA. Selecione uma [release oficial](https://github.com/VGLALALA/vodka-rdna/releases) com `vodka-rdna-win64.zip`. O RunnerAuto usa `vodka.exe` diretamente. O primeiro preparo requer internet para obter os shaders de substituição do VODKA v0.7.7 e os runtimes com hashes verificados. O SDK fica em `Cache/SDK/AMD/VODKA-RDNA`. O cache de compilação é separado dos shaders de substituição.

A instalação fica em `Ports/AMD/VODKA-RDNA`. O editor usa `Data/AMD/VODKA-RDNA/<versão>/7952987A/settings.ini`. Para começar, experimente FSR em Qualidade e geração de quadros desligada. Para renderização neural em versões compatíveis, extraia manualmente o pacote opcional `vodka-nr-win64.zip` da mesma release ao lado do executável. O editor verifica a presença de `nr/vodka_nr.dll`. O autor indica RX 7000 e RX 9000 para esse recurso.
