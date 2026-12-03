-- Conversas privadas (ADR 0001): um canal sem servidor, do tipo `dm`, entre duas pessoas. As
-- mensagens ficam em `messages`, como as dos canais.

ALTER TABLE channels ALTER COLUMN guild_id DROP NOT NULL;
ALTER TABLE channels DROP CONSTRAINT channels_kind_check;
ALTER TABLE channels ADD CONSTRAINT channels_kind_check CHECK (kind IN ('text', 'voice', 'dm'));
-- Só a conversa privada fica sem servidor, e ela nunca tem um.
ALTER TABLE channels ADD CONSTRAINT channels_dm_has_no_guild CHECK ((kind = 'dm') = (guild_id IS NULL));

-- Os dois participantes, o de menor id primeiro: uma conversa só por par.
CREATE TABLE dm_channels (
    channel_id UUID PRIMARY KEY REFERENCES channels (id) ON DELETE CASCADE,
    user_low   UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    user_high  UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    CHECK (user_low < user_high),
    UNIQUE (user_low, user_high)
);
CREATE INDEX dm_channels_high_idx ON dm_channels (user_high);
