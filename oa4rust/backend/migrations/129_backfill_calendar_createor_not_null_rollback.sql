-- Rollback for Migration 129: drop NOT NULL (the data backfill is not reversed).
ALTER TABLE "cal_calendar" ALTER COLUMN "createor" DROP NOT NULL;
ALTER TABLE "cal_event" ALTER COLUMN "createor" DROP NOT NULL;
