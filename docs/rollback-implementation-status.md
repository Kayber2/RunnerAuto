# Rollback — implementação experimental

- Botão de histórico na coluna VERSÕES da página do instalador para instalações registradas da família Larp (LarpCity, Larp AMD e LarpCity Neo). Não adiciona painel à galeria de ports.
- Modal de seleção, confirmação e restauração; textos novos presentes nos 20 catálogos.
- Atualizações completas/incrementais preparadas fora da árvore ativa; manifesto SHA-256 de snapshots novos; verificação antes de restaurar; preservação dos diretórios e arquivos de usuário conhecidos no fluxo Larp.
- Restauração usa árvore temporária, preserva a versão ativa anterior e tenta recuperação em falhas de renomeação/gravação. Snapshots antigos sem manifesto não aparecem.
- Não é uma funcionalidade validada para produção: faltam recuperação durável após interrupção de energia, política de retenção/limites de espaço e adaptadores para motores CLI. O código Rust e os testes adicionados não foram compilados/executados neste ambiente.
