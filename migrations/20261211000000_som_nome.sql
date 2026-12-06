-- O nome do arquivo de cada som, só para a pessoa reconhecer nas Configurações.
ALTER TABLE user_sounds ADD COLUMN name TEXT NOT NULL DEFAULT 'som';
