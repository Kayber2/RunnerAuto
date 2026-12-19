# RunnerAuto 1.3.5 | Validação no Windows

## Distribuição temporária

Desde a revisão do Publicador 1.2.0, o portable permanece local para comparação. A publicação Windows usa o instalador NSIS, após conferência do executável interno e revisão pelo mantenedor. O manifesto do atualizador e o arquivo público de hashes não oferecem o portable. A compilação independente do GitHub Actions usa outra cadeia de ferramentas e envia apenas relatórios. A atestação desses relatórios não assina os executáveis distribuídos. A publicação anterior e os arquivos locais não são removidos.

## Painel Hardware

- Sem sessões, confirme o ícone Play, o fundo estático #191A1C a 74% e os traços nas quatro curvas do ranking e dos seis cartões. Confira os três idiomas em 100%, 125% e 150% de escala, com e sem barra de rolagem.
- Jogue por mais de 30 segundos com o monitor ligado. Confira a janela de 60 segundos do gráfico, o 1% Low após 100 intervalos e o resultado após fechar o jogo. A animação da faixa ao vivo solicita uma atualização a cada 250 ms enquanto visível. Eventos de entrada e captura também podem atualizar a tela.
- Clique no cartão de ranking. O Top 5 mostra projeto, versão, perfil e FPS médio. A ordem segue a pontuação de 60% da média e 40% do 1% Low, usando a média quando o 1% Low estiver ausente. Confira o singular com uma sessão e o limite de cinco com sete elegíveis. Teste Esc e o botão de fechar.
- Em Histórico de desempenho, expanda Ranking histórico por FPS médio. O catálogo incorporado na compilação tem 10 médias numéricas e três entradas N/A. As referências não têm fabricante e duração comprovados e ficam separadas. A gravação de sessões e o identificador de limpeza da 1.3.4 permanecem iguais.
- Meça CPU e memória do RunnerAuto por 60 segundos em repouso, em captura, minimizado e na bandeja. Registre o PresentMon separadamente. Compare a mesma máquina, cena e perfil nas duas versões.

## Conferência dos arquivos da mesma compilação

Execute na raiz do código em PowerShell. Adapte os caminhos aos arquivos existentes. Somente Portable é obrigatório. O script lê metadados, assinatura e SHA-256 sem iniciar os executáveis analisados ou enviar arquivos.

```powershell
.\scripts\verify-windows-artifacts.ps1 -Portable '.\dist\RunnerAuto.exe'
```

Para a publicação reproduzível, use o exemplo abaixo se a instalação local veio desse mesmo pacote.

```powershell
.\scripts\verify-windows-artifacts.ps1 -Portable '.\dist\reproducible\RunnerAuto-portable.exe' -Setup '.\dist\reproducible\RunnerAuto-setup-x64.exe' -Installed 'C:\Games\RunnerAuto\RunnerAuto.exe'
```

O parâmetro opcional -ExpectedPortableSha256 recebe os 64 caracteres do hash publicado por uma fonte confiável. Use -Msi para inventariar também o MSI. Os instaladores têm hashes próprios. Compare o portable ao executável instalado apenas quando se espera o mesmo binário. Divergências podem indicar outra compilação ou modificação. Interrompa a publicação e confira a origem. NotSigned indica ausência de assinatura. O relatório não certifica ausência de malware.

## Triagem de alertas

Registre o produto, a versão, a data, o nome da detecção, o ID do alerta, a ação, o arquivo afetado e seu SHA-256. Preserve a quarentena. Identifique se o alerta foi no aplicativo, no instalador ou em outro componente. Reproduza a compilação a partir do código revisado e confira os hashes antes da publicação. Encaminhe o arquivo exato para revisão apenas pelo canal do fabricante que emitiu o alerta, se autorizado. Remova dados pessoais dos registros.

- [Avast — revisão de arquivos](https://support.avast.com/avast/pt/br/home/current/solutions/submit-file-url)
- [Processo de build anterior e publicação reproduzível](BUILD-1.3.4.md)

## Auditoria dos idiomas

Os nove comandos de localização de `.github/workflows/i18n.yml` e o teste de regressão `python scripts/test_translation_audit.py` passaram após corrigir as divergências do monitor. O relatório em `assets/i18n/ui-audit-report.json` cobre 715 chaves de interface detectadas, 181 descrições únicas e 55 notificações. Cada catálogo contém 1.804 entradas, com os mesmos campos variáveis. O modelo `{date} · {minutes} min {seconds} s · {status}` é compartilhado entre os idiomas. Os valores dinâmicos precisam ser conferidos em execução.

Para concluir a validação no Windows, alterne entre PT-BR, EN-US e ES-ES e reinicie com a seleção automática. Confira os estados vazio, ao vivo e registrado, singular e plural, Top 5, erros de captura e mensagens do atualizador. Verifique também textos cortados em escalas diferentes. Os testes automáticos não comprovam a tradução integral em execução.
