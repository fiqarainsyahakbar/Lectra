ALTER TABLE settings ADD COLUMN start_on_boot INTEGER NOT NULL DEFAULT 1;

CREATE TABLE IF NOT EXISTS grade_scales (
    letter TEXT PRIMARY KEY,
    points REAL NOT NULL CHECK (points >= 0.0 AND points <= 4.0),
    sort_order INTEGER NOT NULL
);

INSERT OR IGNORE INTO grade_scales (letter, points, sort_order) VALUES
    ('A',  4.00, 1),
    ('A-', 3.75, 2),
    ('AB', 3.50, 3),
    ('B+', 3.25, 4),
    ('B',  3.00, 5),
    ('B-', 2.75, 6),
    ('BC', 2.50, 7),
    ('C+', 2.25, 8),
    ('C',  2.00, 9),
    ('D',  1.00, 10),
    ('E',  0.00, 11);
