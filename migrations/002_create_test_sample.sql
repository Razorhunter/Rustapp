CREATE TABLE "test_sample" (
    "id" BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    "name" VARCHAR(255) NOT NULL CHECK (length(trim("name")) > 0)
);
