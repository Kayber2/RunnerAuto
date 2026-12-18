# Frame Generation na coluna PERFIL

1. Escolha um **Gerador de quadros** disponível para o projeto e a GPU.
2. Em **Frame Generation**, escolha **2x**, **3x** ou **4x**. **Desligado** mantém o gerador selecionado e desliga a interpolação.
3. Para devolver a escolha ao motor, selecione **Automático** no gerador. O RunnerAuto remove a escolha manual do gerador e do multiplicador e bloqueia o segundo seletor.

O multiplicador preserva o gerador escolhido. Por exemplo, selecionar 4x com FSR mantém FSR no arquivo. A lista do editor avançado pode apresentar valores adicionais. Abrir o painel não altera arquivos antigos.

## Diagnóstico

O log de inicialização registra os valores solicitados no arquivo de configuração. Procure por `FG requested`. Um exemplo seria:

```text
[RunnerAuto] FG requested (settings.ini): frame_generator=fsr frame_generation=4x
```

O motor pode limitar a interpolação a 2x, ignorar o pedido ou usar outro gerador conforme a versão instalada, a GPU e os componentes disponíveis. Confira o menu do jogo e o log do motor para verificar o resultado.

## Teste manual

- Em cada projeto instalado, confirme que Automático bloqueia o multiplicador.
- Selecione FSR e teste 2x, 3x e 4x. Reinicie o aplicativo e confira o valor salvo.
- Troque de gerador e confirme que o multiplicador é preservado. Volte a Automático e confira que ambas as chaves foram removidas.
- Aplique Padrão e depois restaure Personalizado. Confira se o seletor acompanha o gerador restaurado.
