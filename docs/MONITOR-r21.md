# RunnerAuto 1.3.7 · revisão 21

## Hardware → Monitoramento

Ative **Monitorar desempenho** antes de abrir o jogo. A engrenagem permite exibir os FPS ao vivo e coletar dados de memória. O painel mantém o FPS atual, o mínimo e o máximo em FPS, as estatísticas da sessão e os picos de memória disponíveis.

O gráfico mostra 30 segundos de frametime. Cada ponto representa o maior intervalo medido em 100 ms. Isso mantém os quadros lentos visíveis mesmo entre duas leituras do monitor. As métricas acumuladas usam todos os intervalos válidos. A animação usa uma pequena reserva de dados de 1,05 s para distribuir as leituras no tempo. Reduzir movimento desativa a animação.

- O traço roxo representa o tempo por quadro em milissegundos. Menor é melhor.
- A linha verde aparece quando há um limite de FPS conhecido. A 100 FPS, o alvo é 10 ms.
- Os pontos laranja indicam máximos locais acima de 140% do alvo. Sem limite conhecido, a referência é a mediana dos pontos da janela. Esses destaques são uma indicação visual e não mudam a pontuação.
- A seta acima do gráfico mostra o maior valor visível. Até três picos recebem rótulos, conforme o espaço disponível.

## Linux e PengVIn

O RunnerAuto configura o MangoHud no processo do jogo. A camada Vulkan precisa estar disponível no ambiente que executa o jogo. Se o PengVIn estiver na caixa Arch pengvin, use **Reparar dependências** antes de jogar caso a captura esteja vazia. Essa operação tenta instalar o pacote mangohud na caixa se a camada estiver ausente. Depende de rede e permissões no contêiner. Para execução nativa, verifique a instalação do MangoHud no próprio sistema.

A opção MangoHud do PengVIn controla a visibilidade dentro do jogo. Na captura oculta, o RunnerAuto usa transparência para permitir o início da gravação. O arquivo da sessão é temporário e o perfil global do MangoHud não é editado. No Windows, o coletor continua sendo o PresentMon 2.3.1 com ETW.

## Benchmarks e armazenamento

Depois de encerrar o jogo, consulte **Benchmarks → Histórico de desempenho** e escolha o projeto. Para conferir o ranking, deixe o monitor registrar pelo menos 30 segundos de quadros válidos. O ranking depende da identificação do fabricante da GPU.

**Hardware → Armazenamento → Benchmarks · geral** indica o tamanho lógico de Monitor/FPS na raiz atual, somado uma vez ao total exibido. A pasta é compartilhada entre projetos e fabricantes. A atualização ocorre na próxima varredura fora da partida.

**Limpar benchmarks** pede confirmação. **Apagar definitivamente** remove os arquivos de histórico reconhecidos de todos os projetos e fabricantes da raiz atual e os registros numéricos de recuperação pendentes. O ranking é reconstruído a partir do histórico. A operação não pode ser desfeita. Arquivos alheios e capture.lock permanecem. Saves, presets, jogos e cache ficam intactos.

## Validação

O teste com Vulkan por software e MangoHud 0.7.2 produziu um CSV com 3.400 intervalos. O teste de reprodução verificou a leitura, a sessão gravada, a classificação e a limpeza em pasta temporária. Para repetir com outro CSV por quadro de pelo menos 30 segundos, defina RUNNERAUTO_TEST_MANGO_CSV com o caminho do arquivo e execute:

    cargo test --locked replay_real_mango_log -- --ignored --nocapture

O jogo no Bazzite, o Distrobox real e a coleta ETW no Windows precisam de validação nos sistemas de destino.
