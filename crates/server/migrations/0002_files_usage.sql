-- Квоты файлов
CREATE TABLE IF NOT EXISTS files_usage (
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  size BIGINT NOT NULL,
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint,
  PRIMARY KEY (user_id, name)
);
