# Integridade SHA-256 e apoio Ko-fi

## Verificação obrigatória

A partir da 1.3.4 o valor antigo do switch é ignorado. A verificação usa o digest da API ou um manifesto SHA-256 associado ao pacote da mesma release. Nomes devem corresponder exatamente. A comparação ocorre em segundo plano. Um valor incorreto bloqueia a instalação. Um projeto que não disponibiliza SHA-256 gera aviso e permanece sem selo. As atualizações do próprio aplicativo sempre exigem o hash.

No caminho de instalação de pacotes externos sem tag de release, o aplicativo procura um checksum local adjacente. Um arquivo fornecido junto ao pacote só prova a igualdade com essa referência. Vincular uma instalação existente não equivale a importar um arquivo verificado.

## Recibo e limite do selo

`runnerauto-integrity.json` contém a origem, tag da release, nome do asset, digest e instante da validação. O selo apresentado na Home/Instalados indica que o arquivo de origem passou pela comparação no momento da instalação. Ele não monitora alterações posteriores em arquivos extraídos nem substitui uma auditoria de segurança contínua.

## Teste de desenvolvimento

No Windows, execute `cargo check-SHA-256.bat`. O script verifica `cargo check`, os 11 testes do módulo `integrity_tests` e 2 testes do módulo `sha256_preference_tests`. O relatório fica em `check_sha256.log`. Também é possível executar manualmente:

```powershell
cargo test --locked --bin runnerauto integrity_tests -- --nocapture
cargo test --locked --bin runnerauto sha256_preference_tests -- --nocapture
```

Esses testes cobrem parser de hashes, manifestos, cálculo, correspondência, divergência, ausência de checksum, importação manual e migração da preferência antiga.

## Apoio Ko-fi

A aba **Preferências → Apoiar** e o ícone de xícara no cabeçalho abrem <https://ko-fi.com/runnerauto>. A contribuição é voluntária, não oferece arquivos de jogos nem libera recursos exclusivos e destina-se à manutenção do código e da infraestrutura do projeto.
