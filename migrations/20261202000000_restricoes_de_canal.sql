-- Governança (issue 04): quem não pode escrever ou modificar mensagens num canal de texto.
-- Uma linha por alvo e por canal: o alvo é um cargo (target_role) ou uma pessoa (target_user).
-- Vale a soma: basta o cargo ou a pessoa estar restrita. O dono nunca é restringido.

CREATE TABLE channel_restrictions (
    channel_id  UUID NOT NULL REFERENCES channels (id) ON DELETE CASCADE,
    target_role TEXT CHECK (target_role IN ('member', 'moderator')),
    target_user UUID REFERENCES users (id) ON DELETE CASCADE,
    deny_send   BOOLEAN NOT NULL DEFAULT false,
    deny_modify BOOLEAN NOT NULL DEFAULT false,
    CHECK ((target_role IS NULL) <> (target_user IS NULL))
);
CREATE UNIQUE INDEX channel_restrictions_role_idx
    ON channel_restrictions (channel_id, target_role) WHERE target_role IS NOT NULL;
CREATE UNIQUE INDEX channel_restrictions_user_idx
    ON channel_restrictions (channel_id, target_user) WHERE target_user IS NOT NULL;
