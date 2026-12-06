# 0002: Os sons de entrada e saída são PCM enviado pelo app e guardado no Postgres

Status: aceito (06/12/2026)

## Contexto

Cada pessoa escolhe um som de entrada e um de saída, de até 3 s, que os outros ouvem quando ela
entra ou sai de uma sala de voz. O arquivo vem de qualquer um, então o servidor não pode confiar
nele. A spec (`sons-de-entrada-e-saida`) previa decodificar MP3, OGG e WAV no servidor e pedia
decidir onde guardar antes de liberar.

## Decisão

- **O app decodifica, o servidor só confere.** O desktop já decodifica áudio para o toque da
  chamada (`symphonia`). Ele converte o arquivo para PCM de 16 bits, mono, 24 kHz, sem cabeçalho,
  e envia só as amostras. O servidor confere o tamanho (até 3 s, 144 KB), o número par de bytes e
  que não é silêncio, e normaliza o volume. Não há formato nenhum para interpretar no servidor:
  executável renomeado, poliglota ou metadado não têm onde entrar.
- **Postgres, na tabela `user_sounds`:** até 144 KB por som, ~288 KB por pessoa com os dois.
  O padrão não ocupa nada, porque é gerado no app.
- **Entrega:** `GET /user-sounds/{id}` devolve as mesmas amostras, só para quem tem um servidor
  em comum com o dono. O id muda a cada troca, então o app guarda os sons pelo id.

## Alternativas descartadas

- **Decodificar no servidor (`symphonia` com limites):** mais código exposto a arquivo hostil
  no servidor, sem ganho: o app precisa decodificar de qualquer jeito para tocar.
- **Opus:** ~25 KB por som, mas pede um encoder em C (`libopus`) no servidor ou no app.
- **Object storage:** mais uma peça de infraestrutura para poucos KB por pessoa.

## Consequências

- Com 1.000 pessoas personalizando os dois sons, são ~288 MB no banco. Antes disso, trocar
  para Opus ou para um object storage, mantendo a rota `GET /user-sounds/{id}`.
- O app web (congelado) não envia sons; ele só ignora os campos novos do `VoiceState`.
