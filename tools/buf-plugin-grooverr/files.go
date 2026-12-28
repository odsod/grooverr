package main

import (
	"context"
	"path"
	"strings"

	"buf.build/go/bufplugin/check"
	"buf.build/go/bufplugin/descriptor"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/types/descriptorpb"
)

// EDITION checks that each file has edition 2023.
func edition(_ context.Context, w check.ResponseWriter, _ check.Request, d descriptor.FileDescriptor) error {
	f := d.ProtoreflectFileDescriptor()
	if d.FileDescriptorProto().GetEdition() != descriptorpb.Edition_EDITION_2023 {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("set `edition = \"2023\"`, so that a field knows if it is set"))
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
