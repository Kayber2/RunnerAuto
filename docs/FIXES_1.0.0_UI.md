# Correções de interface — 1.0.0

- Assistente: ícone de confirmação desenhado vetorialmente, evitando glifo ausente.
- Carrossel: recuo das extremidades reduzido para 28% da largura da máscara; máscara mantida.
- Instalação: etapas concluídas usam ícone vetorial, independente de fonte.
- Aviso legal: removido o texto curto que ocultava o aviso completo. Idiomas sem tradução integral exibem provisoriamente o texto completo em inglês; **tradução jurídica integral ainda pendente**.
- Estado de instalação: a implementação atual já consulta registros por `record.project` e verifica os arquivos do projeto. As capturas mostram registros instalados de projetos diferentes; não permitem concluir que o mesmo registro foi aplicado a todos. Necessário reproduzir com `config.json` e logs de instalação antes de alterar persistência.
- Validação Windows com Cargo e teste visual ainda necessária.
