# Atualização do RunnerAuto

A verificação automática ocorre na inicialização e volta a ocorrer após 15 minutos quando o aplicativo está ocioso e sem atualização pendente. Apenas ofertas de uma versão mais nova podem ser reaproveitadas por até 15 minutos. A página Sobre ignora o cache local, solicita a revalidação dos manifestos e consulta a API oficial. Respostas 403/429 da API continuam impondo uma espera. A verificação automática também consulta a API quando os manifestos não encontram uma versão superior. Entre respostas válidas, prevalece a maior versão estável. A consulta dos projetos é independente.

O manifesto `update.json` usa `schema_version: 1`, `tag_name`, `prerelease`, `published_at` e `assets` com nome, URL, tamanho e digest SHA-256. O publicador só gera o manifesto após confirmar a release e seus assets. O atualizador seleciona instaladores Windows elegíveis, valida integridade e prepara backup antes da execução interativa. Não instala automaticamente nem oferece downgrade automático.

## Publicação e recuperação

Execute os testes e builds antes de publicar. Confira o manifesto no branch main e no GitHub Pages, a versão e os hashes dos assets. Teste a notificação, o download e a instalação em ambiente Windows. Uma versão numericamente inferior exige instalação manual; preserve os dados e, se houver cache de atualização de uma publicação anterior, feche o aplicativo e remova somente `app-update-cache.json` da pasta de configuração antes de testar novamente.

## Diagnóstico no Windows

Na versão 1.1.0 ou 1.2.0, se o aplicativo exibir “Versão atualizada” logo após publicar uma release, encerre-o também na bandeja. Em `%APPDATA%\RunnerAuto\RunnerAuto\config`, renomeie somente `app-update-cache.json` para `app-update-cache.json.bak` e abra o aplicativo. A versão 1.2.1 permite uma nova consulta em Sobre sem esse procedimento.

Em `updates/runnerauto-update-*/install.log`, o código 0 indica que o instalador terminou sem relatar erro. Confira a versão em Sobre após reiniciar. A partir do atualizador da versão 1.2.1, o cabeçalho identifica o horário, a versão do aplicativo que iniciou a instalação, a tag de destino e o SHA-256 do pacote.
