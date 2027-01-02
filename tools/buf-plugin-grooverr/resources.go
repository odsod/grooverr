package main

import (
	"context"
	"slices"
	"strings"

	aep "buf.build/gen/go/aep/api/protocolbuffers/go/aep/api"
	"buf.build/gen/go/bufbuild/protovalidate/protocolbuffers/go/buf/validate"
	"buf.build/go/bufplugin/check"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/types/descriptorpb"
)

// RESOURCE_ORDER checks that each resource is in the order and refers only to those before it.
func resourceOrder(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	name := resourceName(m)
	if name == "" {
		return nil
	}
	at := slices.Index(order, name)
	if at < 0 {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("resource `%s` is not in the order. Add it to `order` in the code and in ADR-0022", name))
		return nil
	}
	seen := map[protoreflect.FullName]bool{}
	var walk func(protoreflect.MessageDescriptor)
	walk = func(msg protoreflect.MessageDescriptor) {
		seen[msg.FullName()] = true
		for f := range each(msg.Fields()) {
			for _, ref := range info(f).GetResourceReference() {
				to := trimType(ref)
				if t := slices.Index(order, to); t < 0 || t > at {
					w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("`%s` refers to `%s`, which comes later in the order. Ask `%s` in place of it, such as with a filter", name, to, to))
				}
			}
			if f.Message() != nil && !seen[f.Message().FullName()] {
				walk(f.Message())
			}
		}
	}
	walk(m)
	return nil
}

// STANDARD_FIELDS checks that the standard fields come first, in order, in each message.
func standardFields(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	orderText := strings.Join(standardFieldsOrder, ", ")
	last, lastField, other := -1, "", ""
	for f := range each(m.Fields()) {
		at := slices.Index(standardFieldsOrder, string(f.Name()))
		if at < 0 {
			if other == "" {
				other = string(f.Name())
			}
			continue
		}
		if other != "" {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("move `%s` before `%s`. The order is: %s", f.Name(), other, orderText))
		} else if at < last {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("move `%s` before `%s`. The order is: %s", f.Name(), lastField, orderText))
		}
		if at > last {
			last, lastField = at, string(f.Name())
		}
	}
	return nil
}

// PROBLEMS checks that problems use repeated Problem problems and text is not used for them. Only a resource that is a
// problem of another one, and links to it with `resource`, has a single `problem`.
func problems(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	if resourceOpt(m) == nil {
		return nil
	}
	bad := map[protoreflect.Name]bool{"problem": true, "problems": true, "error": true, "errors": true}
	for f := range each(m.Fields()) {
		isProblem := f.Kind() == protoreflect.MessageKind && f.Message() != nil && f.Message().Name() == "Problem"
		if !isProblem && !(f.Kind() == protoreflect.StringKind && bad[f.Name()]) {
			continue
		}
		if isProblem && !f.IsList() && f.Name() == "problem" && m.Fields().ByName("resource") != nil {
			continue
		}
		if !isProblem || !f.IsList() || f.Name() != "problems" {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("use `repeated Problem problems` in place of `%s`", f.Name()))
		} else if !hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("mark `problems` as `OUTPUT_ONLY`"))
		}
	}
	if st := m.Fields().ByName("state"); st != nil && st.Enum() != nil && st.Enum().Values().ByName("FAILED") != nil && m.Fields().ByName("problems") == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessage("add `repeated Problem problems`, because `state` has `FAILED`"))
	}
	return nil
}

// FIELD_BEHAVIOR checks that resource and request fields have a field_behavior.
func fieldBehavior(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	m, ok := f.Parent().(protoreflect.MessageDescriptor)
	if !ok || resourceOpt(m) == nil && !isRequest(m) {
		return nil
	}
	if len(info(f).GetFieldBehavior()) == 0 {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("say who writes `%s`: add `field_behavior`", f.Name()))
	} else if hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) && fieldRules(f).GetRequired() {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("remove `required` from `%s`, because it is `OUTPUT_ONLY`", f.Name()))
	}
	return nil
}

// REQUIRED checks that REQUIRED and the rule required agree in requests.
func requiredAgrees(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	m, ok := f.Parent().(protoreflect.MessageDescriptor)
	if !ok || !isRequest(m) {
		return nil
	}
	if slices.Contains(info(f).GetFieldBehavior(), aep.FieldBehavior_FIELD_BEHAVIOR_REQUIRED) != fieldRules(f).GetRequired() {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("give `%s` both `FIELD_BEHAVIOR_REQUIRED` and the rule `required`, or none", f.Name()))
	}
	return nil
}

// INPUT_RULES checks that enums that a caller writes have a rule. Paths need none: the server checks them with the
// pattern of the resource that `resource_reference` names.
func inputRules(_ context.Context, w check.ResponseWriter, req check.Request, f protoreflect.FieldDescriptor) error {
	if !isInputField(f) {
		return nil
	}
	rules := fieldRules(f)
	if f.IsList() {
		rules = rules.GetRepeated().GetItems()
	}
	// 0 is the default of a `view` (AEP-157).
	if f.Kind() == protoreflect.EnumKind && f.Name() != "view" {
		enum := rules.GetEnum()
		if len(ownRules(req, enum)) == 0 && !(enum.GetDefinedOnly() && slices.Contains(enum.GetNotIn(), 0)) {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add the enum rule `defined_only: true, not_in: [0]` to `%s`, or a named rule such as `known_sync`, because 0 is never allowed", f.Name()))
		}
	}
	return nil
}

// NUMBER_RULES checks that each number has a rule for its valid values, and that none can be infinite or NaN.
func numberRules(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	rules := fieldRules(f)
	if f.IsList() {
		rules = rules.GetRepeated().GetItems()
	}
	switch f.Kind() {
	case protoreflect.Int32Kind:
		if !rules.HasInt32() {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("say which values `%s` can have, such as `(buf.validate.field).int32.gte = 0`", f.Name()))
		}
	case protoreflect.Int64Kind:
		if !rules.HasInt64() {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("say which values `%s` can have, such as `(buf.validate.field).int64.gte = 0`", f.Name()))
		}
	case protoreflect.DoubleKind:
		if !rules.GetDouble().GetFinite() {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("say which values `%s` can have, such as `(buf.validate.field).double = {gte: 0, finite: true}`. `finite` must be there", f.Name()))
		}
	case protoreflect.FloatKind, protoreflect.Uint32Kind, protoreflect.Uint64Kind:
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("make `%s` an `int32`, `int64` or `double`", f.Name()))
	}
	return nil
}

// CREATE_REQUEST checks that a create request names the required fields of its resource.
func createRequest(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	name := string(m.Name())
	rf := resourceField(m)
	if !strings.HasPrefix(name, "Create") || !strings.HasSuffix(name, "Request") || rf == nil {
		return nil
	}
	for f := range each(rf.Message().Fields()) {
		text := string(rf.Name()) + "." + string(f.Name())
		if hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_REQUIRED) && !celNames(m, text) {
			w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add a CEL rule to `%s` that `%s` must be there", name, text))
		}
	}
	return nil
}

// UPDATE_REQUEST checks that an update request mask and etag match its resource.
func updateRequest(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	name := string(m.Name())
	rf := resourceField(m)
	if !strings.HasPrefix(name, "Update") || !strings.HasSuffix(name, "Request") || rf == nil {
		return nil
	}
	mask := m.Fields().ByName("update_mask")
	if mask == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add `update_mask` to `%s`", name))
		return nil
	}
	expected, actual, hasEtag := map[string]bool{}, map[string]bool{}, false
	var expectedOrder []string
	for f := range each(rf.Message().Fields()) {
		if f.Name() == "etag" {
			hasEtag = true
		} else if !hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) && !hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_IMMUTABLE) {
			expected[string(f.Name())] = true
			expectedOrder = append(expectedOrder, string(f.Name()))
		}
	}
	for _, field := range fieldRules(mask).GetFieldMask().GetIn() {
		actual[field] = true
		if !expected[field] {
			w.AddAnnotation(check.WithDescriptor(mask), check.WithMessagef("the mask must not have `%s`", field))
		}
	}
	for _, field := range expectedOrder {
		if !actual[field] {
			w.AddAnnotation(check.WithDescriptor(mask), check.WithMessagef("the mask must also have `%s`", field))
		}
	}
	if hasEtag && !celNames(m, string(rf.Name())+".etag") {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add a CEL rule to `%s` that `%s.etag` must be there", name, rf.Name()))
	}
	return nil
}

// showsPath says if the comment of the field has a path of the resource, such as `packs/my-pack`. The path of a resource itself and a filter can show one,
// and a parent says what its children are.
func showsPath(f protoreflect.FieldDescriptor, r *aep.ResourceDescriptor) bool {
	if f.Name() == "path" || f.Name() == "filter" || len(info(f).GetResourceReferenceChildType()) > 0 {
		return false
	}
	return slices.ContainsFunc(r.GetPattern(), func(pattern string) bool {
		collection, _, isCollection := strings.Cut(pattern, "/")
		return isCollection && strings.Contains(leading(f), "`"+collection+"/")
	})
}

// PARENT_FIELD checks that a resource with a parent has an output only field that refers to it and has its name.
func parentField(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	r := resourceOpt(m)
	if r == nil {
		return nil
	}
	for _, parent := range r.GetParent() {
		name := strings.ReplaceAll(trimType(parent), "-", "_")
		f := m.Fields().ByName(protoreflect.Name(name))
		if f == nil || f.IsList() || !slices.Equal(info(f).GetResourceReference(), []string{parent}) ||
			!hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) {
			w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add an output only field `%s` with `resource_reference = \"%s\"`, because it is the parent", name, parent))
		}
	}
	return nil
}

// LINK_NAME checks that a reference ends in the name of its resource, or in `resource` if it can be of many types, and that a text with such a name, one called
// `unreachable`, and one whose comment shows a path are references.
func linkName(_ context.Context, w check.ResponseWriter, req check.Request, f protoreflect.FieldDescriptor) error {
	refs := info(f).GetResourceReference()
	// AEP-217 gives this name, and it can have paths of many types.
	if f.Name() == "unreachable" {
		if len(refs) == 0 {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add a `resource_reference` to `unreachable`"))
		}
		return nil
	}
	if len(refs) == 0 {
		if f.Kind() != protoreflect.StringKind || f.ContainingMessage().IsMapEntry() || strings.HasPrefix(string(f.Name()), "unresolved_") {
			return nil
		}
		for m := range topMessages(req) {
			if r := resourceOpt(m); r != nil && (endsIn(f, r.GetSingular()) || endsIn(f, r.GetPlural())) {
				w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add `resource_reference = \"%s\"` to `%s`, or give it another name if it is not a path", r.GetType(), f.Name()))
				return nil
			}
		}
		for m := range topMessages(req) {
			if showsPath(f, resourceOpt(m)) {
				w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add a `resource_reference` to `%s`, because its comment shows a path", f.Name()))
				return nil
			}
		}
		return nil
	}
	if m := f.Parent().(protoreflect.MessageDescriptor); isRequest(m) && (f.Name() == "path" || f.Name() == "paths") {
		return nil
	}
	want := trimType(refs[0])
	r := resourceOfType(req, refs[0])
	if len(refs) > 1 {
		want, r = "resource", nil
	}
	if f.IsList() {
		want += "s"
		if r != nil {
			want = r.GetPlural()
		}
	}
	if endsIn(f, want) {
		return nil
	}
	w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("rename `%s` to end in `%s`", f.Name(), fieldName(want)))
	return nil
}

// UNRESOLVED checks that unresolved_x pairs with a reference field x.
func unresolved(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	name := string(f.Name())
	m, ok := f.Parent().(protoreflect.MessageDescriptor)
	if !strings.HasPrefix(name, "unresolved_") || !ok || len(name) == len("unresolved_") {
		return nil
	}
	xName := strings.TrimPrefix(name, "unresolved_")
	fi := info(f)
	if f.Kind() != protoreflect.StringKind || f.IsList() || f.IsMap() || len(fi.GetResourceReference()) > 0 || len(fi.GetResourceReferenceChildType()) > 0 {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("make `%s` one text without a reference", name))
		return nil
	}
	x := m.Fields().ByName(protoreflect.Name(xName))
	if x == nil || len(info(x).GetResourceReference()) == 0 {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add `%s` with a `resource_reference`", xName))
		return nil
	}
	if x.ContainingOneof() != nil || f.ContainingOneof() != nil {
		one := f.ContainingOneof()
		if one == nil || x.ContainingOneof() == nil || one.FullName() != x.ContainingOneof().FullName() {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("put `%s` in the same `oneof` as `%s`", name, xName))
		}
	}
	return nil
}

// ENUM_VALUE_PREFIX checks that enum values do not repeat the enum name, except where the rest alone is not clear.
func enumValuePrefix(_ context.Context, w check.ResponseWriter, _ check.Request, v protoreflect.EnumValueDescriptor) error {
	prefix := strings.ToUpper(snakeCase(string(v.Parent().Name()))) + "_"
	name := string(v.Name())
	rest := strings.TrimPrefix(name, prefix)
	// Many enums have these two.
	unclear := rest == "UNSPECIFIED" || rest == "UNKNOWN"
	if unclear && rest == name {
		w.AddAnnotation(check.WithDescriptor(v), check.WithMessagef("rename `%s` to `%s%s`", name, prefix, name))
	}
	if unclear || rest == name {
		return nil
	}
	w.AddAnnotation(check.WithDescriptor(v), check.WithMessagef("rename `%s` to `%s`", name, rest))
	return nil
}

// ONE_PATTERN checks that a resource has one form of path. If it can be without a parent, the parent is a field and not a
// part of the path.
func onePattern(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	if n := len(resourceOpt(m).GetPattern()); n > 1 {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("give `%s` one `pattern` and not %d. If it can belong to different things or to none, make that an optional field, such as `player`", m.Name(), n))
	}
	return nil
}

// FORCE checks that a delete that takes other resources with it must be asked for (AEP-135). A singleton, such as
// `players/{player_id}/stats`, is no child here: it is always there, and goes with its parent (AEP-156).
func force(_ context.Context, w check.ResponseWriter, req check.Request, m protoreflect.MessageDescriptor) error {
	path := m.Fields().ByName("path")
	if !strings.HasPrefix(string(m.Name()), "Delete") || !isRequest(m) || path == nil {
		return nil
	}
	var children []string
	for c := range topMessages(req) {
		opt := resourceOpt(c)
		isChild := slices.ContainsFunc(opt.GetParent(), func(p string) bool { return slices.Contains(info(path).GetResourceReference(), p) })
		if isChild && slices.ContainsFunc(opt.GetPattern(), func(p string) bool { return strings.HasSuffix(p, "}") }) {
			children = append(children, resourceName(c))
		}
	}
	f := m.Fields().ByName("force")
	if len(children) > 0 && f == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add `bool force` to `%s`, because the resource can have children: %s", m.Name(), strings.Join(children, ", ")))
	}
	if len(children) == 0 && f != nil {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("remove `force` from `%s`, because the resource has no children", m.Name()))
	}
	return nil
}

// LINK_DISPLAY_NAME checks that a message that stands for another resource can be read by itself. It stands for one if a
// oneof has a link, such as the `song` of an entry.
func linkDisplayName(_ context.Context, w check.ResponseWriter, _ check.Request, one protoreflect.OneofDescriptor) error {
	m := one.Parent().(protoreflect.MessageDescriptor)
	if isRequest(m) || m.Fields().ByName("display_name") != nil {
		return nil
	}
	for f := range each(one.Fields()) {
		if len(info(f).GetResourceReference()) > 0 {
			w.AddAnnotation(check.WithDescriptor(one), check.WithMessagef("add `display_name` to `%s`, with the name of its `%s`", m.Name(), f.Name()))
			break
		}
	}
	return nil
}

// ONEOF_REQUIRED checks that one field of each oneof must be set. In edition 2024 a oneof is never made by the compiler.
func oneofRequired(_ context.Context, w check.ResponseWriter, _ check.Request, one protoreflect.OneofDescriptor) error {
	if rules, _ := proto.GetExtension(one.Options(), validate.E_Oneof).(*validate.OneofRules); !rules.GetRequired() {
		w.AddAnnotation(check.WithDescriptor(one), check.WithMessagef("add `option (buf.validate.oneof).required = true` to `%s`, and no rule in the request", one.Name()))
	}
	return nil
}

// REDACT checks that a secret is not in debug output. INPUT_ONLY is only for secrets.
func redact(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	secret := hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_INPUT_ONLY)
	for _, name := range []string{"secret", "secret_value", "password", "cookie", "token"} {
		secret = secret || f.Kind() == protoreflect.StringKind && endsIn(f, name) && !endsIn(f, "page_token")
	}
	opts, _ := f.Options().(*descriptorpb.FieldOptions)
	if secret && !opts.GetDebugRedact() {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("add `debug_redact = true` to `%s`, because it is secret", f.Name()))
	}
	return nil
}

// VIEW checks that a resource that a request can ask for with a `view` has that `view` too, and that the fields below it
// are those that only `FULL` has. The comment of each field must agree with its place.
func view(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	v := m.Fields().ByName("view")
	if isRequest(m) && v != nil {
		res, _ := v.Enum().Parent().(protoreflect.MessageDescriptor)
		if res == nil || resourceOpt(res) == nil {
			w.AddAnnotation(check.WithDescriptor(v), check.WithMessagef("nest the enum `View` in the resource, and use it here and in a field `view` of the resource"))
		} else if f := res.Fields().ByName("view"); f == nil || !hasType(f, v.Enum()) {
			w.AddAnnotation(check.WithDescriptor(res), check.WithMessagef("add `View view` to `%s`, because `%s` can ask for one", res.Name(), m.Name()))
		}
	}
	if resourceOpt(m) == nil {
		return nil
	}
	if v != nil {
		if !hasBehavior(v, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) {
			w.AddAnnotation(check.WithDescriptor(v), check.WithMessagef("make `view` of `%s` `OUTPUT_ONLY`", m.Name()))
		}
		if v.Index() == m.Fields().Len()-1 {
			w.AddAnnotation(check.WithDescriptor(v), check.WithMessagef("put the fields of `%s` that only `FULL` has below `view`", m.Name()))
		}
	}
	for f := range each(m.Fields()) {
		if f == v {
			continue
		}
		says := strings.Contains(leading(f), "Only with the view `FULL`")
		below := v != nil && f.Index() > v.Index()
		if below && !says {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("move `%s` above `view` if it is always there, or say \"Only with the view `FULL`.\" in its comment", f.Name()))
		}
		if says && !below {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("move `%s` below the field `view`, because only `FULL` has it", f.Name()))
		}
	}
	return nil
}

// READ_MASK checks that a FieldMask is only for updates. Which fields to return is a `view` (AEP-157).
func readMask(_ context.Context, w check.ResponseWriter, _ check.Request, f protoreflect.FieldDescriptor) error {
	mask := f.Message() != nil && f.Message().FullName() == "google.protobuf.FieldMask"
	if f.Name() == "read_mask" || mask && f.Name() != "update_mask" {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("use an enum `view` with `BASIC` and `FULL` in place of `%s`", f.Name()))
	}
	return nil
}
