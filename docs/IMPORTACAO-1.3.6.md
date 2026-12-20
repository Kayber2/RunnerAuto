# Importação manual de progresso e presets

## Saves

Feche o jogo e mantenha uma cópia externa. Em Instalados, escolha o projeto e use Importar save. Prefira a pasta completa gerada por Exportar save. Também é possível selecionar a raiz que contém data/7952987A, a pasta data, o perfil 7952987A, a pasta saves ou a conta e o diretório de título dentro de saves.

Um exemplo de caminho relativo de uma versão de slot é
`7952987A/saves/0009000000000001/00000000-0000-0000-0000-00007952987a/SARC0004~f3a9b8e1a0577362/v40`.

O importador confere a estrutura de conta e título, o nome do slot SARC0000 a SARC0015, o sufixo de identificação quando presente, a versão, o manifesto, os arquivos 0 e 1, a assinatura ASAV, o tamanho e as somas de verificação. Os limites são 256 MiB por arquivo de dados, 1.024 versões e 2 GiB de dados por seleção. Arquivos soltos, slots incompletos e layouts desconhecidos são recusados. Outros contêineres e os dados externos de storage ficam fora da importação. O storage local é preservado. A exportação continua guardando saves e storage.

As novas exportações manuais incluem runnerauto-save-project.txt. Um projeto diferente no identificador impede a importação. Em pastas nativas e cópias antigas sem esse arquivo, o formato é compartilhado entre projetos. A validação identifica o título e a integridade do slot, sem comprovar qual aplicativo o criou. Use apenas cópias de origem confiável.

A operação prepara uma pasta temporária com os saves atuais e substitui nela os slots correspondentes. Antes da troca, confere o backup e verifica se os arquivos locais mudaram. Se a publicação falhar, tenta restaurar a pasta anterior. O erro RA-SAVE-005 indica falha também nessa restauração. Preserve o diretório informado na mensagem, que contém a pasta previous. O aplicativo não remove arquivos estranhos deixados por importações antigas.

## Presets

Use o JSON exportado para o mesmo projeto e a mesma versão de lançamento. O limite individual é 2 MiB. Chaves duplicadas, opções não reconhecidas pelo adaptador e configurações obrigatórias ausentes impedem a aplicação. No LARP, chaves personalizadas fora do catálogo ficam no INI local. Para transportar um preset antigo que inclua essas chaves, exporte novamente pelo aplicativo atualizado na instalação de origem.

## Referências e verificação

- [Estrutura de slots, cabeçalho e manifesto](https://git.jotalea.com.ar/jotalea/ScarlettPort/commit/76269587392003ad73c951d8b78f0908eaaf8710)
- [Leitura dos slots de progresso](https://github.com/michaelpopi1/GTA-VI-Rich-Presence/blob/main/gta6_rpc.py)

Os testes automatizados usam diretórios temporários e dados sintéticos. Para verificar uma versão específica no Windows, exporte uma partida real, importe em uma instalação de teste do mesmo projeto e confira o progresso no jogo antes de descartar o original. Formatos diferentes podem exigir um adaptador próprio.

## Presets de KOVAK e SHADDER

1. Feche o jogo. O editor grava as alterações automaticamente. Em **Instalados**, abra **PRESET** no projeto desejado e escolha **Exportar preset JSON**.
2. Para restaurar o arquivo, use **Importar preset JSON** no mesmo projeto e na mesma versão. Confira o nome, o console, a versão e o arquivo de origem. Confirme para gravar as alterações.
3. Para transportar os dois projetos juntos, selecione as instalações e use **Presets portáteis**. Cada entrada do pacote também precisa corresponder à GPU da instalação. Os pacotes antigos que guardavam apenas a identidade desses projetos não contêm ajustes a restaurar.

Os catálogos incluídos nesta edição do RunnerAuto são [KOVAK](../src/kovak_catalog.rs) e [SHADDER](../src/shadder_catalog.rs). Cada um fornece 112 opções graváveis, incluindo as experimentais do editor. O JSON contém a seleção Series S ou Series X e o conjunto completo dessas opções. O valor `default` remove a substituição local e deixa o projeto usar seu padrão. A resolução passada na inicialização, os caminhos, as variáveis de ambiente e as opções locais desconhecidas ficam fora da transferência.

A importação usa o mesmo arquivo de configurações do editor. No KOVAK, uma pasta compartilhada em `KOVAK_DATA_DIR` pode ser usada por várias instalações. No SHADDER, o RunnerAuto usa a pasta de dados da instalação. O console é uma preferência compartilhada pelas instalações do mesmo projeto. Pacotes com escolhas conflitantes para um arquivo ou console compartilhado são recusados.

O aplicativo verifica as opções do catálogo e as regras de GPU disponíveis no RunnerAuto. Por exemplo, rejeita DLSS em AMD, FSR com geração 4x e geração de quadros com o upscaler desativado. A verificação não comprova a presença de cada DLL nem o funcionamento de opções experimentais no jogo. Se a configuração local não puder ser exportada como backup válido, corrija a opção indicada no editor antes de importar. Instalações apenas vinculadas permanecem protegidas contra gravação.

Antes de substituir o INI, o RunnerAuto salva o preset anterior em JSON e preserva o texto original do INI quando há mudanças. O JSON de outro projeto é rejeitado mesmo que os catálogos tenham opções em comum.

## Auditoria da versão 1.3.6

A matriz em `ops::tests::audit_all_installations` usa 13 instalações temporárias no Linux com GPU AMD simulada. Em cada uma, o teste rejeita uma origem sem progresso válido, importa um slot sintético, exporta o save, remove um arquivo da instalação e recupera os mesmos bytes pela reimportação. Também gera, codifica, decodifica, valida e aplica o JSON do projeto e verifica a rejeição de campo desconhecido. A partir do segundo projeto, tenta importar o save identificado e o preset do projeto anterior e exige a rejeição de ambos.

| Projetos | Escopo dos presets |
| --- | --- |
| LarpCity, LarpCity Neo, Larp AMD e Larp Zero | Catálogo filtrado por projeto. Caminhos locais são preservados. |
| MiniXS, VODKA, JAXE e Sherex AMD | Os novos arquivos incluem o bloco advanced do INI. O teste restaura FSR após uma alteração e valida também um JSON anterior sem esse bloco. |
| VODKA RDNA, Radeon City e Clancy | Os adaptadores específicos continuam responsáveis pelos valores portáteis de cada projeto. |
| KOVAK e SHADDER | Catálogos independentes e seleção de console conforme a seção anterior. |

Arquivos antigos sem advanced só transportam os valores presentes na versão de origem. Use a mesma revisão do RunnerAuto nas duas instalações. O bloco novo abrange as opções do INI reconhecidas pelo editor. Arquivos auxiliares de inicialização, como runnerauto-resolution do VODKA padrão, ficam fora desse bloco. Um backup contendo somente storage não serve como progresso para importação manual.

## Configurações do jogo

O carrossel mostra até seis perfis por vez. Clique em um preset disponível para aplicar e gravar seus parâmetros. Os atalhos de qualidade da família LARP ajustam as categorias Qualidade, Sombras e Texturas.

Nos 13 projetos, editar uma opção manualmente grava a mudança e seleciona **Personalizada**. O carrossel traz o perfil ativo para a área visível. O filtro, a navegação entre abas e o botão de exibir alterações não mudam o perfil. O editor não tem botão Salvar. Feche o jogo antes de editar. Instalações externas apenas vinculadas permanecem protegidas contra gravação.

A cada alteração manual do INI, o arquivo settings.ini.bak guarda a versão imediatamente anterior. Esta cópia é rotativa. Para preservar um conjunto de ajustes por mais tempo, exporte um preset JSON. As opções de console continuam seguindo as preferências compartilhadas do projeto. O arquivo de resolução do VODKA é gravado separadamente. Se ocorrer erro, confira a mensagem e reabra o editor para ler a configuração em disco.

Antes de gravar um atalho de qualidade, o RunnerAuto verifica se o INI mudou fora do editor. Se houver conflito, reabra o editor para carregar a versão mais recente. Ao substituir um INI existente, o aplicativo guarda uma cópia na pasta de backups do preset e publica a nova versão por meio de um arquivo temporário.

Use **Ctrl+F** no editor para pesquisar na categoria atual ou selecione **Tudo**. Para redefinir a seção inteira, clique novamente no botão em até quatro segundos. Em **Tudo**, a ação abrange todas as categorias, mesmo com filtro.

A VRAM mostra o pico da última sessão medida dessa versão quando disponível. O número não é uma previsão para o preset selecionado.

### Verificações

- Linux, cargo check --locked --all-targets sem avisos e cargo test --locked com 391 testes aprovados e 4 ignorados por dependerem dos pacotes oficiais de runtimes, Larp Zero, novos projetos e RDNA.
- Interface egui sem janela em 720, 1024 e 1440 pontos de largura para cada projeto. Verificação da largura ocupada, cliques nas duas setas, seleção depois do deslocamento, foco e digitação no filtro.
- Clique no perfil Qualidade e releitura dos arquivos em 13 projetos simulados. Os quatro níveis de qualidade foram testados em cada projeto LARP, incluindo a preservação de alterações pendentes e a recusa de gravação após uma edição externa. O teste do LarpCity Neo também percorre o carrossel até o atalho de qualidade alta.
- Em cada instalação simulada, a interface recebeu uma edição manual após a busca por upscaler. O teste verificou a alteração em disco, a seleção de Personalizada e a ausência do botão Salvar. Testes adicionais verificaram a releitura do perfil, a resolução do VODKA, o backup e a recusa de gravação com dados desatualizados.
- Seis verificações de localização concluídas em português, inglês e espanhol.
- Ficaram sem teste a execução no Windows, a aparência do brilho com aceleração gráfica, a abertura dos jogos e a leitura de partidas reais. Os testes simulados não certificam a compatibilidade de cada versão distribuída pelos projetos.
