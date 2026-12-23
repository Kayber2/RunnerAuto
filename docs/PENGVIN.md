# PengVIn 0.3.0 no RunnerAuto

**Linux x86_64 experimental.** A versão Linux ainda não foi testada em uso real ou em jogo. O pacote fornecido contém presets e um conversor. Não inclui o motor.

## Instalação no Linux

Em **Início → PengVIn → Instalar**, escolha uma pasta em um sistema de arquivos Linux. O RunnerAuto usa o assistente de destino e o painel de progresso. A previsão de 8 GiB é uma estimativa. A compilação e as imagens do Distrobox também podem ocupar espaço na pasta pessoal.

O assistente verifica Git, curl, tar, OpenSSH, timeout, flock e awk. É preciso ter o Distrobox ou as ferramentas de compilação locais (cc, glslangValidator, rustup e cargo). O instalador oficial gerencia as dependências na caixa que ele cria. Se estiver ausente, o RunnerAuto instala o [Radicle](https://radicle.xyz) para o usuário após conferir a assinatura do arquivo com as chaves de publicação. A autenticação inicial abre um terminal para o próprio Radicle. Não compartilhe a senha.

O código vem do [repositório oficial do PengVIn](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b). O script do projeto executa a compilação do canal estável. O RunnerAuto confere o executável ELF x86_64 antes de salvar o vínculo. Os registros de instalação ficam em `Logs/PengVIn` no destino. O instalador mantém a pasta nativa do PengVIn e tenta vinculá-la em `Ports/Linux/AMD/PengVIn`. Preserve as pastas de contêineres das instalações anteriores. A busca automática verifica ambos ao iniciar e antes de instalar. Reinstalar força a compilação. O nome da versão no cartão identifica o esquema dos presets. O motor compilado pode ser mais recente.

1. O vínculo é automático após uma compilação bem-sucedida. A busca inclui `~/.local/share/PengVIn/current/pengvin`. Confira a origem. O cabeçalho ELF não comprova autoria ou versão.
2. Em **Instalados → PengVIn → Preset**, escolha uma categoria ou pesquise pelo título ou pela chave. Em **Gráficos**, marque **Mostrar opções avançadas** para ver os parâmetros de qualidade por grupo. A pesquisa também encontra opções avançadas. Ative **Desenvolvedor** para pesquisar os diagnósticos.
3. O editor salva cada alteração válida automaticamente. Nos controles deslizantes, solte o botão do mouse para gravar. A seta ao lado do campo remove a substituição. O RunnerAuto lê a base e o perfil escolhido no PengVIn e mantém suas próprias substituições locais para o projeto. Ao jogar, envia as opções como argumentos separados de `pengvin run --set`. Não modifica config.toml. Essas opções valem nas partidas iniciadas pelo RunnerAuto e têm prioridade sobre o perfil nativo. Com monitoramento ativo, a captura usa sua própria configuração do MangoHud.
4. Em **Importar e exportar**, escolha TOML do PengVIn ou JSON do RunnerAuto. Marque grupos ou campos individuais. Após importar, revise os valores e clique em **Carregar seleção** para salvá-los. Use um nome de arquivo novo para exportar. Monitor, pastas, arquivo local de teclas e opções de diagnóstico ficam fora da transferência. Na tela Controles, Remapear edita uma cópia textual das teclas RICO e pede um arquivo novo.
5. Em **Geral**, confira o caminho completo do jogo. Em **Sistema → Memória**, escolha de 1 a 50 GB por campo. Em **Controles → Mouse**, ajuste a sensibilidade do mouse e da mira separadamente. As configurações são enviadas ao iniciar o jogo.
6. Use **Jogar** diretamente no RunnerAuto. Escolha a pasta do jogo se solicitada. A inicialização usa o Distrobox indicado pelo atalho ou pelos registros de instalação.

## Cobertura do editor

A tabela em data/pengvin/settings-0.3.0.json registra os tipos e as escolhas do PengVIn bd66bed. Foram consultados settings.rs, settings/layout.rs, graphics_ui.rs, gui/view.rs, gui/preferences.rs e settings/transfer.rs. A organização acompanha as categorias de Configurações. Funções de gerenciamento do launcher, como mods e benchmarks, ficam fora do editor de presets.

| Grupo | Campos |
| --- | ---: |
| Geral | 12 |
| Tela | 19 |
| Gráficos | 99 |
| Controles | 30 |
| Sobreposições | 8 |
| Sistema | 6 |
| Discord | 7 |
| Pastas | 4 |
| Desenvolvedor | 54 |

O arquivo key-binds.rdr2.txt foi mantido conforme o original do PengVIn sob GPL-3.0-or-later. As tabelas de parâmetros incluem traduções e opções reorganizadas para o RunnerAuto. Veja LICENSES/PengVIn.txt.

## Preparação do RADV no primeiro uso

Se o PengVIn sair com o código 11 e indicar a ausência do RADV modificado, o RunnerAuto executa `pengvin setup mesa` no ambiente de execução do port. Mantenha a conexão com a internet e aguarde a compilação. A barra de status indica o tempo decorrido. Em caso de sucesso, o RunnerAuto tenta iniciar o jogo mais uma vez. Uma falha de manifesto Vulkan personalizado não dispara essa compilação.

Em caso de erro, consulte `Logs/PengVIn/setup.log` e `Logs/PengVIn/run.log` na raiz da biblioteca. A preparação usa as ferramentas e a instalação de Mesa do PengVIn, separada do driver do sistema.

## Monitor no Linux

Em **Hardware**, ative **Monitorar desempenho** antes de iniciar o PengVIn. Jogue por pelo menos 30 segundos de medição contínua e encerre o jogo normalmente. O RunnerAuto grava as sessões válidas em `Monitor/FPS`. O ranking exige pelo menos 30 segundos de amostras. Uma sessão sem quadros válidos fica fora do histórico.

No Linux, a compilação usa um compilador C e os cabeçalhos Vulkan incluídos em `vendor/vulkan`. O RunnerAuto incorpora a camada de captura no executável e a disponibiliza em uma pasta privada durante a sessão monitorada. O carregador Vulkan do jogo precisa aceitar o caminho de camadas implícitas e conseguir ler essa pasta, inclusive no Distrobox. Não há instalação global. O [MangoHud](https://github.com/flightlessmango/MangoHud) continua como fonte alternativa. Apenas um fluxo de apresentação entra no cálculo, mesmo quando ambas as fontes produzem registros.

A captura direta mede os intervalos entre apresentações Vulkan concluídas. O pico de RAM corresponde à memória residente do processo. O pico de VRAM depende dos contadores DRM do driver. Dados de memória podem ficar em branco se o processo não for visível pelo mesmo PID ou se o sistema limitar o acesso a `/proc`. Os dados de quadros continuam válidos nesse caso.

### Teste de integração sem o jogo

Use um ambiente Linux com um único dispositivo Vulkan, fila gráfica 0 e suporte a `VK_EXT_headless_surface`, como Mesa lavapipe. O teste requer o carregador de desenvolvimento Vulkan para vincular o programa de teste. Execute na raiz do projeto.

```bash
cc -Ivendor/vulkan/include scripts/tests/pengvin_present.c -lvulkan -o /tmp/ra-pengvin-probe
RUNNERAUTO_TEST_VULKAN_PROBE=/tmp/ra-pengvin-probe cargo test --locked pengvin_live_vulkan_ranking -- --ignored --nocapture
```

O programa apresenta 1.601 quadros com uma pausa intencional de 20 ms por quadro. O teste desativa o MangoHud no processo filho, verifica o gráfico ao vivo, os 1.600 intervalos, a memória residente, a sessão salva e a posição no ranking de uma biblioteca temporária. Os valores obtidos são exclusivos do teste.

## Adaptação aos 13 projetos

O seletor oferece Series S Exp, Series X Exp, PS5 Exp e PS5 Pro Exp. São adaptações para PC. As opções experimentais podem gravar chaves da seção untested. O contador compara os 68 campos com o catálogo do projeto. Uma chave aceita pelo catálogo pode ser ignorada pelo motor. Confira a [matriz de testes](VALIDACAO-1.3.7.md).

O aplicativo preserva a resolução e tenta aplicar 30 FPS, geração XeSS 2× e upscaling FSR ou DLSS compatível. O modo solicitado é Equilibrado no Series S e Qualidade nos demais. Nativo usa escala de 100% com um provedor compatível. Os presets gráficos, inclusive Padrão e Original, solicitam XeSS 2×. LarpCity, LarpNeo e MiniXS usam FSR 2×. Personalizada restaura os ajustes manuais. As tabelas originais do PengVIn permanecem disponíveis na pasta data/pengvin.

## Procedência

Pacote PengVIn-0.3.0-RunnerAuto, tabelas de graphics_settings.rs e resolution.rs e referência de transfer.rs conforme o arquivo LEIA-ME fornecido. Veja os [dados](../data/pengvin/) e os [créditos](../LICENSES/PORTS-AUTORES.md). A revisão bd66bed foi consultada pelo espelho Git do Radicle, incluindo o manifesto Cargo.toml e o layout do launcher.

## PengVIn 0.3.0

Créditos à equipe [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b). O pacote de presets enviado identifica a licença [GPL-3.0-or-later](../LICENSES/PengVIn.txt) e a revisão `bd66bedcb0c35edd55cee7e90a3a0a9e207dce47`. O [espelho indicado no pacote](https://git.gtahub.st/joshdude/PengVIn) documenta a procedência informada. A distribuição inclui tabelas reorganizadas em JSON, sem o executável, código do motor ou arquivos de jogo. A licença MIT do RunnerAuto não substitui a dos materiais de terceiros.

## Linux r6

Na página Instalados, confira **Pasta do game**. Selecione a pasta que contém game_scarlett_master.exe. A escolha específica do PengVIn tem prioridade sobre a pasta global. **Jogar** usa a linha de comando diretamente, sem abrir a janela de configuração do PengVIn. A engrenagem abre o editor do RunnerAuto. O cartão identifica a revisão quando a pasta real contém o identificador do commit. O canal padrão é main. A pasta nativa compartilhada com o instalador do PengVIn fica preservada.

A detecção do Distrobox consulta também registros de instalação anteriores, pois uma atualização pode registrar apenas a transferência pelo Radicle. Preserve a caixa pengvin e os registros. Em **Reparar dependências** ou durante a recuperação do RADV, o RunnerAuto verifica as ferramentas do Mesa na caixa Arch pengvin. Se necessário, solicita ao pacman da caixa os pacotes ausentes com sudo não interativo. Essa etapa depende de rede e das permissões internas da caixa. O RunnerAuto não executa dnf no Fedora. Uma instalação nativa sem Distrobox continua dependendo das ferramentas do sistema.

Se houver falha, abra **Detalhes da instalação → Logs**. Confira setup.log e run.log. Um executável detectado indica que o projeto está vinculado. O primeiro uso ainda pode exigir a compilação do RADV.

## Desinstalação no Linux

Em **Instalados → PengVIn → Desinstalar**, confira o caminho antes de confirmar. A desinstalação remove o executável ativo do PengVIn, inclusive para uso fora do RunnerAuto, e tenta limpar os links e as entradas de menu correspondentes. Feche o jogo e o launcher antes de confirmar. Os arquivos do jogo, saves, perfis, presets, mods, cache, fontes, versões antigas e contêineres permanecem no disco.

Quando o caminho estiver fora da estrutura reconhecida, **Desvincular** remove apenas o registro no RunnerAuto. A detecção automática fica suspensa após a remoção. Use **Início → PengVIn → Instalar** para detectar uma instalação novamente ou instalar o projeto. **Reinstalar** continua em Início quando o projeto está instalado. O histórico de desempenho fica em **Benchmarks**.


## Revisão 23

- Em **Instalados → PengVIn → Cache**, o modal comum calcula o tamanho e pede a seleção/confirmação antes de limpar. A pasta XDG padrão (`~/.cache/PengVIn`, salvo configuração do XDG) é tratada como cache. Para um caminho personalizado, somente as subpastas conhecidas `mesa`, `shader-objects` e `shaders` são candidatas; arquivos avulsos nesse caminho permanecem. A operação não limpa os caches globais de GPU.
- Os quatro FOVs usam inteiros na CLI. Um override legado como `display.fov_first_person_foot=96.0` é enviado como `display.fov_first_person_foot=96` sem apagar a configuração personalizada.
- Em instalações novas, o checkout temporário fica em `Download/ports/AMD/PengVIn/main/.pengvin-*` no destino. A instalação espera a disponibilidade do nó Radicle e tenta a clonagem em até três diretórios separados. Falhas mantêm detalhes nos logs e permitem tentar novamente. Não são repetidas automaticamente compilações que falham, nem são removidos os dados compartilhados do Radicle/Distrobox.
- A desinstalação gerenciada limpa os downloads correspondentes e mantém o cache, saves, perfis, presets e os dados nativos compartilhados. Desvincular uma instalação externa não apaga seus downloads.
