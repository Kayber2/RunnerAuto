# Refinamento da interface — Apoiar, referências e versões

## Apoiar

A aba usa toda a largura horizontal disponível (a limitação de largura aplicada às demais preferências é ignorada nesta aba). O botão e o atalho no cabeçalho chamam `start_kofi_open()`, que abre `https://ko-fi.com/runnerauto` em uma thread de trabalho.

## Sobre e licenças

A seção individualizada “CRÉDITOS E LICENÇAS DOS MOTORES” não é exibida na tela Sobre nesta versão. Os arquivos de licença de terceiros continuam presentes na pasta `LICENSES`; removê-los da interface não remove nem altera esses avisos de licença distribuídos no projeto.

## Referências do projeto

VRAM e RAM são apresentadas em cartões independentes, lado a lado, com título e valor em linhas distintas. Os valores são lidos de `data/benchmarks.json` e não representam telemetria do computador atual.

## Coluna Versões

Os botões primários são alinhados à direita. A ação é escolhida a partir da presença de uma instalação e da comparação entre a versão instalada e a selecionada:

- sem instalação: **Instalar**;
- instalação existente e versão selecionada diferente: **Atualizar**;
- versão selecionada igual à instalada: **Reinstalar**.

A regra é aplicada aos projetos LARP e aos motores externos, e demais motores externos. O botão permanece desabilitado quando o pacote não é compatível ou quando existe uma operação em andamento.
