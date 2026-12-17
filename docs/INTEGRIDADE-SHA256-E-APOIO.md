# Integridade SHA-256 e apoio Ko-fi

## Preferência automática

A validação fica em **Preferências → Comportamento → Validação automática SHA-256**. O switch vem ativado por padrão e seu valor é salvo no `settings.json` do RunnerAuto. Configurações antigas que ainda não possuem o campo também carregam com a opção ativada.

Com a preferência ativada, o aplicativo tenta obter um digest SHA-256 da API oficial de releases (GitHub/Forgejo) ou de um arquivo de checksum/manifesto publicado na mesma release. O pacote é lido em blocos de 1 MiB e seu hash é calculado com a crate `sha2`, numa thread de instalação separada da interface egui.

- **Hash correspondente:** a instalação prossegue e um recibo `runnerauto-integrity.json` é gravado na instalação.
- **Hash divergente:** a instalação é abortada; o pacote baixado não é mantido como instalável.
- **Sem SHA-256 oficial utilizável:** o aplicativo informa durante a instalação e registra um aviso na central de notificações. A instalação continua, mas não recebe recibo nem selo SHA-256 verificado.
- **Preferência desativada:** a comparação é ignorada; a instalação termina sem recibo/selo.

A ausência de um hash não significa que o pacote foi validado. O usuário deve preferir downloads originados nas páginas/repositórios oficiais do projeto.

## Importações manuais

Quando o usuário seleciona um executável ou ZIP local, o RunnerAuto procura um sidecar adjacente (por exemplo, `<arquivo>.sha256`) ou um manifesto conhecido (`SHA256SUMS`, `checksums.txt` etc.). Se o hash corresponder, a instalação recebe um recibo; se não existir checksum, surge um aviso e a importação continua sem selo; se o valor divergir, a importação é bloqueada enquanto a preferência estiver ativa.


## Recibo e limite do selo

`runnerauto-integrity.json` contém a origem, tag da release, nome do asset, digest e instante da validação. O selo apresentado na Home/Instalados indica que o arquivo de origem passou pela comparação no momento da instalação. Ele não monitora alterações posteriores em arquivos extraídos nem substitui uma auditoria de segurança contínua.

## Teste de desenvolvimento

No Windows, execute `cargo check-SHA-256.bat`. O script verifica `cargo check`, os 10 testes do módulo `integrity_tests` e 2 testes do módulo `sha256_preference_tests`. O relatório fica em `check_sha256.log`. Também é possível executar manualmente:

```powershell
cargo test --locked --bin runnerauto integrity_tests -- --nocapture
cargo test --locked --bin runnerauto sha256_preference_tests -- --nocapture
```

Esses testes cobrem parser de hashes, manifestos, cálculo, correspondência, divergência, ausência de checksum, importação manual e persistência do switch.

## Apoio Ko-fi

A aba **Preferências → Apoiar** e o ícone de xícara no cabeçalho abrem <https://ko-fi.com/runnerauto>. A contribuição é voluntária, não oferece arquivos de jogos nem libera recursos exclusivos e destina-se à manutenção do código e da infraestrutura do projeto.
