-- Парольная альтернатива email-кодам (argon2)
ALTER TABLE users ADD COLUMN IF NOT EXISTS password_hash TEXT;
