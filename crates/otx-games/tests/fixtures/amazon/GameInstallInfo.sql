CREATE TABLE DbSet (
  Id TEXT PRIMARY KEY,
  ProductTitle TEXT,
  InstallDirectory TEXT,
  Installed INTEGER,
  InstallDate TEXT
);
INSERT INTO DbSet VALUES ('amzn1.adg.product.0000-example', 'Example Galaxy', 'C:\Amazon Games\Library\Example Galaxy', 1, '2026-01-01');
INSERT INTO DbSet VALUES ('amzn1.adg.product.1111-removed', 'Removed Game', 'C:\Amazon Games\Library\Removed Game', 0, '2025-01-01');
INSERT INTO DbSet VALUES ('bad id/../x', 'Bad', 'C:\Amazon Games\Library\Bad', 1, '2025-01-01');
