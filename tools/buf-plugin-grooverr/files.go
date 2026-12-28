package main

import (
	"context"
	"path"
	"regexp"
	"slices"
	"strings"

	"buf.build/gen/go/bufbuild/protovalidate/protocolbuffers/go/buf/validate"
	"buf.build/go/bufplugin/check"
	"buf.build/go/bufplugin/descriptor"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/types/descriptorpb"
)

// EDITION checks that each file has edition 2024.
func edition(_ context.Context, w check.ResponseWriter, _ check.Request, d descriptor.FileDescriptor) error {
	f := d.ProtoreflectFileDescriptor()
	if d.FileDescriptorProto().GetEdition() != descriptorpb.Edition_EDITION_2024 {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("set `edition = \"2024\"`, so that a field knows if it is set"))
	}
	return nil
}

// FILE_LAYOUT checks rules.proto, the files of services, and those of types.
func fileLayout(_ context.Context, w check.ResponseWriter, req check.Request, d descriptor.FileDescriptor) error {
	f := d.ProtoreflectFileDescriptor()
	base := strings.TrimSuffix(path.Base(f.Path()), ".proto")
	resource, isService := strings.CutSuffix(base, "_service")
	want := camelCase(base)
	allowed := map[protoreflect.Name]bool{protoreflect.Name(want): true}
	if isService {
		serviceLayout(w, req, f, camelCase(resource))
		for s := range each(f.Services()) {
			for m := range each(s.Methods()) {
				allowed[m.Input().Name()], allowed[m.Output().Name()] = true, true
			}
		}
	}
	for _, t := range topTypes(f) {
		switch {
		case base == "rules":
			w.AddAnnotation(check.WithDescriptor(t), check.WithMessage("put only extensions in `rules.proto`"))
		case !allowed[t.Name()]:
			w.AddAnnotation(check.WithDescriptor(t), check.WithMessagef("move `%s` to `%s.proto`, or nest it in the message that uses it", t.Name(), snakeCase(string(t.Name()))))
		}
	}
	for s := range each(f.Services()) {
		if !isService || string(s.Name()) != want {
			w.AddAnnotation(check.WithDescriptor(s), check.WithMessagef("move `%s` to a file of its own, such as `song_service.proto` for `SongService`", s.Name()))
		}
	}
	return nil
}

// serviceLayout checks that the service is of a resource, and that each call names it.
func serviceLayout(w check.ResponseWriter, req check.Request, f protoreflect.FileDescriptor, resource string) {
	m := messageNamed(req, resource)
	if m == nil || resourceOpt(m) == nil {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("`%s` is not a resource. Put the calls in the service of the resource that they are about", resource))
		return
	}
	plural := camelCase(fieldName(resourceOpt(m).GetPlural()))
	for s := range each(f.Services()) {
		for call := range each(s.Methods()) {
			if name := string(call.Name()); !strings.Contains(name, resource) && !strings.Contains(name, plural) {
				w.AddAnnotation(check.WithDescriptor(call), check.WithMessagef("move `%s` to the service of its resource, or name `%s` in it", name, resource))
			}
		}
	}
}

func topTypes(f protoreflect.FileDescriptor) []protoreflect.Descriptor {
	var types []protoreflect.Descriptor
	for m := range each(f.Messages()) {
		types = append(types, m)
	}
	for e := range each(f.Enums()) {
		types = append(types, e)
	}
	return types
}

// SHARED_TYPE checks that a type that only one message uses is nested in it.
func sharedType(_ context.Context, w check.ResponseWriter, req check.Request, d descriptor.FileDescriptor) error {
	for _, t := range topTypes(d.ProtoreflectFileDescriptor()) {
		if m, ok := t.(protoreflect.MessageDescriptor); ok && (resourceOpt(m) != nil || isRequest(m) || isResponse(m)) {
			continue
		}
		var users []protoreflect.Name
		for m := range topMessages(req) {
			if m.FullName() != t.FullName() && uses(m, t) {
				users = append(users, m.Name())
			}
		}
		if len(users) == 1 {
			w.AddAnnotation(check.WithDescriptor(t), check.WithMessagef("nest `%s` in `%s`, because only `%s` uses it", t.Name(), users[0], users[0]))
		}
	}
	return nil
}

func uses(m protoreflect.MessageDescriptor, t protoreflect.Descriptor) bool {
	for f := range each(m.Fields()) {
		if hasType(f, t) {
			return true
		}
	}
	for n := range each(m.Messages()) {
		if uses(n, t) {
			return true
		}
	}
	return false
}

// NESTED_BELOW_USE checks that a nested type is directly below the first field that has it.
func nestedBelowUse(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	var types []protoreflect.Descriptor
	for n := range each(m.Messages()) {
		if !n.IsMapEntry() {
			types = append(types, n)
		}
	}
	for e := range each(m.Enums()) {
		types = append(types, e)
	}
	for _, t := range types {
		var first, above protoreflect.FieldDescriptor
		for f := range each(m.Fields()) {
			if first == nil && hasType(f, t) {
				first = f
			}
			if startLine(f) < startLine(t) {
				above = f
			}
		}
		if first != nil && first != above {
			w.AddAnnotation(check.WithDescriptor(t), check.WithMessagef("move `%s` directly below the field `%s`", t.Name(), first.Name()))
		}
	}
	return nil
}

var thisField = regexp.MustCompile(`\bthis\.(\w+)`)

// RULE_BELOW_FIELDS checks that a rule of a message is directly below the last field that it names. A nested type of
// that field can be between them.
func ruleBelowFields(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MessageDescriptor) error {
	rules, _ := proto.GetExtension(m.Options(), validate.E_Message).(*validate.MessageRules)
	checkPlace := func(names []string, kind, index int32) {
		var last protoreflect.FieldDescriptor
		for f := range each(m.Fields()) {
			if slices.Contains(names, string(f.Name())) && (last == nil || startLine(f) > startLine(last)) {
				last = f
			}
		}
		if last == nil {
			return
		}
		locations := m.ParentFile().SourceLocations()
		location := append(slices.Clone(locations.ByDescriptor(m).Path), 7, int32(validate.E_Message.TypeDescriptor().Number()), kind, index)
		line := locations.ByPath(location).StartLine
		ok := line > startLine(last)
		for f := range each(m.Fields()) {
			// A rule cannot be inside a oneof, so it is below all of it.
			sameOneof := last.ContainingOneof() != nil && f.ContainingOneof() == last.ContainingOneof()
			if startLine(f) > startLine(last) && startLine(f) < line && !sameOneof {
				ok = false
			}
		}
		if !ok {
			w.AddAnnotation(check.WithDescriptor(last), check.WithMessagef("move the rule on `%s` directly below the field `%s`", strings.Join(names, "`, `"), last.Name()))
		}
	}
	for i, rule := range rules.GetCel() {
		var names []string
		for _, match := range thisField.FindAllStringSubmatch(rule.GetExpression(), -1) {
			if !slices.Contains(names, match[1]) && m.Fields().ByName(protoreflect.Name(match[1])) != nil {
				names = append(names, match[1])
			}
		}
		checkPlace(names, 3, int32(i))
	}
	for i, rule := range rules.GetOneof() {
		checkPlace(rule.GetFields(), 4, int32(i))
	}
	return nil
}
