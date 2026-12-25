(function_definition
  declarator: (function_declarator declarator: (identifier) @declaration))
(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (identifier) @declaration)))
(struct_specifier name: (type_identifier) @declaration body: (_))
(union_specifier name: (type_identifier) @declaration body: (_))
(enum_specifier name: (type_identifier) @declaration body: (_))
(enumerator name: (identifier) @declaration)
(type_definition declarator: (type_identifier) @declaration)
(field_declaration declarator: (field_identifier) @declaration)
(field_declaration declarator: (pointer_declarator declarator: (field_identifier) @declaration))
(field_declaration declarator: (array_declarator declarator: (field_identifier) @declaration))
(preproc_def name: (identifier) @declaration)
(preproc_function_def name: (identifier) @declaration)

(function_definition) @scope
(declaration declarator: (identifier) @variable)
(declaration declarator: (pointer_declarator declarator: (identifier) @variable))
(declaration declarator: (array_declarator declarator: (identifier) @variable))
(init_declarator declarator: (identifier) @variable)
(init_declarator declarator: (pointer_declarator declarator: (identifier) @variable))
(init_declarator declarator: (array_declarator declarator: (identifier) @variable))
(parameter_declaration declarator: (identifier) @variable)
(parameter_declaration declarator: (pointer_declarator declarator: (identifier) @variable))
(parameter_declaration declarator: (array_declarator declarator: (identifier) @variable))

(field_identifier) @member
