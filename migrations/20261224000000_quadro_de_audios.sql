-- O quadro de áudios: os sons do servidor, que qualquer membro na voz toca para todos do canal
-- (PCM de 16 bits, mono, 24 kHz, até 5 s, como os `user_sounds`).
CREATE TABLE guild_sounds (
    id         UUID PRIMARY KEY,
    guild_id   UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    pcm        BYTEA NOT NULL,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX guild_sounds_guild_idx ON guild_sounds (guild_id);

-- Os moderadores renomeiam e apagam os sons dos outros.
ALTER TABLE guilds ADD COLUMN mods_can_manage_sounds BOOLEAN NOT NULL DEFAULT false;
