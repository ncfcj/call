-- Até onde cada pessoa leu cada canal ou conversa privada, para ler num aparelho valer em todos.
-- `message_id` não é chave estrangeira: a mensagem lida é apagada pelo prazo, e a marca continua
-- valendo (os ids são ordenáveis por tempo).
CREATE TABLE channel_reads (
    user_id    UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    channel_id UUID NOT NULL REFERENCES channels (id) ON DELETE CASCADE,
    message_id UUID NOT NULL,
    PRIMARY KEY (user_id, channel_id)
);
CREATE INDEX channel_reads_channel_idx ON channel_reads (channel_id);
