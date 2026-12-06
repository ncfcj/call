-- Observação de quem gera o convite e quando ele foi revogado. Revogar não apaga a linha: o
-- convite fica no histórico do diálogo, e o expurgo o apaga 30 dias depois de vencer.
ALTER TABLE guild_invites
    ADD COLUMN note TEXT,
    ADD COLUMN revoked_at TIMESTAMPTZ;
