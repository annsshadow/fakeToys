DELETE FROM x_process_definition
WHERE id = 'oa-general-approval' AND version = 1 AND creator = 'system'
  AND NOT EXISTS (SELECT 1 FROM x_work WHERE process = 'oa-general-approval');
