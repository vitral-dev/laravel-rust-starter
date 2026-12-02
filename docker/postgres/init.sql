-- Runs once, when the Postgres volume is created. POSTGRES_DB already created `vitral` (the engine's).
-- `laravel` holds only Laravel's own tables (sessions, cache, jobs, users): messages live in Vitral.
CREATE DATABASE laravel OWNER vitral;
