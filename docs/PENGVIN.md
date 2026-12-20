# PengVIn 0.3.0 no RunnerAuto

**Linux x86_64 experimental.** A versão Linux ainda não foi testada em uso real ou em jogo. O pacote fornecido contém presets e um conversor. Não inclui o motor.

## Uso local

1. Na tela inicial ou em Instalados, escolha **Vincular executável** e selecione um binário Linux x86_64 de origem confiável. A validação do cabeçalho ELF e das permissões não identifica o aplicativo ou sua versão. Confira o caminho antes de jogar.
2. **Editar preset gráfico** abre um rascunho separado dos demais projetos. Escolha Series S, Series X, PS5 ou PS5 Pro. As opções avançadas mostram as chaves nativas e os valores presentes nas tabelas. Uma chave com apenas um valor não tem outra alternativa documentada. Series X e PS5 compartilham os 68 valores gráficos e têm identificadores diferentes.
3. A escala é opcional. Um JSON de escala atualiza apenas a seção display. Um JSON gráfico substitui a seção graphics. Use **Omitir** para retirar display. O modo title não aceita ultra_performance. Native não desativa o upscaler. Selecione o provedor no PengVIn.
4. **Salvar preset** guarda a edição no RunnerAuto. A exportação usa o rascunho aberto. JSON permite intercâmbio entre editores compatíveis. Para aplicar, faça um backup das configurações no PengVIn, exporte o TOML para um arquivo novo e use o importador do próprio PengVIn. Confirme cada alteração em um perfil de teste. O importador pode redefinir opções omitidas. Nunca substitua config.toml.
5. **Jogar** inicia o executável vinculado na pasta dele. **Desvincular** retira o caminho salvo e mantém arquivos e presets. O controle acompanha o processo iniciado diretamente.

O projeto local é separado do catálogo de downloads. O pacote não define um instalador, API de releases, caminhos de saves ou cache, parâmetros de inicialização ou um contrato para gravar a configuração nativa. Download automático, atualização, backup de saves, desinstalação de arquivos e captura PresentMon no Linux ficam fora desta integração.

## Adaptação aos 13 projetos

O seletor oferece Series S Exp, Series X Exp, PS5 Exp e PS5 Pro Exp. São adaptações para PC. As opções experimentais podem gravar chaves da seção untested. O contador compara os 68 campos com o catálogo do projeto. Uma chave aceita pelo catálogo pode ser ignorada pelo motor. Confira a [matriz de testes](VALIDACAO-1.3.7.md).

O aplicativo preserva a resolução e tenta aplicar 30 FPS, geração XeSS 2× e upscaling FSR ou DLSS compatível. O modo solicitado é Equilibrado no Series S e Qualidade nos demais. Nativo usa escala de 100% com um provedor compatível. Os presets gráficos, inclusive Padrão e Original, solicitam XeSS 2×. LarpCity, LarpNeo e MiniXS usam FSR 2×. Personalizada restaura os ajustes manuais. As tabelas originais do PengVIn permanecem disponíveis na pasta data/pengvin.

## Procedência

Pacote PengVIn-0.3.0-RunnerAuto, tabelas de graphics_settings.rs e resolution.rs e referência de transfer.rs conforme o arquivo LEIA-ME fornecido. Veja os [dados](../data/pengvin/) e os [créditos](../LICENSES/PORTS-AUTORES.md). A revisão e a licença declaradas no pacote não foram confirmadas de forma independente no Radicle.

## PengVIn 0.3.0

Créditos à equipe [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b). O pacote de presets enviado identifica a licença [GPL-3.0-or-later](../LICENSES/PengVIn.txt) e a revisão `bd66bedcb0c35edd55cee7e90a3a0a9e207dce47`. O [espelho indicado no pacote](https://git.gtahub.st/joshdude/PengVIn) documenta a procedência informada. A distribuição inclui tabelas reorganizadas em JSON, sem o executável, código do motor ou arquivos de jogo. A licença MIT do RunnerAuto não substitui a dos materiais de terceiros.
