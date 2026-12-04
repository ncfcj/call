-- O tipo da mensagem: texto de alguém, ou o registro de uma chamada privada, gravado pelo
-- servidor com quem ligou como autor.
ALTER TABLE messages ADD COLUMN kind TEXT NOT NULL DEFAULT 'text'
    CHECK (kind IN ('text', 'call_missed'));
