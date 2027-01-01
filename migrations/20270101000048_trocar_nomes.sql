-- Trocar o `@`: de quanto em quanto tempo, e por quanto tempo o antigo fica guardado.

-- Nula até a primeira troca.
ALTER TABLE users ADD COLUMN username_changed_at TIMESTAMPTZ;

-- De quem era o nome: só ele o tem de volta antes do `free_at`.
ALTER TABLE retired_usernames ADD COLUMN user_id UUID REFERENCES users (id) ON DELETE SET NULL;
CREATE INDEX retired_usernames_user_idx ON retired_usernames (user_id);
-- Quando qualquer um pode usá-lo. Nula é nunca: os nomes de antes do login separado.
ALTER TABLE retired_usernames ADD COLUMN free_at TIMESTAMPTZ;

-- Os que já estão lá são os nomes que viraram login, e até aqui nenhuma conta podia trocar o seu.
UPDATE retired_usernames r SET user_id = u.id FROM users u WHERE u.login = r.username;
