-- Feature 005: the CHECK helpers is_safe_file_name() and text_array_within() are executed with the
-- inserting role's privileges, so app_runtime needs EXECUTE; nothing else does. Functions get
-- EXECUTE for PUBLIC by default, which also reached the retention role (004 privileges test).
REVOKE EXECUTE ON FUNCTION public.is_safe_file_name(text) FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION public.text_array_within(text[], integer, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.is_safe_file_name(text) TO app_runtime;
GRANT EXECUTE ON FUNCTION public.text_array_within(text[], integer, integer) TO app_runtime;
