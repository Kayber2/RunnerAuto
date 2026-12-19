# Histórico de alterações

## [1.1.0] - 2026-12-18

### VODKA RDNA para AMD Radeon

- O catálogo passa a ter dez projetos. O [VODKA RDNA](https://github.com/VGLALALA/vodka-rdna/releases), de VGLALALA, ganhou cartão próprio, filtro AMD e acesso às versões oficiais.
- A instalação prepara o Agility SDK 1.620.2, o FidelityFX, o SDL3 e os shaders de substituição. O pacote neural opcional fica separado.
- O editor permite configurar Series S ou X, resolução, FSR, geração de quadros 2x e limite de FPS.
- A biblioteca mantém instalações, presets, saves, cache e backups do RDNA separados do VODKA original.
- Referências do projeto mostra a média publicada de 41,6 FPS em uma RX 7900 XTX a 1080p, sem geração de quadros.

### Correções

- A rotação dos backups de saves mantém a ordem das cópias quando o relógio repete um horário ou recua. Ao iniciar outra sessão sem mudanças no save, o RunnerAuto reutiliza a última cópia verificada.
- O preset gráfico do VODKA RDNA fica disponível no início e no cabeçalho logo após a instalação, antes da primeira execução.
- O VODKA RDNA reconhece a pasta do jogo salva no RunnerAuto e completa o cadastro do executável ao instalar ou reabrir o aplicativo. Uma pasta válida específica do projeto tem prioridade.

### Compatibilidade

- Windows x64, processador com AVX2 e Radeon RDNA2 ou mais recente. O desempenho varia conforme a versão, o hardware e as configurações.

## [1.0.0] - 2026-12-18

### Lançamento inicial

- Catálogo de nove projetos, seleção por GPU e plataforma, instalação e gerenciamento de versões.
- Biblioteca local com pesquisa, seleção coletiva, presets portáveis e perfis gráficos por motor.
- Recuperação de saves por snapshot, escolha de cache ao trocar de versão e backups separados por GPU, projeto e release.
- Verificação de saves antes, durante e após sessões; relatórios de armazenamento e diagnóstico.
- Atualização automática em segundo plano, manifestos estáticos, cache de metadados e alternativa REST com tratamento de limites.
- Validação SHA-256 de instaladores elegíveis e backup antes da atualização.
- Interface em português, inglês e espanhol, temas, notificações e recursos inteligentes de janela e desempenho.
- Windows x64 e build Linux x86_64 experimental; disponibilidade dos motores depende da plataforma e do hardware.
- Documentação consolidada e distribuição sem relatórios internos de desenvolvimento.
