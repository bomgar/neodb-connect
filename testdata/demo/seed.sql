-- querymoon demo database (SQLite). Build with `just demo-db` → testdata/demo/demo.sqlite.
--
-- A small shop, generated deterministically (recursive CTEs + modular arithmetic,
-- no random()), so every build has the same contents. Useful for exercising the app:
--
--   categories   12 rows, self-reference (parent_id), NULL parents
--   products     120 rows, price REAL, cost as TEXT decimal, unicode/emoji names,
--                NULL descriptions, a small BLOB (image) on some rows
--   customers    300 rows, unicode names, NULL phones, created_at timestamps
--   employees    25 rows, self-referencing manager_id (one root with NULL)
--   orders       2 000 rows (more than one page at the default page size of 500),
--                dates, NULL shipped_at
--   order_items  ~6 000 rows, composite primary key, WITHOUT ROWID
--   documents    a few rows incl. a > 10 000 character text and a BLOB
--   notes        small scratch table for DML tests (INSERT … RETURNING, UPDATE, DELETE)
--   audit_log    filled by the trigger orders_status_audit (BEGIN … END body)
--   views        order_totals, customer_summary
--
-- Foreign keys are declared; SQLite enforces them only with PRAGMA foreign_keys = ON.

PRAGMA foreign_keys = ON;

BEGIN;

CREATE TABLE categories (
    id        INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES categories (id),
    name      TEXT NOT NULL UNIQUE
);

INSERT INTO categories (id, parent_id, name) VALUES
    (1, NULL, 'Kitchen'),
    (2, 1, 'Cookware'),
    (3, 1, 'Coffee & Tea'),
    (4, NULL, 'Office'),
    (5, 4, 'Paper'),
    (6, 4, 'Writing'),
    (7, NULL, 'Garden'),
    (8, 7, 'Tools'),
    (9, 7, 'Seeds & Plants'),
    (10, NULL, 'Électronique'),
    (11, 10, 'Cables'),
    (12, NULL, 'Bücher');

CREATE TABLE products (
    id           INTEGER PRIMARY KEY,
    category_id  INTEGER NOT NULL REFERENCES categories (id),
    sku          TEXT NOT NULL UNIQUE,
    name         TEXT NOT NULL,
    description  TEXT,
    price        REAL NOT NULL,         -- decimal as REAL
    cost         TEXT NOT NULL,         -- decimal as TEXT ('12.50')
    weight_kg    REAL,
    discontinued INTEGER NOT NULL DEFAULT 0 CHECK (discontinued IN (0, 1)),
    image        BLOB
);

INSERT INTO products (id, category_id, sku, name, description, price, cost, weight_kg, discontinued, image)
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 120),
adjectives(k, word) AS (VALUES
    (0, 'Classic'), (1, 'Deluxe'), (2, 'Compact'), (3, 'Größer'), (4, 'Petit'),
    (5, 'Eco'), (6, 'Pro'), (7, 'Vintage'), (8, 'Smart'), (9, 'Ultra')),
nouns(k, word) AS (VALUES
    (0, 'Mug ☕'), (1, 'Pan'), (2, 'Notebook'), (3, 'Pen'), (4, 'Spade'),
    (5, 'Seed Kit 🌱'), (6, 'USB-C Cable'), (7, 'Kaffeemühle'), (8, 'Théière'), (9, 'Roman 📖'),
    (10, 'Kettle'), (11, '急須 (teapot)'))
SELECT
    i,
    2 + (i * 7) % 11,
    printf('SKU-%05d', i * 37),
    (SELECT word FROM adjectives WHERE k = i % 10) || ' ' || (SELECT word FROM nouns WHERE k = (i * 5) % 12),
    CASE WHEN i % 4 = 0 THEN NULL
         ELSE 'Item ' || i || ': sturdy, well made and '
              || CASE i % 3 WHEN 0 THEN 'dishwasher-safe.' WHEN 1 THEN 'made in Europe.' ELSE 'très élégant.' END
    END,
    round(2.99 + ((i * 7919) % 20000) / 100.0, 2),
    printf('%.2f', (1.5 + ((i * 7919) % 20000) / 100.0) * 0.55),
    CASE WHEN i % 9 = 0 THEN NULL ELSE ((i * 131) % 5000) / 1000.0 END,
    CASE WHEN i % 17 = 0 THEN 1 ELSE 0 END,
    CASE WHEN i % 10 = 0 THEN X'89504E470D0A1A0A0000000D49484452000000010000000108060000001F15C489' END
FROM n;

CREATE TABLE customers (
    id         INTEGER PRIMARY KEY,
    first_name TEXT NOT NULL,
    last_name  TEXT NOT NULL,
    email      TEXT NOT NULL UNIQUE,
    phone      TEXT,
    country    TEXT NOT NULL,
    created_at TEXT NOT NULL            -- ISO 8601 timestamp
);

INSERT INTO customers (id, first_name, last_name, email, phone, country, created_at)
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300),
firsts(k, name) AS (VALUES
    (0, 'Anna'), (1, 'Jörg'), (2, 'Zoë'), (3, 'José'), (4, 'Siobhán'), (5, 'Łukasz'),
    (6, 'Ольга'), (7, 'Yuki'), (8, 'Søren'), (9, 'Amélie'), (10, 'Mehmet'), (11, 'Chloé'),
    (12, 'Björn'), (13, 'Priya'), (14, 'Noah'), (15, 'Ingrid'), (16, 'Ali'), (17, 'Emma')),
lasts(k, name) AS (VALUES
    (0, 'Müller'), (1, 'García'), (2, 'Nowak'), (3, 'O''Brien'), (4, 'Иванова'), (5, '田中'),
    (6, 'Schmidt'), (7, 'Dubois'), (8, 'Jensen'), (9, 'Rossi'), (10, 'Yılmaz'), (11, 'Smith'),
    (12, 'Ångström')),
countries(k, code) AS (VALUES
    (0, 'DE'), (1, 'FR'), (2, 'ES'), (3, 'PL'), (4, 'GB'), (5, 'JP'), (6, 'SE'), (7, 'IT'), (8, 'US'))
SELECT
    i,
    (SELECT name FROM firsts WHERE k = i % 18),
    (SELECT name FROM lasts WHERE k = (i * 7) % 13),
    printf('customer%03d@example.com', i),
    CASE WHEN i % 5 = 0 THEN NULL ELSE printf('+49 30 %07d', (i * 104729) % 10000000) END,
    (SELECT code FROM countries WHERE k = (i * 4) % 9),
    datetime('2022-01-01 08:00:00', '+' || ((i * 7919) % 1000) || ' days', '+' || ((i * 6151) % 36000) || ' seconds')
FROM n;

CREATE TABLE employees (
    id         INTEGER PRIMARY KEY,
    manager_id INTEGER REFERENCES employees (id),
    name       TEXT NOT NULL,
    title      TEXT NOT NULL,
    hired_on   TEXT NOT NULL,           -- ISO 8601 date
    salary     REAL
);

INSERT INTO employees (id, manager_id, name, title, hired_on, salary) VALUES
    (1, NULL, 'Margarethe Wolff', 'CEO', '2015-03-01', 182000.00),
    (2, 1, 'Dániel Kővári', 'Head of Sales', '2016-07-15', 121500.00),
    (3, 1, 'Fatima Haddad', 'Head of Operations', '2017-01-09', 118000.00),
    (4, 2, 'Lars Eriksson', 'Sales Lead', '2018-04-03', 86000.00),
    (5, 2, 'Céline Moreau', 'Sales Lead', '2019-02-11', 84500.00),
    (6, 3, 'Kenji Watanabe', 'Warehouse Lead', '2018-09-24', 72000.00),
    (7, 3, 'Ewa Kowalska', 'Support Lead', '2020-05-18', 70500.00);

INSERT INTO employees (id, manager_id, name, title, hired_on, salary)
WITH RECURSIVE n(i) AS (SELECT 8 UNION ALL SELECT i + 1 FROM n WHERE i < 25)
SELECT
    i,
    4 + i % 4,
    'Employee ' || i,
    CASE i % 4 WHEN 0 THEN 'Sales Rep' WHEN 1 THEN 'Sales Rep' WHEN 2 THEN 'Picker' ELSE 'Support Agent' END,
    date('2019-01-01', '+' || ((i * 389) % 2000) || ' days'),
    CASE WHEN i % 7 = 0 THEN NULL ELSE 42000 + (i * 1237) % 20000 END
FROM n;

CREATE TABLE orders (
    id          INTEGER PRIMARY KEY,
    customer_id INTEGER NOT NULL REFERENCES customers (id),
    employee_id INTEGER REFERENCES employees (id),
    status      TEXT NOT NULL CHECK (status IN ('new', 'paid', 'shipped', 'delivered', 'cancelled')),
    ordered_at  TEXT NOT NULL,          -- ISO 8601 timestamp
    shipped_at  TEXT,                   -- NULL until shipped
    note        TEXT
);

INSERT INTO orders (id, customer_id, employee_id, status, ordered_at, shipped_at, note)
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000),
o(i, status, ordered_at) AS (
    SELECT
        i,
        CASE (i * 13) % 20
            WHEN 0 THEN 'cancelled' WHEN 1 THEN 'new' WHEN 2 THEN 'new' WHEN 3 THEN 'paid'
            WHEN 4 THEN 'paid' WHEN 5 THEN 'shipped' WHEN 6 THEN 'shipped' ELSE 'delivered' END,
        datetime('2023-01-01 00:00:00', '+' || (i * 730 / 2000) || ' days', '+' || ((i * 7919) % 86400) || ' seconds')
    FROM n)
SELECT
    i,
    1 + (i * 7919) % 300,
    CASE WHEN i % 11 = 0 THEN NULL ELSE 8 + (i * 31) % 18 END,
    status,
    ordered_at,
    CASE WHEN status IN ('shipped', 'delivered') THEN datetime(ordered_at, '+' || (1 + i % 5) || ' days') END,
    CASE WHEN i % 23 = 0 THEN 'Please ring twice — Bitte zweimal klingeln.'
         WHEN i % 37 = 0 THEN 'Gift wrap 🎁'
    END
FROM o;

CREATE TABLE order_items (
    order_id   INTEGER NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    line_no    INTEGER NOT NULL,
    product_id INTEGER NOT NULL REFERENCES products (id),
    quantity   INTEGER NOT NULL CHECK (quantity > 0),
    unit_price REAL NOT NULL,
    discount   TEXT NOT NULL DEFAULT '0.00',   -- decimal as TEXT
    PRIMARY KEY (order_id, line_no)
) WITHOUT ROWID;

INSERT INTO order_items (order_id, line_no, product_id, quantity, unit_price, discount)
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000),
l(j) AS (SELECT 1 UNION ALL SELECT j + 1 FROM l WHERE j < 5)
SELECT
    n.i,
    l.j,
    p.id,
    1 + (n.i * 17 + l.j * 5) % 4,
    p.price,
    CASE WHEN (n.i + l.j) % 8 = 0 THEN '0.10' ELSE '0.00' END
FROM n
JOIN l ON l.j <= 1 + (n.i * 7) % 5
JOIN products AS p ON p.id = 1 + (n.i * 31 + l.j * 47) % 120
ORDER BY n.i, l.j;

CREATE INDEX products_category_idx ON products (category_id);
CREATE INDEX customers_country_idx ON customers (country);
CREATE INDEX orders_customer_idx ON orders (customer_id);
CREATE INDEX orders_ordered_at_idx ON orders (ordered_at);
CREATE INDEX order_items_product_idx ON order_items (product_id);

CREATE TABLE documents (
    id         INTEGER PRIMARY KEY,
    title      TEXT NOT NULL,
    mime_type  TEXT NOT NULL,
    body       TEXT,
    data       BLOB,
    updated_at TEXT NOT NULL DEFAULT '2024-06-01 12:00:00'
);

INSERT INTO documents (id, title, mime_type, body, data) VALUES
    (1, 'Short note', 'text/plain', 'Hello, querymoon! Grüße aus Berlin. こんにちは。', NULL),
    (2, 'Empty body', 'text/plain', '', NULL),
    (3, 'Binary only', 'application/octet-stream', NULL, X'00010203FEFF7F80DEADBEEF');

-- A long text (> 10 000 characters): exercises cell clipping vs. full copy/export.
INSERT INTO documents (id, title, mime_type, body, data)
WITH RECURSIVE r(i, s) AS (
    SELECT 1, 'Line 1: The quick brown fox jumps over the lazy dog. Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.'
    UNION ALL
    SELECT i + 1, s || char(10) || 'Line ' || (i + 1)
        || ': The quick brown fox jumps over the lazy dog. Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.'
    FROM r WHERE i < 150)
SELECT 4, 'Long text (150 lines)', 'text/plain', s, NULL FROM r WHERE i = 150;

CREATE TABLE notes (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT NOT NULL,
    body       TEXT,
    pinned     INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

INSERT INTO notes (title, body, pinned, created_at) VALUES
    ('Try INSERT … RETURNING', 'INSERT INTO notes (title) VALUES (''hi'') RETURNING *;', 1, '2024-06-01T09:00:00.000Z'),
    ('Try UPDATE', NULL, 0, '2024-06-02T10:30:00.000Z');

CREATE TABLE audit_log (
    id         INTEGER PRIMARY KEY,
    order_id   INTEGER NOT NULL,
    old_status TEXT,
    new_status TEXT,
    changed_at TEXT NOT NULL
);

-- Records status changes of orders. The BEGIN … END body contains semicolons,
-- which the statement splitter must keep together.
CREATE TRIGGER orders_status_audit
AFTER UPDATE OF status ON orders
FOR EACH ROW
WHEN OLD.status IS NOT NEW.status
BEGIN
    INSERT INTO audit_log (order_id, old_status, new_status, changed_at)
    VALUES (OLD.id, OLD.status, NEW.status, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
    UPDATE orders SET shipped_at = coalesce(shipped_at, strftime('%Y-%m-%d %H:%M:%S', 'now'))
    WHERE id = NEW.id AND NEW.status = 'shipped';
END;

CREATE VIEW order_totals AS
SELECT
    o.id AS order_id,
    o.customer_id,
    o.status,
    o.ordered_at,
    count(*) AS lines,
    sum(i.quantity) AS items,
    round(sum(i.quantity * i.unit_price * (1 - CAST(i.discount AS REAL))), 2) AS total
FROM orders AS o
JOIN order_items AS i ON i.order_id = o.id
GROUP BY o.id;

CREATE VIEW customer_summary AS
SELECT
    c.id AS customer_id,
    c.first_name || ' ' || c.last_name AS name,
    c.country,
    count(t.order_id) AS orders,
    coalesce(round(sum(t.total), 2), 0) AS revenue,
    max(t.ordered_at) AS last_order_at
FROM customers AS c
LEFT JOIN order_totals AS t ON t.customer_id = c.id AND t.status <> 'cancelled'
GROUP BY c.id;

COMMIT;
