# Perfis de qualidade, miniaturas no seletor e atalho para parar

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: baixa (18; nem urgente nem importante)
Depende de: 01.

## O que fazer

- Dois perfis: **texto** (resolução alta, 5 a 15 quadros) e **movimento** (720p a 1080p, 30
  quadros), escolhidos no diálogo e guardados no `config.txt`.
- Miniaturas das telas e janelas no diálogo de compartilhar.
- Um atalho global para parar de compartilhar, na aba de atalhos da voz.
- Cenário de medição no `scripts/medir.ps1`: quem manda e quem assiste.
- Teste próprio: HDR, dois monitores com escalas diferentes e janela minimizada.

## Como conferir

- Testes de unidade: o perfil virando resolução e taxa.
- No `teste-compartilhamento-de-tela.ps1`: os dois perfis, as miniaturas e o atalho.

## Comments

- 05/12: as miniaturas entraram na issue 01, a pedido (abas Telas e Janelas no diálogo). Faltam os
  perfis, o atalho e a medição.
- 06/12: no lugar dos dois perfis, entraram 9 qualidades (de 4K 60fps, a padrão, até 480p
  30fps), escolhidas no diálogo e trocáveis no ar pelo menu do botão da transmissão. Faltam o
  atalho e a medição (4K 60fps em CPU, dos dois lados, ainda não foi medido).
