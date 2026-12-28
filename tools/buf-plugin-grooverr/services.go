package main

import (
	"context"
	"strings"

	"buf.build/go/bufplugin/check"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/types/descriptorpb"
)

// CREATE_TIME checks that a resource that can be created says when it was.
func createTime(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	res := m.Output()
	if strings.HasPrefix(string(m.Name()), "Create") && resourceOpt(res) != nil && res.Fields().ByName("create_time") == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add `create_time` to `%s`, because `%s` makes it", res.Name(), m.Name()))
	}
	return nil
}

// UPDATE_TIME checks that a resource that can be updated says when it last changed.
func updateTime(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	res := m.Output()
	if strings.HasPrefix(string(m.Name()), "Update") && resourceOpt(res) != nil && res.Fields().ByName("update_time") == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add `update_time` to `%s`, because `%s` changes it", res.Name(), m.Name()))
	}
	return nil
}

// IDEMPOTENCY checks the idempotency_level of each call.
func idempotency(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	name := string(m.Name())
	opts, _ := m.Options().(*descriptorpb.MethodOptions)
	level := opts.GetIdempotencyLevel()
	switch {
	case strings.HasPrefix(name, "Get") || strings.HasPrefix(name, "List"):
		if level != descriptorpb.MethodOptions_NO_SIDE_EFFECTS {
			w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("set `idempotency_level` to `NO_SIDE_EFFECTS` on `%s`", name))
		}
	case strings.HasPrefix(name, "Update"):
		if level != descriptorpb.MethodOptions_IDEMPOTENT {
			w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("set `idempotency_level` to `IDEMPOTENT` on `%s`", name))
		}
	case level == descriptorpb.MethodOptions_NO_SIDE_EFFECTS:
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("do not set `NO_SIDE_EFFECTS` on `%s`", name))
	}
	return nil
}

// LIST_CALL checks the shape of List calls.
func listCall(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	if !strings.HasPrefix(string(m.Name()), "List") {
		return nil
	}
	req, resp := m.Input(), m.Output()
	if resp.Fields().ByName("total_size") == nil {
		w.AddAnnotation(check.WithDescriptor(resp), check.WithMessagef("add `total_size` to `%s`", resp.Name()))
	}
	if rf := resp.Fields().ByName("results"); rf != nil && rf.Message() != nil {
		if fieldRules(rf).GetRepeated().GetMaxItems() != 1000 {
			w.AddAnnotation(check.WithDescriptor(rf), check.WithMessage("set `(buf.validate.field).repeated.max_items = 1000` on `results`, as `max_page_size` says"))
		}
		if opt := resourceOpt(rf.Message()); opt != nil {
			parent := req.Fields().ByName("parent")
			switch {
			case len(opt.GetParent()) > 0 && parent == nil:
				w.AddAnnotation(check.WithDescriptor(req), check.WithMessagef("add `parent` to `%s`, because `%s` has a parent", req.Name(), resourceName(rf.Message())))
			case len(opt.GetParent()) == 0 && parent != nil:
				w.AddAnnotation(check.WithDescriptor(parent), check.WithMessagef("remove `parent` from `%s`, because `%s` has no parent", req.Name(), resourceName(rf.Message())))
			}
		}
	}
	if f := req.Fields().ByName("filter"); f != nil && !strings.Contains(leading(f), "Supported:") {
		w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("say in the comment of `filter` what it supports, after `Supported:`"))
	}
	if f := req.Fields().ByName("order_by"); f != nil {
		if !strings.Contains(leading(f), "Supported:") {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("say in the comment of `order_by` what it supports, after `Supported:`"))
		}
		if fieldRules(f) == nil {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("add a rule to `order_by`"))
		}
	}
	if f := req.Fields().ByName("max_page_size"); f != nil {
		if ir := fieldRules(f).GetInt32(); !ir.HasGte() || ir.GetGte() != 0 {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessage("set `(buf.validate.field).int32.gte = 0` on `max_page_size`"))
		}
	}
	return nil
}

// BATCH_CALL checks the shape of Batch calls.
func batchCall(_ context.Context, w check.ResponseWriter, _ check.Request, m protoreflect.MethodDescriptor) error {
	name := string(m.Name())
	if !strings.HasPrefix(name, "Batch") {
		return nil
	}
	rest := strings.TrimPrefix(name, "Batch")
	singular := strings.TrimSuffix(rest, "s")
	if strings.HasSuffix(rest, "ies") {
		singular = strings.TrimSuffix(rest, "ies") + "y"
	}
	svc := m.Parent().(protoreflect.ServiceDescriptor)
	if svc.Methods().ByName(protoreflect.Name(singular)) == nil {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef("add `%s` to `%s`, beside `%s`", singular, svc.Name(), name))
	}
	input := m.Input()
	for _, n := range []string{"requests", "paths"} {
		f := input.Fields().ByName(protoreflect.Name(n))
		if f == nil || !f.IsList() {
			continue
		}
		if !fieldRules(f).GetRepeated().HasMaxItems() {
			w.AddAnnotation(check.WithDescriptor(f), check.WithMessagef("set `max_items` on `%s`", f.Name()))
		}
		if !celNames(input, string(f.Name())) {
			w.AddAnnotation(check.WithDescriptor(input), check.WithMessagef("add a CEL rule to `%s` that all `%s` have the same `parent` or `path` as the batch", input.Name(), f.Name()))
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
