# Persistência — reforço de segurança (2026-12-16)

## Alterações

- `save_config` passou a usar a rotina de commit temporário e sincronizado já existente (`save_config_checked`), em vez de sobrescrever diretamente `settings.json`.
- Falhas de gravação passam a ser registradas em stderr; não são mais ignoradas silenciosamente.
- Um `settings.json` existente e inválido bloqueia a gravação, preservando o arquivo para recuperação manual.
- No carregamento, um JSON inválido pode ser recuperado em memória a partir do backup válido mais recente, sem sobrescrever o arquivo original.
- Após gravações bem-sucedidas, os dois backups mais recentes são mantidos para evitar crescimento ilimitado.

## Limitações e testes pendentes

- A rotina de gravação existente usa renomeação de arquivo antigo para backup seguida de renomeação do temporário. Existe uma janela curta sem o nome principal, mitigada pela recuperação via backup. Não foi realizado teste de interrupção forçada durante essa janela.
- Erros são emitidos em stderr, mas ainda não são apresentados em todos os pontos da interface.
- Não foi possível compilar o executável Windows nem executar testes interativos de fechar/reabrir neste ambiente.
- Os arquivos de configuração dos motores (`.ini` e outros) precisam de testes de integração separados; este patch protege o `settings.json` central.
- Não se pode garantir persistência de 100% das opções sem testes funcionais no Windows.

## Roteiro de regressão Windows

1. Faça backup de `%APPDATA%\\RunnerAuto` e `C:\\Games\\RunnerAuto` antes dos testes.
2. Em uma instalação limpa, abra e feche o wizard sem concluir; confirme que nenhuma estrutura de instalação foi criada.
3. Conclua o wizard, altere cada preferência, feche e reabra; compare os valores.
4. Repita com cada motor e cada preset, verificando os arquivos de configuração próprios do motor.
5. Simule permissão negada para a pasta de configuração e verifique o diagnóstico e a integridade do arquivo anterior.
6. Corrompa uma cópia isolada do settings.json; confirme recuperação em memória por backup e preservação do original.
7. Teste múltiplas gravações consecutivas e verifique a retenção dos dois backups mais recentes.
