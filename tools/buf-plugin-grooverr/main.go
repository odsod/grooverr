package main

import (
	"buf.build/go/bufplugin/check"
	"buf.build/go/bufplugin/check/checkutil"
)

var spec = func() *check.Spec {
	rule := func(id, purpose string, handler check.RuleHandler) *check.RuleSpec {
		return &check.RuleSpec{ID: id, Default: true, CategoryIDs: []string{"GROOVERR"}, Type: check.RuleTypeLint, Purpose: purpose, Handler: handler}
	}
	o := checkutil.WithoutImports()
	return &check.Spec{
		Categories: []*check.CategorySpec{{ID: "GROOVERR", Purpose: "The conventions of grooverr."}},
		Rules: []*check.RuleSpec{
			rule("GROOVERR_EDITION", "Checks that each file has edition 2024.", checkutil.NewFileRuleHandler(edition, o)),
			rule("GROOVERR_FILE_LAYOUT", "Checks what each file holds.", checkutil.NewFileRuleHandler(fileLayout, o)),
			rule("GROOVERR_SHARED_TYPE", "Checks that a type with one user is nested in it.", checkutil.NewFileRuleHandler(sharedType, o)),
			rule("GROOVERR_RULE_BELOW_FIELDS", "Checks that a rule of a message is directly below the last field that it names.", checkutil.NewMessageRuleHandler(ruleBelowFields, o)),
			rule("GROOVERR_NESTED_BELOW_USE", "Checks that a nested type is directly below the first field that has it.", checkutil.NewMessageRuleHandler(nestedBelowUse, o)),
			rule("GROOVERR_ONE_PATTERN", "Checks that a resource has one pattern.", checkutil.NewMessageRuleHandler(onePattern, o)),
			rule("GROOVERR_RESOURCE_ORDER", "Checks that resources are in order and refer only to those before them.", checkutil.NewMessageRuleHandler(resourceOrder, o)),
			rule("GROOVERR_PARENT_FIELD", "Checks that a resource with a parent has a field that refers to it.", checkutil.NewMessageRuleHandler(parentField, o)),
			rule("GROOVERR_STANDARD_FIELDS", "Checks that the standard fields come first, in order.", checkutil.NewMessageRuleHandler(standardFields, o)),
			rule("GROOVERR_PROBLEMS", "Checks that problems are repeated Problem problems and not text.", checkutil.NewMessageRuleHandler(problems, o)),
			rule("GROOVERR_FIELD_BEHAVIOR", "Checks that each resource and request field has a field_behavior.", checkutil.NewFieldRuleHandler(fieldBehavior, o)),
			rule("GROOVERR_REQUIRED", "Checks that REQUIRED and the rule required agree in requests.", checkutil.NewFieldRuleHandler(requiredAgrees, o)),
			rule("GROOVERR_INPUT_RULES", "Checks that caller-written references and enums have rules.", checkutil.NewFieldRuleHandler(inputRules, o)),
			rule("GROOVERR_NUMBER_RULES", "Checks that each number says its valid values, and is finite.", checkutil.NewFieldRuleHandler(numberRules, o)),
			rule("GROOVERR_ONEOF_REQUIRED", "Checks that each oneof is required.", checkutil.NewOneofRuleHandler(oneofRequired, o)),
			rule("GROOVERR_REDACT", "Checks that secrets are not in debug output.", checkutil.NewFieldRuleHandler(redact, o)),
			rule("GROOVERR_VIEW", "Checks that a resource with a view says which one it has, above the fields that depend on it.", checkutil.NewMessageRuleHandler(view, o)),
			rule("GROOVERR_READ_MASK", "Checks that no request chooses fields with a mask. A view does that.", checkutil.NewFieldRuleHandler(readMask, o)),
			rule("GROOVERR_CREATE_REQUEST", "Checks that a create request names the required resource fields.", checkutil.NewMessageRuleHandler(createRequest, o)),
			rule("GROOVERR_UPDATE_REQUEST", "Checks that an update request mask and etag match its resource.", checkutil.NewMessageRuleHandler(updateRequest, o)),
			rule("GROOVERR_FORCE", "Checks that a delete request has force if the resource has children, and only then.", checkutil.NewMessageRuleHandler(force, o)),
			rule("GROOVERR_LINK_NAME", "Checks that a field that refers to a resource has its name, and that a text with such a name, or whose comment shows a path, refers to one.", checkutil.NewFieldRuleHandler(linkName, o)),
			rule("GROOVERR_LINK_DISPLAY_NAME", "Checks that what stands for another resource has a display_name.", checkutil.NewOneofRuleHandler(linkDisplayName, o)),
			rule("GROOVERR_UNRESOLVED", "Checks that unresolved_x pairs with a reference field x.", checkutil.NewFieldRuleHandler(unresolved, o)),
			rule("GROOVERR_ENUM_VALUE_PREFIX", "Checks that enum values do not repeat the enum name.", checkutil.NewEnumValueRuleHandler(enumValuePrefix, o)),
			rule("GROOVERR_CREATE_TIME", "Checks that a resource with a Create call has a create_time.", checkutil.NewMethodRuleHandler(createTime, o)),
			rule("GROOVERR_UPDATE_TIME", "Checks that a resource with an Update call has an update_time.", checkutil.NewMethodRuleHandler(updateTime, o)),
			rule("GROOVERR_IDEMPOTENCY", "Checks the idempotency_level of each call.", checkutil.NewMethodRuleHandler(idempotency, o)),
			rule("GROOVERR_LIST_CALL", "Checks the shape of List calls.", checkutil.NewMethodRuleHandler(listCall, o)),
			rule("GROOVERR_BATCH_CALL", "Checks the shape of Batch calls.", checkutil.NewMethodRuleHandler(batchCall, o)),
			rule("GROOVERR_ACCESS", "Checks that each call says who can use it, and that its comment does not repeat it.", checkutil.NewMethodRuleHandler(access, o)),
		},
	}
}()

func main() { check.Main(spec) }
