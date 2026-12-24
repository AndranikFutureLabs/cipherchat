-- CipherChat v0.2 — схема БД (совместима с таблицами v0.1)
CREATE TABLE IF NOT EXISTS users (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  email VARCHAR(255) UNIQUE NOT NULL,
  display_name VARCHAR(255) NOT NULL,
  username VARCHAR(64) UNIQUE,
  avatar_url TEXT,
  name_color VARCHAR(16),
  birth_date VARCHAR(10),
  public_key TEXT,
  status VARCHAR(20) DEFAULT 'offline',
  last_seen BIGINT DEFAULT 0,
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint
);

CREATE TABLE IF NOT EXISTS email_codes (
  email VARCHAR(255) NOT NULL,
  code VARCHAR(10) NOT NULL,
  purpose VARCHAR(10) NOT NULL,
  display_name VARCHAR(255),
  expires_at BIGINT NOT NULL,
  used BOOLEAN DEFAULT false,
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint,
  PRIMARY KEY (email, code, purpose)
);

CREATE TABLE IF NOT EXISTS chats (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  type VARCHAR(10) NOT NULL,
  name VARCHAR(255),
  avatar_url TEXT,
  discussion_chat_id UUID,
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint,
  updated_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint
);

CREATE TABLE IF NOT EXISTS chat_participants (
  chat_id UUID NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role VARCHAR(20) DEFAULT 'member',
  joined_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint,
  last_read_at BIGINT DEFAULT 0,
  PRIMARY KEY (chat_id, user_id)
);

CREATE TABLE IF NOT EXISTS messages (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  chat_id UUID NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  sender_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  type VARCHAR(20) DEFAULT 'text',
  content JSONB,
  encrypted_content TEXT,
  reply_to UUID REFERENCES messages(id),
  post_id UUID,
  client_msg_id VARCHAR(64),
  status VARCHAR(20) DEFAULT 'sent',
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint,
  delivered_at BIGINT,
  read_at BIGINT,
  edited_at BIGINT,
  deleted_at BIGINT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_messages_client_msg_id
  ON messages(sender_id, client_msg_id) WHERE client_msg_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_messages_chat_id_created ON messages(chat_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_chat_participants_user ON chat_participants(user_id);
CREATE INDEX IF NOT EXISTS idx_messages_post_id ON messages(post_id) WHERE post_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS prekey_bundles (
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  registration_id INTEGER NOT NULL,
  identity_key TEXT NOT NULL,
  prekey_id INTEGER NOT NULL,
  prekey_public TEXT NOT NULL,
  signed_prekey_id INTEGER NOT NULL,
  signed_prekey_public TEXT NOT NULL,
  signature TEXT NOT NULL,
  PRIMARY KEY (user_id, prekey_id)
);

CREATE TABLE IF NOT EXISTS calls (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  chat_id UUID NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  type VARCHAR(10) NOT NULL,
  status VARCHAR(20) DEFAULT 'ringing',
  initiator_id UUID NOT NULL REFERENCES users(id),
  started_at BIGINT,
  ended_at BIGINT,
  duration BIGINT,
  created_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM NOW()) * 1000)::bigint
);
