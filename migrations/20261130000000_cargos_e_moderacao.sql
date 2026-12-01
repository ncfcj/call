-- Governança (issue 01): cargo de cada membro, timeout, os interruptores do dono para os
-- moderadores e o registro das ações de moderação. O dono continua sendo guilds.owner_id.

ALTER TABLE guild_members
    ADD COLUMN role          TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('member', 'moderator')),
    ADD COLUMN timeout_until TIMESTAMPTZ;

ALTER TABLE guilds
    ADD COLUMN mods_can_kick              BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN mods_can_timeout           BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN mods_can_remove_from_voice BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN mods_can_restrict_channels BOOLEAN NOT NULL DEFAULT false;

-- Quem fez o quê em quem. Sem tela ainda; serve para o dono e os moderadores consultarem depois.
CREATE TABLE moderation_log (
    id         UUID PRIMARY KEY,
    guild_id   UUID NOT NULL REFERENCES guilds (id) ON DELETE CASCADE,
    actor_id   UUID REFERENCES users (id) ON DELETE SET NULL,
    target_id  UUID REFERENCES users (id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    detail     TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX moderation_log_guild_idx ON moderation_log (guild_id, id DESC);
