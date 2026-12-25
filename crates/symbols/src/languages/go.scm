(function_declaration name: (identifier) @declaration)
(method_declaration name: (field_identifier) @declaration)
(method_elem name: (field_identifier) @declaration)
(type_spec name: (type_identifier) @declaration)
(type_alias name: (type_identifier) @declaration)
(field_declaration name: (field_identifier) @declaration)

[(function_declaration) (method_declaration) (func_literal)] @scope
(short_var_declaration) @binding
(const_spec name: (identifier) @variable)
(var_spec name: (identifier) @variable)
(short_var_declaration left: (expression_list (identifier) @variable))
(range_clause left: (expression_list (identifier) @variable))
(parameter_declaration name: (identifier) @variable)
(variadic_parameter_declaration name: (identifier) @variable)

(field_identifier) @member
