-- O perfil: a foto e o texto "sobre".
--
-- `avatar` é o JPEG que o servidor gerou a partir dos pixels que o app mandou, e `avatar_id` muda a
-- cada troca. A imagem fica fora da linha (TOAST), então ler um usuário não a carrega.
ALTER TABLE users
    ADD COLUMN about     TEXT NOT NULL DEFAULT '' CHECK (char_length(about) <= 250),
    ADD COLUMN avatar_id UUID UNIQUE,
    ADD COLUMN avatar    BYTEA,
    ADD CONSTRAINT users_avatar_check CHECK ((avatar_id IS NULL) = (avatar IS NULL));
