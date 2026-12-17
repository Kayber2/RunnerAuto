# DLSS e Frame Generation na coluna PERFIL

Vale para LarpCity, LarpCity Neo e Larp AMD. A coluna PERFIL lista somente o que a GPU detectada suporta.

| GPU detectada | Upscaling | Frame Generation |
| --- | --- | --- |
| GeForce RTX 50 ou mais recente (e RTX PRO Blackwell) | DLSS ou FSR | 2x, 3x, 4x, 6x, 8x (DLSS) |
| GeForce RTX 40 (e RTX Ada) | DLSS ou FSR | 2x (DLSS) |
| GeForce RTX 20 e 30 (e Quadro RTX / RTX A) | DLSS ou FSR | 2x (FSR) |
| NVIDIA sem RTX (GTX, GT, MX) | FSR | 2x (FSR) |
| NVIDIA com modelo não reconhecido | DLSS ou FSR | 2x (FSR) |
| AMD Radeon, Intel ou não identificada | FSR | 2x (FSR) |

## Regras de gravação (`settings.ini`, seção `[picture]`)

- `frame_generation`: `off`, `2x`, `3x`, `4x`, `5x`, `6x` ou `8x`. A coluna PERFIL e o editor de preset listam todos os valores do port, em qualquer GPU: o RunnerAuto não limita nada, e a GPU só define os padrões sugeridos dos perfis de desempenho.
- `frame_generator`: acima de 2x é sempre `dlss`; em 2x, preserva `fsr`, `mvfg` ou `ditto` já gravados.
- Ligar Frame Generation sem upscaler ativa DLSS ou FSR (Qualidade), conforme a GPU.
- Um valor gravado que a GPU atual não suporta aparece como “(sem suporte)” até ser trocado.
- Sherex AMD: somente `off` ou `2x` (FSR).

## Limitações

- O RunnerAuto grava a opção; quem a executa é o port. **6x e 8x dependem de o port e a versão instalada aceitarem o valor** — a própria descrição do motor cita 2x a 4x.
- MiniXS, VODKA e JAXE não recebem essa configuração pela integração atual.
- O editor completo de configurações continua listando todos os valores do motor, sem filtrar por GPU.
- Com duas GPUs dedicadas (AMD e NVIDIA) o fabricante fica “não identificado” e o DLSS não é oferecido.

A classificação está em `src/gpu_caps.rs`. Regras de hardware conferidas em 14/12/2026
([NVIDIA DLSS 4.5](https://nvidia.com/en-us/geforce/news/dlss-4-5-dynamic-multi-frame-generation-6x-mode-released)).
