# Referências de benchmark — RunnerAuto

## Fonte atual: manual e embutida

**Arquivo histórico.** Desde a revisão 1.3.4, a seção foi removida de Hardware. O catálogo `data/benchmarks.json` permanece no repositório para consulta e testes. Para medições locais, consulte [Monitor de desempenho](MONITOR-1.3.4.md). O restante deste documento descreve o comportamento das versões anteriores.

Para atualizar os dados manualmente:

1. Edite `data/benchmarks.json` no código-fonte.
2. Preserve um objeto por projeto e mantenha o nome igual ao cartão do catálogo (a comparação não diferencia maiúsculas/minúsculas).
3. Preencha os campos com números ou texto. Use `N/A` quando a informação não estiver disponível; faixas, unidades e observações de memória devem permanecer como texto.
4. Valide o arquivo como JSON e gere uma nova build do RunnerAuto.

## Esquema

```json
[
  {
    "name": "Nome do projeto",
    "avgFps": 30.5,
    "stability": 90,
    "graphics": 95,
    "story": "N/A",
    "memory": {
      "vram": "8 GB",
      "ram": "16 GB"
    }
  }
]
```

`avgFps`, `stability`, `graphics` e `story` aceitam número ou texto (`N/A`, por exemplo). `memory.vram` e `memory.ram` são textos para preservar faixas, unidades e combinações numéricas. A interface mostra os valores como cadastrados, sem acrescentar qualificadores; por exemplo, `11.7 GB + 4.5 GB` e `12.4 GB / 14.7 GB`.

## Preparação para uma API futura

`src/benchmarks.rs` centraliza as estruturas `ProjectBenchmark` / `BenchmarkMemory` e expõe `parse_catalog(json)`. Esse parser não depende da origem do conteúdo: uma integração futura poderá buscar uma resposta HTTP, validar tamanho/status e passar o corpo JSON ao mesmo parser. A interface continuará consumindo o mesmo modelo.

Atualmente não há consulta de benchmark pela rede nem atualização automática. Isso é intencional: os valores são mantidos manualmente em `data/benchmarks.json` até existir uma API oficial/definida.

## Interpretação

Os valores exibidos são referências declaradas para os projetos, não telemetria do hardware do usuário e não um teste executado pelo RunnerAuto. O aplicativo preserva os valores recebidos sem inferir metodologia adicional para estabilidade, gráficos ou história.

## Atualização do catálogo

A base original incluía nove projetos. A versão 1.1.0 acrescenta o VODKA RDNA. Campos opcionais `playability` (número ou texto) e `version` (texto) são aceitos pelo parser; o HUD existente não foi redesenhado. Os tokens inválidos `93%` e `95%` foram normalizados para números 93 e 95.

## VODKA RDNA

O [ensaio publicado por VGLALALA](https://git.gtahub.st/github/VGLALALA--vodka-rdna/src/branch/main/README.md) em 11/12/2026 registrou 41,1, 41,1 e 42,5 FPS em três rodadas de 120 segundos. A média foi 41,6 FPS. O sistema usou RX 7900 XTX, Ryzen 7 9800X3D e 32 GB de RAM. O perfil Series X rodou a 1920 × 1080, com ray tracing, limite de 60 FPS, cache aquecido, sem upscaling e sem geração de quadros. A memória instalada não indica consumo do processo. Os campos sem medição ficam como N/A.

## Larp Zer0 AMD

O limite de 30 FPS no pacote de Gatewayzero é uma configuração de execução. A média, a estabilidade, a qualidade, a progressão e o consumo de memória permanecem em N/A até haver medições verificáveis.
