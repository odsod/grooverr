package main

import (
	"context"
	"slices"
	"strings"

	"buf.build/go/bufplugin/check"
	"google.golang.org/protobuf/reflect/protoreflect"
)

// PATH_FORMAT checks the Format in the comment of path and parent.
func pathFormat(_ context.Context, w check.ResponseWriter, req check.Request, f protoreflect.FieldDescriptor) error {
	m, ok := f.Parent().(protoreflect.MessageDescriptor)
	if !ok {
		return nil
	}
	checkField := func(patterns []string) {
		if !slices.ContainsFunc(patterns, func(p string) bool { return strings.Contains(leading(f), "Format: `"+p+"`") }) {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("write ``Format: `%s` `` in the comment of `%s`", patterns[0], f.Name()))
		}
	}
	switch f.Name() {
	case "path":
		if opt := resourceOpt(m); opt != nil {
			checkField(opt.GetPattern())
		} else if isRequest(m) {
			if refs := info(f).GetResourceReference(); len(refs) > 0 {
				if opt := resourceOfType(req, refs[0]); opt != nil {
					checkField(opt.GetPattern())
				}
			}
		}
	case "parent":
		if isRequest(m) {
			if refs := info(f).GetResourceReferenceChildType(); len(refs) > 0 {
				if opt := resourceOfType(req, refs[0]); opt != nil {
					if patterns := parentPatterns(opt.GetPattern()); len(patterns) > 0 {
						checkField(patterns)
					}
				}
			}
		}
	}
	return nil
}

// ROLE checks that a call that is not Get or List says who can use it.
func role(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	name := string(m.Name())
	if strings.HasPrefix(name, "Get") || strings.HasPrefix(name, "List") {
		return nil
	}
	c := leading(m)
	if strings.Contains(c, "Member") || strings.Contains(c, "Editor") || strings.Contains(c, "Admin") || strings.Contains(strings.ToLower(c), "no user") {
		return nil
	}
	w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("say who can use `%s`, such as `Needs Editor.`", name))
	return nil
}
