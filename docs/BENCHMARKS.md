# Referências de benchmark — RunnerAuto

## Fonte atual: manual e embutida

A coluna **HARDWARE → REFERÊNCIAS DO PROJETO** é alimentada por `data/benchmarks.json`. O arquivo é incluído no executável por `include_str!` em `src/benchmarks.rs`; ele não precisa ser copiado ao lado do `.exe`.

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

Os nove projetos foram atualizados conforme o arquivo fornecido. Campos opcionais `playability` (número ou texto) e `version` (texto) são aceitos pelo parser; o HUD existente não foi redesenhado. Os tokens inválidos `93%` e `95%` foram normalizados para números 93 e 95.
