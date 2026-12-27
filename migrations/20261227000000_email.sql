-- O e-mail da conta, os códigos mandados a ele e o nome do aparelho de cada sessão.

-- Só entra aqui depois de confirmado pelo código. Nulo nas contas de antes, até a pessoa adicionar.
ALTER TABLE users ADD COLUMN email TEXT CHECK (char_length(email) <= 254);
CREATE UNIQUE INDEX users_email_key ON users (lower(email));

-- Um pedido de código (o "desafio" que o app devolve junto com o código).
CREATE TABLE email_codes (
    id         UUID PRIMARY KEY,
    purpose    TEXT NOT NULL CHECK (purpose IN ('signup', 'login', 'email', 'reset')),
    -- Nulo no cadastro, e no "Esqueci a senha" de uma conta que não existe.
    user_id    UUID REFERENCES users (id) ON DELETE CASCADE,
    -- Para onde vai. Nulo quando não há para quem mandar.
    email      TEXT,
    -- Quem gasta o limite de envios: a conta ou, num pedido sem conta, o que a pessoa digitou.
    limit_key  TEXT NOT NULL,
    -- HMAC do código. Nulo num desafio de fachada: nenhum código o resolve, e quem pediu não fica
    -- sabendo se a conta existe.
    code_hash  BYTEA,
    attempts   INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX email_codes_user_idx ON email_codes (user_id);

-- O cadastro à espera do código: a conta só existe depois dele.
CREATE TABLE pending_signups (
    code_id       UUID PRIMARY KEY REFERENCES email_codes (id) ON DELETE CASCADE,
    login         TEXT NOT NULL,
    username      TEXT NOT NULL,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL
);

ALTER TABLE refresh_tokens ADD COLUMN device TEXT;
