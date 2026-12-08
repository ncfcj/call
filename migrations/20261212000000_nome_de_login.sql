-- O nome de login separado do nome público (`username`, o `@nome` que todos veem).
--
-- Nas contas que já existem, o nome público de hoje vira o login (a pessoa continua entrando
-- igual), e o nome público passa a ser o antigo com 4 algarismos (ex.: `nilton4821`) até a
-- pessoa trocar. Os nomes antigos ficam reservados: ninguém novo os usa como nome público, para
-- não se passar por quem os tinha.

ALTER TABLE users ADD COLUMN login TEXT UNIQUE CHECK (char_length(login) BETWEEN 2 AND 32);

CREATE TABLE retired_usernames (
    username TEXT PRIMARY KEY
);

INSERT INTO retired_usernames (username) SELECT username FROM users;

DO $$
DECLARE
    u RECORD;
    candidate TEXT;
BEGIN
    FOR u IN SELECT id, username FROM users ORDER BY id LOOP
        LOOP
            candidate := left(u.username, 28) || (1000 + floor(random() * 9000))::int;
            EXIT WHEN NOT EXISTS (SELECT 1 FROM users WHERE username = candidate)
                  AND NOT EXISTS (SELECT 1 FROM retired_usernames WHERE username = candidate);
        END LOOP;
        UPDATE users SET login = u.username, username = candidate WHERE id = u.id;
    END LOOP;
END $$;

ALTER TABLE users ALTER COLUMN login SET NOT NULL;
