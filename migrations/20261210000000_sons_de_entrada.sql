-- O som de entrada e o de saída de cada pessoa (PCM de 16 bits, mono, 24 kHz, até 3 s), tocado
-- para os outros quando ela entra ou sai de uma sala de voz. Trocar gera um id novo, e o antigo
-- deixa de existir (o app guarda os sons pelo id).
CREATE TABLE user_sounds (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('join', 'leave')),
    pcm BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, kind)
);
