# Integração JAXE no RunnerAuto

O JAXE é uma camada de compatibilidade Xbox Series para Windows, otimizada para GPUs AMD Radeon. O RunnerAuto consulta a API de releases do Forgejo (`git.gtahub.st`), escolhe o ZIP binário `jaxe-v*.zip` e ignora os arquivos de código-fonte.

## Instalação

1. Selecione **JAXE** no carrossel da Home.
2. Confirme Windows x64 e GPU AMD Radeon.
3. A coluna **VERSÕES** seleciona por padrão a release estável mais recente; versões anteriores podem ser escolhidas em **Outras versões**.
4. Clique em **INSTALAR**. O RunnerAuto baixa o pacote oficial, extrai-o com proteção contra path traversal e valida `jaxe.exe`.
5. O projeto fica em `Ports/AMD/JAXE/<instalação>/`; o ZIP baixado fica em `Download/ports/AMD/JAXE/<tag>/`.
6. Em **Instalados**, selecione **Executável do Game** e indique o executável principal do jogo.

O RunnerAuto não inclui nem baixa arquivos do jogo. Ao atualizar uma instalação existente, preserva `jaxe.ini`, `data`, `cache`, `logs` e `ultrawide`, conforme as notas de atualização upstream.

## Execução direta

O RunnerAuto inicia o jogo por meio do CLI:

```powershell
.\jaxe.exe run "C:\caminho\para\game.exe" --execute --console series-x
```

A coluna **PERFIL** permite selecionar `series-x` ou `series-s`; somente esse modo é enviado como argumento pelo RunnerAuto. As demais opções, inclusive os perfis High end/Low end e switches avançados, permanecem na configuração nativa do JAXE. Use **ABRIR CONFIGURAÇÕES NATIVAS JAXE** para iniciar `jaxe Launcher.cmd`; isso abre a interface de configuração do próprio projeto, sem alterar os valores internos pelo RunnerAuto.

O CLI é executado com a raiz da instalação como diretório de trabalho para manter `jaxe.ini`, `data`, `cache`, `logs`, `ultrawide` e scripts relativos acessíveis. A visibilidade do console pode ser alterada em **Preferências → Comportamento → Janelas CMD dos projetos**. Por padrão, o console é mostrado; desativando a opção, o RunnerAuto suprime a janela e continua gravando stdout/stderr nos logs.

## Compatibilidade

- Windows x64.
- GPUs AMD Radeon; o upstream recomenda RX 6000 ou mais recente.
- A identificação de fabricante do RunnerAuto bloqueia NVIDIA, Intel e Linux. A compatibilidade efetiva do driver/hardware continua sob verificação do próprio JAXE.

## Licença e créditos

- Autor/mantenedor: **MrEikka**.
- Licença upstream: **GNU GPL-3.0-or-later**; cópia em `LICENSES/jaxe-gpl-3.0.txt`.
- Repositório: <https://git.gtahub.st/MrEikka/jaxe>.
- Releases: <https://git.gtahub.st/MrEikka/jaxe/releases>.

O README upstream reconhece componentes terceiros como Intel XeSS, AMD FidelityFX e OptiScaler, entre outros. Seus avisos e licenças originais permanecem nos arquivos da release, preservados durante a extração. Consulte `LICENSES/PORTS-AUTORES.md`; este resumo não substitui os avisos específicos do pacote instalado.

## Diagnóstico

stdout/stderr da execução é gravado em `logs/runnerauto-jaxe-launch.log`. Em caso de falha, confira a versão, o executável escolhido, a GPU AMD e os requisitos do README upstream.

# Integração JAXE — RunnerAuto 1.0.0


## Saves e cache no RunnerAuto

O RunnerAuto inicia o JAXE com `JAXE_DATA_DIR=<raiz do RunnerAuto>\data\JAXE` e `JAXE_CACHE_DIR=<raiz do RunnerAuto>\cache\JAXE`. O perfil do jogo é `data\JAXE\7952987A`; a Biblioteca Local oferece SAVE para importar/exportar `saves` e `storage`, além de Cache para limpar os diretórios do JAXE e caches de shaders presentes.

## Recuperação de inicialização no Windows

Quando `CreateProcess` retorna `ERROR_INVALID_HANDLE` (6) com `CREATE_NEW_CONSOLE`, o RunnerAuto abre handles de log novos e tenta iniciar novamente sem `CREATE_NEW_CONSOLE`. A falha é registrada no log de inicialização para diagnóstico.
