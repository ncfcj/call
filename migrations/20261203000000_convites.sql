-- Convites gerados pelo dono ou por um moderador: vencem em `expires_at` e, com `max_uses`,
-- acabam na última entrada. O código fixo (`guilds.invite_code`) continua valendo.

CREATE TABLE guild_invites (
    code       TEXT PRIMARY KEY,
    guild_id   UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    created_by UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    max_uses   INTEGER CHECK (max_uses > 0),
    uses       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX guild_invites_guild_idx ON guild_invites (guild_id);
