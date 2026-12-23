# Open source, autor, créditos e forks

Repositório oficial: [github.com/Kayber2/RunnerAuto](https://github.com/Kayber2/RunnerAuto).

## Autoria original

**RunnerAuto foi criado originalmente por Kayber.** O código-fonte original do aplicativo é disponibilizado sob a licença MIT. O aviso de copyright no arquivo `LICENSE` identifica o autor original.

## Forks e modificações

O projeto solicita que qualquer fork, redistribuição ou versão modificada:

1. mantenha em local visível o crédito **“RunnerAuto — criado originalmente por Kayber”**;
2. preserve o arquivo `LICENSE` original e seu aviso de copyright;
3. não apresente a versão derivada como se fosse o projeto original;
4. informe separadamente os autores das alterações e descreva as modificações relevantes;
5. mantenha intactos os avisos, licenças e créditos dos componentes e projetos de terceiros.

A licença MIT exige que o aviso de copyright e o texto de permissão acompanhem cópias ou partes substanciais do software. A orientação de crédito visível acima também expressa o pedido de atribuição do projeto.

## Identidade visual e tipografia

O monograma **RA** é uma arte de marca própria do RunnerAuto. Os arquivos PNG/ICO/RGBA distribuídos em `assets/icons/` são variações técnicas do mesmo desenho e não alteram a autoria do código original nem os créditos de terceiros.

A assinatura do cabeçalho usa **Poppins Bold Italic**, já incluída em `assets/fonts/Poppins-BoldItalic.ttf`, sob a SIL Open Font License 1.1; o texto da licença está em [`LICENSES/poppins.txt`](../LICENSES/poppins.txt). O restante da interface conserva Space Grotesk, Space Mono e Doto, e os cartões de projetos usam suas fontes específicas, também listadas em `LICENSES/`.

**Nota sobre Exo 2:** a família foi escolhida como direção tipográfica futura para a marca. Exo 2 foi desenhada por Natanael Gama e é distribuída sob SIL Open Font License 1.1; a fonte oficial é o projeto [googlefonts/Exo-2.0](https://github.com/googlefonts/Exo-2.0). Como nenhum arquivo Exo 2 veio no ZIP de origem recebido e não foi possível obter o binário da fonte nesta sessão, Poppins Bold Italic foi usado como fallback já licenciado no repositório. Exo 2 não é declarada como incluída nem utilizada até que seus arquivos oficiais e o aviso OFL 1.1 sejam adicionados ao projeto.

## Bandeiras do seletor de idioma

O seletor de idioma usa SVGs locais simplificados, nomeados pela convenção ISO 3166-1 alpha-2 e renderizados sem acesso à rede. **Referência e crédito:** [hampusborgos/country-flags](https://github.com/hampusborgos/country-flags/tree/main/svg), de Hampus Borgos. O README upstream informa que as representações de bandeiras são de domínio público e que os arquivos-fonte foram obtidos da Wikimedia Commons; o próprio projeto também ressalva que podem existir restrições locais para o uso de símbolos nacionais. Os SVGs desta distribuição são redesenhos simplificados próprios, não cópias dos arquivos originais do repositório. Veja [`assets/icons/flags/README.md`](../assets/icons/flags/README.md).

## Escopo da licença

A MIT do RunnerAuto cobre somente o código próprio do aplicativo — interface, lógica de catálogo, automação e integração desenvolvida neste repositório, respeitados os avisos específicos de dependências. Ela não licencia jogos, marcas, executáveis externos, bibliotecas não pertencentes ao projeto ou projetos gerenciados.

## Projetos de terceiros

LarpCity, LARP AMD, LarpCity Neo, [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd) (Gatewayzero, GPL-3.0-or-later), MiniXS, VODKA, [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna) (VGLALALA, GPL-3.0), Sherex AMD e JAXE são projetos independentes. Seus autores, mantenedores, licenças, avisos e requisitos permanecem próprios. Consulte [`LICENSES/PORTS-AUTORES.md`](../LICENSES/PORTS-AUTORES.md) e preserve notices recebidos nos pacotes.

O RunnerAuto não deve redistribuir binários upstream sem revisar a licença da versão exata, seus arquivos `LICENSE`/`NOTICE`, obrigações de código-fonte e dependências empacotadas. Consulte [Distribuição open-source](DISTRIBUICAO-OPENSOURCE.md).

## Não afiliação

RunnerAuto não é afiliado, endossado ou autorizado pela Rockstar Games ou Take-Two Interactive. Os usuários devem possuir legalmente os arquivos do jogo.


### Catálogos de idioma do aplicativo

Os catálogos JSON em `assets/i18n/` são recursos locais da interface e não alteram o idioma da documentação. A documentação continua em português brasileiro e inglês.


### Larp More Better e Victory Bogdy

Os créditos, bases, licenças e hashes de referência desses projetos estão documentados em [`LICENSES/PORTS-AUTORES.md`](../LICENSES/PORTS-AUTORES.md). O RunnerAuto preserva os avisos contidos nos pacotes upstream; a licença MIT do RunnerAuto não se estende aos motores de terceiros.
