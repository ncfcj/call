# Medidor do microfone fora da chamada

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: média (30; rápido, de passagem) — o "Testar microfone" já cobre quase tudo; decidir na triagem se ainda vale ou se fecha [palpite]
Depende de: 02

## O que fazer

Com as Configurações abertas fora de uma chamada, o app abre a captura do microfone escolhido só
para o medidor e a fecha ao sair da aba. Se o cancelamento de ruído vier antes, o "Testar
microfone" dele usa a mesma captura.

## Comments
- Em parte, no PR do limiar: o botão "Testar microfone" (fora da chamada) abre a captura pelo
  `cpal` (`desktop/src/mic_test.rs`), mostra o medidor e toca o microfone na saída já com o
  limiar, para a pessoa se ouvir. O que falta desta issue: o medidor sem clicar no teste, ao
  abrir a aba. Talvez não precise mais; decidir na triagem.
