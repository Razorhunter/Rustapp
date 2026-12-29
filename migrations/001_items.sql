CREATE TABLE items (
 id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 sku VARCHAR(32) UNIQUE NOT NULL CHECK (sku ~ '^[A-Z0-9_-]+$'),
 name VARCHAR(100) NOT NULL CHECK (length(trim(name)) > 0),
 qty INTEGER NOT NULL CHECK (qty >= 0)
);
INSERT INTO items (sku,name,qty) VALUES
 ('NET-01','Kabel LAN Cat6',28),
 ('SSD-02','SSD NVMe 1 TB',4),
 ('USB-03','Hab USB-C',0),
 ('RAM-04','RAM DDR5 16 GB',12),
 ('KB-05','Papan kekunci mekanikal',3);
