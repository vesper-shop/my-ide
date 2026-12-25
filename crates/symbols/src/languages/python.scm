(function_definition name: (identifier) @declaration)
(class_definition name: (identifier) @declaration)

[(function_definition) (lambda)] @scope
(assignment) @binding
(assignment left: (identifier) @variable)
(assignment left: (pattern_list (identifier) @variable))
(named_expression name: (identifier) @variable)
(parameters (identifier) @variable)
(lambda_parameters (identifier) @variable)
(default_parameter name: (identifier) @variable)
(typed_parameter . (identifier) @variable)
(typed_default_parameter name: (identifier) @variable)
(list_splat_pattern (identifier) @variable)
(dictionary_splat_pattern (identifier) @variable)
(for_statement left: (identifier) @variable)
(for_statement left: (pattern_list (identifier) @variable))
(for_in_clause left: (identifier) @variable)
(for_in_clause left: (pattern_list (identifier) @variable))
(as_pattern_target (identifier) @variable)

(attribute attribute: (identifier) @member)
(keyword_argument name: (identifier) @member)
