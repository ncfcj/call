-- O código fixo de cada servidor foi aposentado: só os convites gerados (`guild_invites`) dão
-- entrada. O campo `invite_code` continua no JSON do servidor, sempre vazio, para os apps antigos.
ALTER TABLE guilds DROP COLUMN invite_code;
