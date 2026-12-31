-- As imagens das mensagens (ver `proto::image` e o ADR 0006). A linha nasce no envio, sem mensagem, e a
-- mensagem a leva depois; a que ninguém levou em 1 hora é apagada. A mensagem que vence leva as suas.
CREATE TABLE message_images (
    id          UUID PRIMARY KEY,
    channel_id  UUID NOT NULL REFERENCES channels (id) ON DELETE CASCADE,
    uploader_id UUID REFERENCES users (id) ON DELETE SET NULL,
    message_id  UUID REFERENCES messages (id) ON DELETE CASCADE,
    -- A ordem dentro da mensagem.
    position    SMALLINT NOT NULL DEFAULT 0,
    width       INTEGER NOT NULL,
    height      INTEGER NOT NULL,
    -- O tamanho da imagem e o que ela ocupa com a miniatura, para os tetos de espaço.
    bytes       INTEGER NOT NULL,
    stored      INTEGER NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX message_images_message_idx ON message_images (message_id, position);
CREATE INDEX message_images_channel_idx ON message_images (channel_id);
CREATE INDEX message_images_uploader_idx ON message_images (uploader_id);

-- Os arquivos à parte: o backup diário leva esta tabela sem as linhas (deploy/wsl/backup.sh), e a
-- conversa restaurada ainda sabe que ali havia uma imagem. Nenhuma outra pode referenciá-la.
CREATE TABLE message_image_files (
    image_id UUID PRIMARY KEY REFERENCES message_images (id) ON DELETE CASCADE,
    jpeg     BYTEA NOT NULL,
    thumb    BYTEA NOT NULL
);
-- Sem compressão (o JPEG já é comprimido), ler um pedaço do meio não lê a imagem inteira.
ALTER TABLE message_image_files ALTER COLUMN jpeg SET STORAGE EXTERNAL;
ALTER TABLE message_image_files ALTER COLUMN thumb SET STORAGE EXTERNAL;
