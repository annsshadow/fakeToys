-- Migration 129: backfill calendar ownership columns and enforce NOT NULL.
-- cal_calendar.createor / cal_event.createor were nullable (added in 042),
-- which lets legacy rows bypass the owner gate. Prefer the canonical
-- createor, then the historical creator_person/creator columns, then the
-- owning calendar for events, and finally '' (admin-only legacy marker).

UPDATE "cal_calendar"
SET "createor" = COALESCE(
    NULLIF(BTRIM("createor"), ''),
    NULLIF(BTRIM("creator_person"), ''),
    NULLIF(BTRIM("creator"), ''),
    ''
)
WHERE "createor" IS NULL OR BTRIM("createor") = '';

ALTER TABLE "cal_calendar" ALTER COLUMN "createor" SET NOT NULL;

UPDATE "cal_event" e
SET "createor" = COALESCE(
    NULLIF(BTRIM(e."createor"), ''),
    NULLIF(BTRIM(e."creator_person"), ''),
    NULLIF(BTRIM(e."creator"), ''),
    NULLIF(BTRIM(cal."createor"), ''),
    ''
)
FROM "cal_calendar" cal
WHERE cal."id" = e."calendar_id"
  AND (e."createor" IS NULL OR BTRIM(e."createor") = '');

UPDATE "cal_event"
SET "createor" = ''
WHERE "createor" IS NULL OR BTRIM("createor") = '';

ALTER TABLE "cal_event" ALTER COLUMN "createor" SET NOT NULL;
