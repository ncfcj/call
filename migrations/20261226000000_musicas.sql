-- A biblioteca de músicas de cada servidor (ver `proto::music`): Opus de taxa constante, até 10 min.
-- O backup diário leva a tabela sem as linhas (deploy/wsl/backup.sh): nenhuma outra pode
-- referenciá-la.
CREATE TABLE music_tracks (
    id         UUID PRIMARY KEY,
    guild_id   UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    artist     TEXT,
    -- Quantos pacotes de 20 ms e 320 bytes há em `audio`.
    packets    INTEGER NOT NULL,
    audio      BYTEA NOT NULL,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX music_tracks_guild_idx ON music_tracks (guild_id);

-- Sem compressão (o Opus já é comprimido), ler um pedaço do meio não lê a faixa inteira.
ALTER TABLE music_tracks ALTER COLUMN audio SET STORAGE EXTERNAL;
