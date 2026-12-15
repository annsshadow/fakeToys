-- 120_add_core_foreign_keys.sql
-- C8：给 3 条核心关系补最小外键约束（不是全库大扫除，只挑有价值、可验证的）。
--
-- 口径：
--   1) 加约束前**先查孤儿**；有孤儿就 RAISE EXCEPTION（点名关系、数量、样例 id），
--      绝不静默删数据。孤儿为 0 才 ADD CONSTRAINT。
--   2) 纯关联表（auth_person_role）用 ON DELETE CASCADE：关联行本身没有业务
--      含义，删人时跟着删（与 009 的 fk_person_group_person 一致）。
--   3) 业务内容（BBS 用户资料/回复）用默认 NO ACTION：删父行必须显式清理，
--      不允许一条 DELETE 悄悄带走业务数据。
--
-- 孤儿检查（2026-12-15 在一次性 PG 容器、全量迁移后的库上手工复核，全部为 0）：
--   auth_person_role.person_id  -> auth_person.id     : 0（表内 1 行真实数据）
--   x_bbs_user_info.person      -> auth_person.id     : 0
--   x_bbs_reply.subject_id      -> x_bbs_topic.id     : 0
-- 加约束后的负向对照（插入孤儿必须被拒）见 docs/work/cross/ops/ 下的演练记录。

DO $$
DECLARE
    n bigint;
    sample text;
BEGIN
    -- ① auth_person_role.person_id → auth_person.id（纯关联，级联删除）
    IF TO_REGCLASS('public.auth_person_role') IS NOT NULL
       AND TO_REGCLASS('public.auth_person') IS NOT NULL THEN
        SELECT count(*) INTO n
        FROM auth_person_role r LEFT JOIN auth_person p ON r.person_id = p.id
        WHERE p.id IS NULL;
        IF n > 0 THEN
            SELECT string_agg(DISTINCT r.person_id, ', ') INTO sample
            FROM auth_person_role r LEFT JOIN auth_person p ON r.person_id = p.id
            WHERE p.id IS NULL;
            RAISE EXCEPTION
                'refusing FK auth_person_role.person_id -> auth_person.id: % orphan row(s), sample: %',
                n, sample;
        END IF;
        IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_auth_person_role_person') THEN
            ALTER TABLE auth_person_role
                ADD CONSTRAINT fk_auth_person_role_person
                FOREIGN KEY (person_id) REFERENCES auth_person(id) ON DELETE CASCADE;
        END IF;
    END IF;

    -- ② x_bbs_user_info.person → auth_person.id（业务资料，不级联）
    IF TO_REGCLASS('public.x_bbs_user_info') IS NOT NULL
       AND TO_REGCLASS('public.auth_person') IS NOT NULL THEN
        SELECT count(*) INTO n
        FROM x_bbs_user_info u LEFT JOIN auth_person p ON u.person = p.id
        WHERE u.person IS NOT NULL AND p.id IS NULL;
        IF n > 0 THEN
            SELECT string_agg(DISTINCT u.person, ', ') INTO sample
            FROM x_bbs_user_info u LEFT JOIN auth_person p ON u.person = p.id
            WHERE u.person IS NOT NULL AND p.id IS NULL;
            RAISE EXCEPTION
                'refusing FK x_bbs_user_info.person -> auth_person.id: % orphan row(s), sample: %',
                n, sample;
        END IF;
        IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_x_bbs_user_info_person') THEN
            ALTER TABLE x_bbs_user_info
                ADD CONSTRAINT fk_x_bbs_user_info_person
                FOREIGN KEY (person) REFERENCES auth_person(id);
        END IF;
    END IF;

    -- ③ x_bbs_reply.subject_id → x_bbs_topic.id（业务内容，不级联）
    IF TO_REGCLASS('public.x_bbs_reply') IS NOT NULL
       AND TO_REGCLASS('public.x_bbs_topic') IS NOT NULL THEN
        SELECT count(*) INTO n
        FROM x_bbs_reply r LEFT JOIN x_bbs_topic t ON r.subject_id = t.id
        WHERE t.id IS NULL;
        IF n > 0 THEN
            SELECT string_agg(DISTINCT r.subject_id, ', ') INTO sample
            FROM x_bbs_reply r LEFT JOIN x_bbs_topic t ON r.subject_id = t.id
            WHERE t.id IS NULL;
            RAISE EXCEPTION
                'refusing FK x_bbs_reply.subject_id -> x_bbs_topic.id: % orphan row(s), sample: %',
                n, sample;
        END IF;
        IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_x_bbs_reply_topic') THEN
            ALTER TABLE x_bbs_reply
                ADD CONSTRAINT fk_x_bbs_reply_topic
                FOREIGN KEY (subject_id) REFERENCES x_bbs_topic(id);
        END IF;
    END IF;
END $$;
