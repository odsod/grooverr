package main

import (
	"iter"
	"slices"
	"strings"
	"unicode"

	aep "buf.build/gen/go/aep/api/protocolbuffers/go/aep/api"
	"buf.build/gen/go/bufbuild/protovalidate/protocolbuffers/go/buf/validate"
	"buf.build/go/bufplugin/check"
	"google.golang.org/protobuf/encoding/protowire"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
)

var standardFieldsOrder = strings.Fields("path display_name create_time update_time etag state problems")
var order = strings.Fields("series pack song song-preview chart course library view player favorite playlist score user key session source find find-preview download health")

// each goes through a list of descriptors.
func each[T any](list interface {
	Len() int
	Get(int) T
}) iter.Seq[T] {
	return func(yield func(T) bool) {
		for i := range list.Len() {
			if !yield(list.Get(i)) {
				return
			}
		}
	}
}

// topMessages goes through the messages at the top of all files.
func topMessages(req check.Request) iter.Seq[protoreflect.MessageDescriptor] {
	return func(yield func(protoreflect.MessageDescriptor) bool) {
		for _, d := range req.FileDescriptors() {
			for m := range each(d.ProtoreflectFileDescriptor().Messages()) {
				if !yield(m) {
					return
				}
			}
		}
	}
}

// hasType says if the type of the field is t.
func hasType(f protoreflect.FieldDescriptor, t protoreflect.Descriptor) bool {
	return f.Message() != nil && f.Message().FullName() == t.FullName() || f.Enum() != nil && f.Enum().FullName() == t.FullName()
}

func resourceOpt(m protoreflect.MessageDescriptor) *aep.ResourceDescriptor {
	r, _ := proto.GetExtension(m.Options(), aep.E_Resource).(*aep.ResourceDescriptor)
	return r
}
func resourceName(m protoreflect.MessageDescriptor) string { return trimType(resourceOpt(m).GetType()) }
func trimType(t string) string {
	if i := strings.LastIndex(t, "/"); i >= 0 {
		return t[i+1:]
	}
	return t
}
func info(f protoreflect.FieldDescriptor) *aep.FieldInfo {
	i, _ := proto.GetExtension(f.Options(), aep.E_FieldInfo).(*aep.FieldInfo)
	return i
}
func fieldRules(f protoreflect.FieldDescriptor) *validate.FieldRules {
	r, _ := proto.GetExtension(f.Options(), validate.E_Field).(*validate.FieldRules)
	return r
}
func hasFieldRule(f protoreflect.FieldDescriptor) bool {
	return proto.HasExtension(f.Options(), validate.E_Field)
}

// ownStringRules gives the names of the rules of `rules.proto` that are set. The plugin has no Go code for them, so
// it finds them by number.
func ownStringRules(req check.Request, rules *validate.StringRules) []string {
	var names []string
	b, _ := proto.Marshal(rules)
	for len(b) > 0 {
		number, _, n := protowire.ConsumeField(b)
		if n < 0 {
			break
		}
		b = b[n:]
		for _, d := range req.FileDescriptors() {
			for x := range each(d.ProtoreflectFileDescriptor().Extensions()) {
				if x.Number() == number && x.ContainingMessage().FullName() == rules.ProtoReflect().Descriptor().FullName() {
					names = append(names, string(x.Name()))
				}
			}
		}
	}
	return names
}
func hasBehavior(f protoreflect.FieldDescriptor, b aep.FieldBehavior) bool {
	return slices.Contains(info(f).GetFieldBehavior(), b)
}
func isRequest(m protoreflect.MessageDescriptor) bool {
	return strings.HasSuffix(string(m.Name()), "Request")
}
func isResponse(m protoreflect.MessageDescriptor) bool {
	return strings.HasSuffix(string(m.Name()), "Response")
}
func leading(d protoreflect.Descriptor) string {
	return d.ParentFile().SourceLocations().ByDescriptor(d).LeadingComments
}
func startLine(d protoreflect.Descriptor) int {
	return d.ParentFile().SourceLocations().ByDescriptor(d).StartLine
}

// celNames says if a CEL rule of the message has the text.
func celNames(m protoreflect.MessageDescriptor, text string) bool {
	rules, _ := proto.GetExtension(m.Options(), validate.E_Message).(*validate.MessageRules)
	return slices.ContainsFunc(rules.GetCel(), func(r *validate.Rule) bool { return strings.Contains(r.GetExpression(), text) })
}
func resourceOfType(req check.Request, typ string) *aep.ResourceDescriptor {
	for m := range topMessages(req) {
		if r := resourceOpt(m); r.GetType() == typ {
			return r
		}
	}
	return nil
}
func messageNamed(req check.Request, name string) protoreflect.MessageDescriptor {
	for m := range topMessages(req) {
		if string(m.Name()) == name {
			return m
		}
	}
	return nil
}
func resourceField(m protoreflect.MessageDescriptor) protoreflect.FieldDescriptor {
	for f := range each(m.Fields()) {
		if f.Kind() == protoreflect.MessageKind && !f.IsList() && resourceOpt(f.Message()) != nil {
			return f
		}
	}
	return nil
}
func parentPatterns(patterns []string) []string {
	var out []string
	for _, p := range patterns {
		if parts := strings.Split(p, "/"); len(parts) > 2 {
			out = append(out, strings.Join(parts[:len(parts)-2], "/"))
		}
	}
	return out
}
func camelCase(snake string) string {
	var b strings.Builder
	for part := range strings.SplitSeq(snake, "_") {
		b.WriteString(strings.ToUpper(part[:1]) + part[1:])
	}
	return b.String()
}
func snakeCase(camel string) string {
	var b strings.Builder
	for i, r := range camel {
		if unicode.IsUpper(r) && i > 0 {
			b.WriteByte('_')
		}
		b.WriteRune(unicode.ToLower(r))
	}
	return b.String()
}
func fieldName(name string) string { return strings.ReplaceAll(name, "-", "_") }
func isInputField(f protoreflect.FieldDescriptor) bool {
	m, ok := f.Parent().(protoreflect.MessageDescriptor)
	return ok && !hasBehavior(f, aep.FieldBehavior_FIELD_BEHAVIOR_OUTPUT_ONLY) && isInputMessage(m)
}
func isInputMessage(m protoreflect.MessageDescriptor) bool {
	if m.Parent() == m.ParentFile() {
		return isRequest(m) || resourceOpt(m) != nil
	}
	parent, ok := m.Parent().(protoreflect.MessageDescriptor)
	if !ok {
		return false
	}
	for f := range each(parent.Fields()) {
		if hasType(f, m) && isInputField(f) {
			return true
		}
	}
	return false
}
