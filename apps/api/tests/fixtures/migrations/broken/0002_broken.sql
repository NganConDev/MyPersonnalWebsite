-- Fixture: creates a table, then fails. The whole migration must roll back.
CREATE TABLE fixture_b (id integer);
SELECT * FROM relation_that_does_not_exist;
