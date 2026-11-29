CREATE INDEX IF NOT EXISTS `schedules_due_idx` ON `schedules` (`is_active`, `next_run_at`);
