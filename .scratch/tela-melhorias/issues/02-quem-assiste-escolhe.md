# Quem assiste escolhe a resolução (simulcast)

Status: ready-for-agent
Prioridade: média
Depende de: 01

A parte 2 da spec: o host publica com `simulcast` e três camadas declaradas (a principal, metade e
um quarto da altura, as menores em até 30 fps), e quem assiste escolhe no HUD entre Automática e
as camadas que existem, pelo `set_video_quality`. O HUD mostra a resolução que chega de verdade.
Versão MINOR. Detalhes, limites do SDK e testes na spec.
