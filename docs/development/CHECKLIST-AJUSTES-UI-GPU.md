# Checklist — ajustes de UI e GPU (14/12/2026)

## Concluído nesta rodada
- [x] Sobre: cards legais sem barra de rolagem horizontal (4, 2 ou 1 colunas conforme a largura)
- [x] Sobre: selo `v1.0.0` e `MIT License` menores, com 24 px de altura (igual ao ícone do GitHub)
- [x] Sobre: `MIT License` abre `LICENSE.md` no repositório
- [x] Sobre: Criador do projeto e Estilo visual dentro do card do RunnerAuto, alinhados à direita
- [x] Imagem de fundo: pré-visualização do recorte usado na janela, com o overlay aplicado
- [x] Imagem de fundo: texto informativo reduzido (formatos, resolução recomendada, corte)
- [x] Frame Generation: 2x, 3x, 4x, 5x, 6x e 8x em qualquer GPU (o app não limita; o projeto decide)
- [x] Coluna PERFIL e editor de preset sem filtro por marca/geração da GPU (DLSS e todos os multiplicadores sempre listados)
- [x] Outras versões e Preset gráfico: seletor no padrão do app (rótulo + pílula)
- [x] Botão "Abrir pasta" ao lado de "Pasta do Game" (abre a pasta do projeto)
- [x] Testes das regras de GPU e das opções do editor

## Pendente (precisa de hardware/ambiente real)
- [ ] Testar no Windows com GPU real
- [ ] Confirmar no jogo que o projeto aplica 6x e 8x
- [ ] Publicar `LICENSE.md` na branch `main` do repositório (o selo MIT aponta para ele)
- [ ] Rodar `tools/audit_licenses.py` (dependência `resvg`)
