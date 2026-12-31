-- +goose Up
-- +goose StatementBegin
-- #732: 修复 leaderboard_counts_delta 在 v_new IS NULL 分支的 2->1 误删整桶问题。
-- 原逻辑先 UPDATE cnt=cnt-1（2->1）再 DELETE cnt<=1，会把刚减到 1 的合法桶删掉。
-- 这里用与 v_old/v_new 均非空分支一致的 data-modifying CTE，保证 cnt=2 时只减为 1 不删除。
CREATE OR REPLACE FUNCTION leaderboard_counts_delta(
    p_kind TEXT, p_old BIGINT, p_new BIGINT, p_zero_counts BOOLEAN, p_user_id BIGINT
) RETURNS void AS $$
DECLARE
    v_old   BIGINT := p_old;
    v_new   BIGINT := p_new;
    v_shard SMALLINT := (p_user_id % 16)::smallint;
BEGIN
    IF NOT p_zero_counts THEN
        IF v_old IS NOT NULL AND v_old <= 0 THEN v_old := NULL; END IF;
        IF v_new IS NOT NULL AND v_new <= 0 THEN v_new := NULL; END IF;
    END IF;
    IF v_old IS NOT DISTINCT FROM v_new THEN
        RETURN;
    END IF;

    IF v_old IS NULL THEN
        INSERT INTO leaderboard_score_counts AS c (kind, score, shard, cnt)
        VALUES (p_kind, v_new, v_shard, 1)
        ON CONFLICT (kind, score, shard) DO UPDATE SET cnt = c.cnt + 1;
        RETURN;
    END IF;

    IF v_new IS NULL THEN
        -- 旧档只降不删（cnt 仍 > 0）时，UPDATE 命中即结束；
        -- cnt 原本就是 1 时 UPDATE 不命中，DELETE 收掉空行。
        WITH dec AS (
            UPDATE leaderboard_score_counts SET cnt = cnt - 1
             WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt > 1
            RETURNING 1
        )
        DELETE FROM leaderboard_score_counts
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt <= 1
           AND NOT EXISTS (SELECT 1 FROM dec);
        RETURN;
    END IF;

    -- 旧档只降不删（cnt 仍 > 0）时，UPDATE 命中即结束；
    -- cnt 原本就是 1 时 UPDATE 不命中，DELETE 收掉空行。
    WITH dec AS (
        UPDATE leaderboard_score_counts SET cnt = cnt - 1
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt > 1
        RETURNING 1
    ), del AS (
        DELETE FROM leaderboard_score_counts
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt <= 1
           AND NOT EXISTS (SELECT 1 FROM dec)
        RETURNING 1
    )
    INSERT INTO leaderboard_score_counts AS c (kind, score, shard, cnt)
    VALUES (p_kind, v_new, v_shard, 1)
    ON CONFLICT (kind, score, shard) DO UPDATE SET cnt = c.cnt + 1;
END;
$$ LANGUAGE plpgsql;
-- +goose StatementEnd

-- +goose Down
-- +goose StatementBegin
CREATE OR REPLACE FUNCTION leaderboard_counts_delta(
    p_kind TEXT, p_old BIGINT, p_new BIGINT, p_zero_counts BOOLEAN, p_user_id BIGINT
) RETURNS void AS $$
DECLARE
    v_old   BIGINT := p_old;
    v_new   BIGINT := p_new;
    v_shard SMALLINT := (p_user_id % 16)::smallint;
BEGIN
    IF NOT p_zero_counts THEN
        IF v_old IS NOT NULL AND v_old <= 0 THEN v_old := NULL; END IF;
        IF v_new IS NOT NULL AND v_new <= 0 THEN v_new := NULL; END IF;
    END IF;
    IF v_old IS NOT DISTINCT FROM v_new THEN
        RETURN;
    END IF;

    IF v_old IS NULL THEN
        INSERT INTO leaderboard_score_counts AS c (kind, score, shard, cnt)
        VALUES (p_kind, v_new, v_shard, 1)
        ON CONFLICT (kind, score, shard) DO UPDATE SET cnt = c.cnt + 1;
        RETURN;
    END IF;

    IF v_new IS NULL THEN
        UPDATE leaderboard_score_counts SET cnt = cnt - 1
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt > 1;
        DELETE FROM leaderboard_score_counts
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt <= 1;
        RETURN;
    END IF;

    WITH dec AS (
        UPDATE leaderboard_score_counts SET cnt = cnt - 1
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt > 1
        RETURNING 1
    ), del AS (
        DELETE FROM leaderboard_score_counts
         WHERE kind = p_kind AND score = v_old AND shard = v_shard AND cnt <= 1
           AND NOT EXISTS (SELECT 1 FROM dec)
        RETURNING 1
    )
    INSERT INTO leaderboard_score_counts AS c (kind, score, shard, cnt)
    VALUES (p_kind, v_new, v_shard, 1)
    ON CONFLICT (kind, score, shard) DO UPDATE SET cnt = c.cnt + 1;
END;
$$ LANGUAGE plpgsql;
-- +goose StatementEnd
