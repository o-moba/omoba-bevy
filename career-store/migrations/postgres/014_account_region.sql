-- The matching regional migration executable inserts the row in this same
-- transaction. Its runtime roles have SELECT only, so they cannot rebind the DB.
CREATE TABLE career_account_region (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    region text NOT NULL CHECK (region IN ('global', 'ru', 'cn'))
);
INSERT INTO career_schema_version VALUES (14);
