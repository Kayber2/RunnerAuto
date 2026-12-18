# Atualização do RunnerAuto

A verificação ocorre em segundo plano ao iniciar e pode ser solicitada na página Sobre. `src/app_update.rs` consulta os manifestos estáticos do GitHub Pages e GitHub Raw; a API REST é alternativa quando nenhum manifesto válido é encontrado. O cache persistente `app-update-cache.json` reutiliza metadados válidos por uma hora. Respostas 403/429 da API estabelecem um período de espera. A consulta de releases dos projetos é independente e ainda pode consumir a cota REST.

O manifesto `update.json` usa `schema_version: 1`, `tag_name`, `prerelease`, `published_at` e `assets` com nome, URL, tamanho e digest SHA-256. O publicador só gera o manifesto após confirmar a release e seus assets. O atualizador seleciona instaladores Windows elegíveis, valida integridade e prepara backup antes da execução interativa. Não instala automaticamente nem oferece downgrade automático.

## Publicação e recuperação

Execute os testes e builds antes de publicar. Confira o manifesto no branch main e no GitHub Pages, a versão e os hashes dos assets. Teste a notificação, o download e a instalação em ambiente Windows. Uma versão numericamente inferior exige instalação manual; preserve os dados e, se houver cache de atualização de uma publicação anterior, feche o aplicativo e remova somente `app-update-cache.json` da pasta de configuração antes de testar novamente.
