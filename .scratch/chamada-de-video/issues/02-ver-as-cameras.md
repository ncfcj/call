# Ver as câmeras na chamada

Status: ready-for-agent
Prioridade: alta
Depende de: 01

Vídeo no lugar da bolinha de cada pessoa com a câmera ligada, nos canais e na chamada privada. A
sua aparece espelhada para você. Cada bloco assina a câmera da pessoa; a câmera vai numa camada só
(sem simulcast, decisão de 12/12), e cada bloco só desenha no tamanho dele; quem sai da tela deixa
de assinar. Clicar amplia na área da tela assistida (tela e câmera dividem essa área). O ícone de
câmera na lista de canais, pelo `VoiceState.camera`. Script funcional
`scripts/teste-chamada-de-video.ps1`, com duas janelas. Ver a spec, "O que a pessoa vê".
