-- An erasure now also removes reviews with their goals and feedback, development plans, declared skills, training and path
-- enrolments, programme placements, pipeline memberships and assessments, and scrubs the employee number (WPM-D22). This does
-- the same for the people erased already, who are the workers whose person reference is the tombstone.
DELETE FROM feedback_entries WHERE review_pid IN (SELECT pid FROM reviews WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000'));
DELETE FROM goals WHERE review_pid IN (SELECT pid FROM reviews WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000'));
DELETE FROM reviews WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
UPDATE feedback_entries SET content = '[erased]', author_ref = 'worker:00000000-0000-0000-0000-000000000000'
 WHERE author_ref IN (SELECT 'worker:' || pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM development_plan_items WHERE plan_pid IN (SELECT pid FROM development_plans WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000'));
DELETE FROM development_plans WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM worker_skills WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM training_enrollments WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM path_enrollments WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM program_placements WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM pipeline_members WHERE subject_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
DELETE FROM assessment_results WHERE assessment_pid IN (SELECT pid FROM assessments WHERE subject_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000'));
DELETE FROM assessments WHERE subject_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
UPDATE workers SET worker_number = '[erased]' WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000';
