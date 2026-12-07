CREATE TABLE install_locations (id TEXT PRIMARY KEY, path TEXT);
CREATE TABLE games (id INTEGER PRIMARY KEY, title TEXT, classification TEXT);
CREATE TABLE caves (
  id TEXT PRIMARY KEY,
  game_id INTEGER,
  upload_id INTEGER,
  install_location_id TEXT,
  install_folder_name TEXT,
  installed_at TEXT
);
INSERT INTO install_locations VALUES ('loc-1', 'C:\Users\Player\AppData\Roaming\itch\apps');
INSERT INTO games VALUES (1001, 'Example Jam Game', 'game');
INSERT INTO games VALUES (1002, 'Sneaky', 'game');
INSERT INTO caves VALUES ('cave-aaaa', 1001, 5, 'loc-1', 'example-jam-game', '2026-01-01');
INSERT INTO caves VALUES ('cave-bbbb', 1002, 6, 'loc-1', '..\outside', '2026-01-01');
