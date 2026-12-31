-- O resto do perfil: o status escolhido, o nome na Steam, os jogos favoritos e o banner.
--
-- O banner segue a mesma regra da foto: o JPEG é gerado pelo servidor, e o id muda a cada troca.
ALTER TABLE users
    ADD COLUMN status    TEXT NOT NULL DEFAULT 'available'
        CHECK (status IN ('available', 'away', 'busy', 'invisible')),
    ADD COLUMN steam     TEXT NOT NULL DEFAULT '' CHECK (char_length(steam) <= 32),
    ADD COLUMN games     TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(games) <= 6),
    ADD COLUMN banner_id UUID UNIQUE,
    ADD COLUMN banner    BYTEA,
    ADD CONSTRAINT users_banner_check CHECK ((banner_id IS NULL) = (banner IS NULL));
