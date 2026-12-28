INSERT INTO x_process_definition (id, name, category, status, process_definition)
VALUES ('oa-general-approval', '通用申请', 'oa', 'enabled', '{"begin":{},"manualList":[{"name":"审批"}]}')
ON CONFLICT (id) DO NOTHING;
