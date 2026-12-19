# Segurança do RunnerAuto 1.3.5

[Repositório oficial](https://github.com/Kayber2/RunnerAuto) · [Privacidade](PRIVACY.md) · [Build e auditoria](docs/BUILD-1.3.4.md)

## Operações sensíveis

| Operação | Acionamento e alcance |
| --- | --- |
| Instalação Windows | O instalador NSIS da compilação reproduzível solicita a conta atual, grava em %LOCALAPPDATA%\RunnerAuto, cria um atalho no menu Iniciar e registra a desinstalação em HKCU. O perfil do cargo-packager também usa currentUser no NSIS. O MSI segue a política do Windows Installer. |
| Atualização do app | Abertura, verificações periódicas ou consulta manual. A instalação exige confirmação. O app consulta os canais configurados e aceita apenas instalador da release do repositório oficial, versão estável superior, HTTPS, nome permitido e SHA-256. Verifica tamanho, cabeçalho, conteúdo e pasta temporária, cria snapshot das configurações e aguarda confirmação do auxiliar antes de sair. |
| Auxiliar de atualização | Executa Windows PowerShell a partir do diretório de sistema, sem perfil e sem substituir a política de execução. O auxiliar restringe gravação e substituição do instalador enquanto o usa, confere o processo pai e repete o SHA-256 após a saída. Não solicita elevação. O próprio MSI ou instalador pode acionar o Windows. Se a política impedir a operação, consulte install.log em %LOCALAPPDATA%\RunnerAuto\Updates e use o instalador oficial verificado. Não reduza a proteção do sistema. |
| Catálogos e rede | Sondagem de conectividade, consulta de versões, páginas públicas e download de arquivos por HTTPS. Fontes alternativas podem ser usadas para a mesma versão. Os servidores veem metadados da solicitação. Links externos abrem o navegador. |
| Pacotes de projetos | Compara digest SHA-256 da API ou manifesto da release antes de extrair. Hash divergente bloqueia a operação. Sem hash publicado, avisa e permite continuar sem selo. O selo se refere ao pacote verificado naquele momento. Instalações vinculadas não recebem garantia de origem. |
| SDKs, DLLs e shaders | Os manifestos em scripts/runtime-prep declaram hashes de arquivos e arquivos compactados. O preparo pode baixar componentes, executar PowerShell, validar hashes e, quando configurado, o signatário. A rotina confere as DLLs após a preparação e reconhece variantes específicas de SDL. A preparação do SDK e o adaptador Larp Zer0 ainda usam ExecutionPolicy Bypass no processo filho. São fluxos preexistentes separados do atualizador. Scripts e executáveis de terceiros têm os direitos do usuário. |
| Jogo, processos e energia | JOGAR inicia executáveis ou scripts do projeto. O aplicativo observa PIDs, descendentes e caminhos, pode abrir console, minimizar, operar na bandeja, ajustar sua prioridade e analisar logs. PARAR pode encerrar processos associados ao jogo e causar perda de progresso ainda não salvo. |
| Monitor de desempenho | Opcional e ativado nas novas configurações; escolhas salvas são preservadas. Extrai e verifica o PresentMon incorporado antes de executá-lo. ETW lê eventos do sistema. PDH e APIs do Windows consultam memória. Os dados filtrados permanecem no computador. O botão de diagnóstico inicia uma sessão breve. Consulte docs/MONITOR-1.3.4.md. |
| Dados e remoção | Configuração, descoberta de pastas, perfis, cache, saves, backups, exportação, recuperação e rollback podem ler, substituir ou remover arquivos. Confira a pasta e a seleção antes de limpar. A remoção do aplicativo não deve apagar dados de jogos. O desinstalador reproduzível só remove os caminhos listados no pacote e diretórios vazios. |
| Logs, notificações e suporte | Avisos locais, histórico e arquivos de diagnóstico podem incluir caminhos e códigos de erro. Revise e oculte dados pessoais antes de compartilhar. Consulte PRIVACY.md. |

## Como verificar um download

Compare o resultado de Get-FileHash -Algorithm SHA256 no PowerShell com o digest publicado para a mesma versão. O hash demonstra igualdade de bytes com a referência usada. Se a origem for comprometida, o arquivo e o hash podem ser alterados juntos. Esta versão não usa assinatura Authenticode do RunnerAuto. A atestação do GitHub exige uma execução bem-sucedida do fluxo em uma tag.

Se o antivírus bloquear o arquivo, mantenha a proteção ativa, registre a versão, o SHA-256, o nome da detecção e o ID do alerta. Encaminhe apenas a amostra indicada para análise do fabricante. Uma verificação estática não determina se o alerta é falso positivo.

## Reportar um problema

Use a área Security do repositório para comunicação privada, se habilitada. Se não estiver disponível, solicite um canal privado em uma issue sem incluir informações sensíveis ou detalhes exploráveis. Nunca envie arquivos do jogo, credenciais, tokens, saves ou caminhos pessoais. Inclua versão e sistema operacional.
