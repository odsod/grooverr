package main

import (
	"context"
	"regexp"
	"slices"
	"strings"

	aep "buf.build/gen/go/aep/api/protocolbuffers/go/aep/api"
	"buf.build/go/bufplugin/check"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/reflect/protoregistry"
	"google.golang.org/protobuf/types/dynamicpb"
)

var needs = regexp.MustCompile(`Needs (Member|Editor|Admin|no login)[^.]*\.`)

// ACCESS checks that each call has the option `access`, that the option makes sense, and that the comment says the same.
func access(_ context.Context, w check.ResponseWriter, req check.Request, m protoreflect.MethodDescriptor) error {
	add := func(format string, args ...any) {
		w.AddAnnotation(check.WithDescriptor(m), check.WithMessagef(format, args...))
	}
	o := option(req, m, "access")
	if o == nil {
		add("say who can call `%s`, such as `option (access).role = EDITOR;`", m.Name())
		return nil
	}
	reads := strings.HasPrefix(string(m.Name()), "Get") || strings.HasPrefix(string(m.Name()), "List")
	owned := hasOwner(req, m.Input())
	a := o.Message()
	rule := a.WhichOneof(a.Descriptor().Oneofs().ByName("rule"))
	if rule == nil {
		add("set `role`, `by_owner` or `public` in the `access` of `%s`", m.Name())
		return nil
	}
	want := ""
	switch rule.Name() {
	case "public":
		if !a.Get(rule).Bool() {
			add("`public` is always `true`. If `%s` needs a login, set `role`", m.Name())
			return nil
		}
		want = "Needs no login."
	case "role":
		role := roleName(a, "role")
		switch {
		case role == "":
			add("set a real role in the `access` of `%s`", m.Name())
			return nil
		case role == "Member" && owned && !reads:
			add("use `by_owner` in the `access` of `%s`. With only `MEMBER`, everybody can change what belongs to others", m.Name())
			return nil
		}
		want = "Needs " + role + "."
		if role == "Member" && reads && !needs.MatchString(leading(m)) {
			return nil
		}
	case "by_owner":
		by := a.Get(rule).Message()
		own, others := roleName(by, "own"), roleName(by, "others")
		switch {
		case own == "" || others == "":
			add("set both `own` and `others` in the `access` of `%s`", m.Name())
			return nil
		case by.Get(field(by, "others")).Enum() <= by.Get(field(by, "own")).Enum():
			add("`others` must be a higher role than `own` in the `access` of `%s`. If they are the same, set `role`", m.Name())
			return nil
		case !owned:
			add("nobody can see whose it is in `%s`: `by_owner` needs a resource below a user or player, or one with a field that has `owner`", m.Input().Name())
			return nil
		}
		want = "Needs " + own + " for your own, and " + others + " for others."
	}
	if got := needs.FindAllString(strings.Join(strings.Fields(leading(m)), " "), -1); !slices.Equal(got, []string{want}) {
		add("write `%s` in the comment of `%s`, as its `access` says", want, m.Name())
	}
	return nil
}

// hasOwner says if the server can see from the request whose the resource is.
func hasOwner(req check.Request, m protoreflect.MessageDescriptor) bool {
	var types []string
	for _, n := range []protoreflect.Name{"path", "paths", "parent"} {
		if f := m.Fields().ByName(n); f != nil {
			types = append(types, info(f).GetResourceReference()...)
			types = append(types, info(f).GetResourceReferenceChildType()...)
		}
	}
	if len(types) == 0 {
		if f := resourceField(m); f != nil {
			return ownedResource(req, f.Message(), resourceOpt(f.Message()))
		}
	}
	for r := range topMessages(req) {
		if opt := resourceOpt(r); opt != nil && slices.Contains(types, opt.GetType()) {
			return ownedResource(req, r, opt)
		}
	}
	return false
}

func ownedResource(req check.Request, m protoreflect.MessageDescriptor, opt *aep.ResourceDescriptor) bool {
	for _, p := range opt.GetPattern() {
		if strings.HasPrefix(p, "users/") || strings.HasPrefix(p, "players/") {
			return true
		}
	}
	for f := range each(m.Fields()) {
		if o := option(req, f, "owner"); o != nil && o.Bool() {
			return true
		}
	}
	return false
}

// option gives an option of our own, such as `access`, or nil. The plugin has no Go code for them, so it reads them with
// their description in the schema.
func option(req check.Request, d protoreflect.Descriptor, name protoreflect.Name) *protoreflect.Value {
	raw, err := proto.Marshal(d.Options())
	if err != nil || len(raw) == 0 {
		return nil
	}
	for _, file := range req.FileDescriptors() {
		x := file.ProtoreflectFileDescriptor().Extensions().ByName(name)
		if x == nil || x.ContainingMessage().FullName() != d.Options().ProtoReflect().Descriptor().FullName() {
			continue
		}
		t := dynamicpb.NewExtensionType(x)
		types := new(protoregistry.Types)
		if types.RegisterExtension(t) != nil {
			return nil
		}
		opts := dynamicpb.NewMessage(x.ContainingMessage())
		if (proto.UnmarshalOptions{Resolver: types}).Unmarshal(raw, opts) != nil || !opts.Has(t.TypeDescriptor()) {
			return nil
		}
		v := opts.Get(t.TypeDescriptor())
		return &v
	}
	return nil
}

func field(m protoreflect.Message, name protoreflect.Name) protoreflect.FieldDescriptor {
	return m.Descriptor().Fields().ByName(name)
}

// roleName gives the role in the field as in a comment, such as `Editor`, or nothing if it is not a real one.
func roleName(m protoreflect.Message, name protoreflect.Name) string {
	f := field(m, name)
	n := m.Get(f).Enum()
	v := f.Enum().Values().ByNumber(n)
	if n == 0 || v == nil {
		return ""
	}
	s := string(v.Name())
	return s[:1] + strings.ToLower(s[1:])
}
