# RunnerAuto 1.0.0 — reforço incremental de segurança

## Alteração nesta entrega

- `src/main.rs`: extração ZIP agora verifica todas as entradas antes de criar arquivos; rejeita nomes inválidos, duplicatas, links simbólicos, excesso de entradas, arquivos individuais excessivos e conteúdo total acima de 30 GB.
- Durante a extração, diretórios pais são canonicalizados para bloquear redirecionamentos para fora do destino; arquivos são criados com `create_new`, sem sobrescrever arquivos existentes; os bytes extraídos são comparados com o tamanho declarado.
- As regras de download, inicialização, localização, configuração de motores e `CHANGELOG.md` foram preservadas.

## Limitações / verificações obrigatórias

- Esta é uma correção pontual, **não** uma certificação de 100% do aplicativo.
- O ambiente de edição não dispõe de `cargo`/`rustc` ou Windows: `cargo check`, `cargo test`, `cargo clippy` e testes de interface **não foram executados**.
- A política de `create_new` pressupõe extração em diretório de staging vazio. Confirmar esse contrato em todos os fluxos de instalação antes de distribuir.
- Testar ZIP legítimo de cada projeto, ZIP com caminho externo, links simbólicos, caminhos duplicados, interrupção, atualizações, salvamento de presets e wizard inicial.
- A revisão anterior identificou pontos adicionais ainda não resolvidos: mensagens visuais de erro de persistência, recuperação do JSON corrompido, hashes autenticados por origem e testes de reabertura no Windows.
