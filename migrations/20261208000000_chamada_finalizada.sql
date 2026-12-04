-- A chamada atendida também fica registrada na conversa quando acaba.
ALTER TABLE messages DROP CONSTRAINT messages_kind_check;
ALTER TABLE messages ADD CONSTRAINT messages_kind_check
    CHECK (kind IN ('text', 'call_missed', 'call_ended'));
