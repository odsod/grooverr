package main

import (
	"context"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	descriptorv1 "buf.build/gen/go/bufbuild/bufplugin/protocolbuffers/go/buf/plugin/descriptor/v1"
	"buf.build/go/bufplugin/check"
	"buf.build/go/bufplugin/check/checktest"
	"buf.build/go/bufplugin/descriptor"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/types/descriptorpb"
)

const header = `edition = "2024";

package grooverr.v1;

import "aep/api/field_info.proto";
import "aep/api/resource.proto";
import "buf/validate/validate.proto";
import "google/protobuf/empty.proto";
import "google/protobuf/field_mask.proto";
import "google/protobuf/timestamp.proto";

`

type ruleCase struct {
	id   string
	name string // only if the rule has several cases
	good string
	bad  string
	want string
	line int
}

var cases = []ruleCase{
	{
		id: "GROOVERR_EDITION",
		good: `
message Test {}
`,
		bad: `syntax = "proto3";

package grooverr.v1;

message Test {}
`,
		want: "set `edition = \"2024\"`",
		line: 1,
	},
	{
		id: "GROOVERR_FILE_LAYOUT",
		good: `
message Test {}
`,
		bad: `
message Test {}

message Extra {}
`,
		want: "move `Extra` to `extra.proto`",
		line: 3,
	},
	{
		id: "GROOVERR_SHARED_TYPE",
		good: `
message Projection {
  Extra extra = 1;
  message Extra {}
}
`,
		bad: `
message Projection {
  Extra extra = 1;
}

message Extra {}
`,
		want: "nest `Extra` in `Projection`, because only `Projection` uses it",
		line: 5,
	},
	{
		id: "GROOVERR_RULE_BELOW_FIELDS",
		good: `
message Thing {
  int32 min = 1;
  int32 max = 2;
  option (buf.validate.message).cel = {
    id: "thing.range"
    message: "min is lower than max"
    expression: "this.min < this.max"
  };
  oneof what {
    string a = 3;
    string b = 4;
  }
  option (buf.validate.message).cel = {
    id: "thing.a"
    message: "a has a min"
    expression: "!has(this.a) || has(this.min)"
  };
  int32 other = 5;
}
`,
		bad: `
message Thing {
  option (buf.validate.message).cel = {
    id: "thing.range"
    message: "min is lower than max"
    expression: "this.min < this.max"
  };
  int32 min = 1;
  int32 max = 2;
}
`,
		want: "move the rule on `min`, `max` directly below the field `max`",
		line: 8,
	},
	{
		id: "GROOVERR_RULE_BELOW_FIELDS",
		good: `
message Thing {
  string a = 1;
  string b = 2;
  option (buf.validate.message).oneof = {fields: ["a", "b"]};
  int32 other = 3;
}
`,
		bad: `
message Thing {
  string a = 1;
  string b = 2;
  int32 other = 3;
  option (buf.validate.message).oneof = {fields: ["a", "b"]};
}
`,
		want: "move the rule on `a`, `b` directly below the field `b`",
		line: 3,
	},
	{
		id: "GROOVERR_NESTED_BELOW_USE",
		good: `
message Song {
  State state = 1;
  enum State {
    STATE_UNSPECIFIED = 0;
  }
}
`,
		bad: `
message Song {
  State state = 1;
  string name = 2;
  enum State {
    STATE_UNSPECIFIED = 0;
  }
}
`,
		want: "move `State` directly below the field `state`",
		line: 4,
	},
	{
		id: "GROOVERR_RESOURCE_ORDER",
		good: `
message Song {
  option (aep.api.resource) = {
    type: "grooverr.dance/song"
    singular: "song"
    plural: "songs"
    pattern: "songs/{song_id}"
  };
  string pack = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/pack"];
}
`,
		bad: `
message Song {
  option (aep.api.resource) = {
    type: "grooverr.dance/song"
    singular: "song"
    plural: "songs"
    pattern: "songs/{song_id}"
  };
  string projection = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/projection"];
}
`,
		want: "`song` refers to `projection`, which comes later in the order",
		line: 8,
	},
	{
		id: "GROOVERR_STANDARD_FIELDS",
		good: `
message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string path = 1;
  string display_name = 2;
  string filter = 3;
}
`,
		bad: `
message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string path = 1;
  string filter = 2;
  State state = 3;
  enum State {
    STATE_UNSPECIFIED = 0;
  }
}
`,
		want: "move `state` before `filter`",
		line: 10,
	},
	{
		id: "GROOVERR_STANDARD_FIELDS",
		good: `
message Thing {
  string path = 1;
  google.protobuf.Timestamp create_time = 2;
  string display_name = 3;
}
`,
		bad: `
message Thing {
  string path = 1;
  string display_name = 2;
  google.protobuf.Timestamp create_time = 3;
}
`,
		want: "move `create_time` before `display_name`",
		line: 4,
	},
	{
		id: "GROOVERR_STANDARD_FIELDS",
		good: `
message Steps {
  repeated Note notes = 1;
  message Note {
    Type type = 1;
    int32 column = 2;
    enum Type {
      TYPE_UNSPECIFIED = 0;
    }
  }
}
`,
		bad: `
message Steps {
  repeated Note notes = 1;
  message Note {
    int32 column = 1;
    Type type = 2;
    enum Type {
      TYPE_UNSPECIFIED = 0;
    }
  }
}
`,
		want: "move `type` before `column`",
		line: 5,
	},
	{
		id: "GROOVERR_PROBLEMS",
		good: `
message Problem {}

message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  repeated Problem problems = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
}
`,
		bad: `
message Problem {}

message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string problem = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
}
`,
		want: "use `repeated Problem problems` in place of `problem`",
		line: 10,
	},
	{
		id: "GROOVERR_PROBLEMS",
		good: `
message Problem {}

message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string resource = 1;
  Problem problem = 2;
}
`,
		bad: `
message Problem {}

message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  Problem problem = 1;
}
`,
		want: "use `repeated Problem problems` in place of `problem`",
		line: 10,
	},
	{
		id: "GROOVERR_FIELD_BEHAVIOR",
		good: `
message GetProjectionRequest {
  string path = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_REQUIRED];
}
`,
		bad: `
message GetProjectionRequest {
  string path = 1;
}
`,
		want: "say who writes `path`: add `field_behavior`",
		line: 2,
	},
	{
		id: "GROOVERR_REQUIRED",
		good: `
message GetProjectionRequest {
  string path = 1 [
    (aep.api.field_info).field_behavior = FIELD_BEHAVIOR_REQUIRED,
    (buf.validate.field).required = true
  ];
}
`,
		bad: `
message GetProjectionRequest {
  string path = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_REQUIRED];
}
`,
		want: "give `path` both `FIELD_BEHAVIOR_REQUIRED` and the rule `required`, or none",
		line: 2,
	},
	{
		id: "GROOVERR_NUMBER_RULES",
		good: `
message Score {
  int32 level = 1 [(buf.validate.field).int32.gte = 0];
  double percent = 2 [(buf.validate.field).double = {gte: 0, lte: 100, finite: true}];
}
`,
		bad: `
message Score {
  int32 level = 1 [(buf.validate.field).int32.gte = 0];
  double percent = 2 [(buf.validate.field).double = {gte: 0, lte: 100}];
}
`,
		want: "say which values `percent` can have",
		line: 3,
	},
	{
		id: "GROOVERR_ONE_PATTERN",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "players/{player_id}/widgets/{widget_id}"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
}
`,
		want: "give `Widget` one `pattern` and not 2",
		line: 1,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		want: "add `View view` to `Widget`",
		line: 1,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
  int32 part_count = 4;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		want: "move `part_count` above `view`",
		line: 17,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  // The parts. Only with the view ~FULL~.
  repeated string parts = 4;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The names. Only with the view ~FULL~.
  repeated string names = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		want: "move `parts` below the field `view`",
		line: 10,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OPTIONAL];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		want: "make `view` of `Widget` `OUTPUT_ONLY`",
		line: 9,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		want: "that only `FULL` has below `view`",
		line: 9,
	},
	{
		id: "GROOVERR_VIEW",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
  View view = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OUTPUT_ONLY];
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
  // The parts. Only with the view ~FULL~.
  repeated string parts = 3;
}

message ListWidgetsRequest {
  Widget.View view = 1;
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
}

message ListWidgetsRequest {
  View view = 1;
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
    FULL = 2;
  }
}
`,
		want: "nest the enum `View` in the resource",
		line: 12,
	},
	{
		id: "GROOVERR_LINK_DISPLAY_NAME",
		good: `
message Entry {
  string display_name = 1;
  oneof pick {
    string song = 2 [(aep.api.field_info).resource_reference = "grooverr.dance/song"];
    string rule = 3;
  }
}
`,
		bad: `
message Entry {
  oneof pick {
    string song = 2 [(aep.api.field_info).resource_reference = "grooverr.dance/song"];
    string rule = 3;
  }
}
`,
		want: "add `display_name` to `Entry`, with the name of its `song`",
		line: 2,
	},
	{
		id: "GROOVERR_FORCE",
		good: `
message Part {
  option (aep.api.resource) = {
    type: "grooverr.dance/part"
    singular: "part"
    plural: "parts"
    pattern: "widgets/{widget_id}/parts/{part_id}"
    parent: "grooverr.dance/widget"
  };
}

message DeleteWidgetRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/widget"];
  bool force = 2;
}
`,
		bad: `
message Part {
  option (aep.api.resource) = {
    type: "grooverr.dance/part"
    singular: "part"
    plural: "parts"
    pattern: "widgets/{widget_id}/parts/{part_id}"
    parent: "grooverr.dance/widget"
  };
}

message DeleteWidgetRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/widget"];
}
`,
		want: "add `bool force` to `DeleteWidgetRequest`, because the resource can have children: part",
		line: 11,
	},
	{
		id: "GROOVERR_FORCE",
		good: `
message Part {
  option (aep.api.resource) = {
    type: "grooverr.dance/part"
    singular: "part"
    plural: "parts"
    pattern: "widgets/{widget_id}/part"
    parent: "grooverr.dance/widget"
  };
}

message DeleteWidgetRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/widget"];
}
`,
		bad: `
message Part {
  option (aep.api.resource) = {
    type: "grooverr.dance/part"
    singular: "part"
    plural: "parts"
    pattern: "widgets/{widget_id}/part"
    parent: "grooverr.dance/widget"
  };
}

message DeleteWidgetRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/widget"];
  bool force = 2;
}
`,
		want: "remove `force` from `DeleteWidgetRequest`",
		line: 13,
	},
	{
		id: "GROOVERR_INPUT_RULES",
		good: `
enum Size {
  SIZE_UNSPECIFIED = 0;
  BIG = 1;
}

message GetWidgetRequest {
  Size size = 1 [(buf.validate.field).enum = {defined_only: true, not_in: [0]}];
  View view = 2;
  enum View {
    VIEW_UNSPECIFIED = 0;
    BASIC = 1;
  }
}
`,
		bad: `
enum Size {
  SIZE_UNSPECIFIED = 0;
  BIG = 1;
}

message GetWidgetRequest {
  Size size = 1 [(buf.validate.field).enum = {defined_only: true}];
}
`,
		want: "add the enum rule `defined_only: true, not_in: [0]` to `size`",
		line: 7,
	},
	{
		id: "GROOVERR_ONEOF_REQUIRED",
		good: `
message Thing {
  oneof target {
    option (buf.validate.oneof).required = true;
    string chart = 1;
    string pack = 2;
  }
}
`,
		bad: `
message Thing {
  oneof target {
    string chart = 1;
    string pack = 2;
  }
}
`,
		want: "add `option (buf.validate.oneof).required = true` to `target`",
		line: 2,
	},
	{
		id: "GROOVERR_REDACT",
		good: `
message Thing {
  string secret_value = 1 [debug_redact = true];
  string next_page_token = 2;
  bool has_cookie = 3;
}
`,
		bad: `
message Thing {
  string secret_value = 1;
}
`,
		want: "add `debug_redact = true` to `secret_value`",
		line: 2,
	},
	{
		id: "GROOVERR_REDACT",
		good: `
message Thing {
  string pin = 1 [debug_redact = true, (aep.api.field_info).field_behavior = FIELD_BEHAVIOR_INPUT_ONLY];
}
`,
		bad: `
message Thing {
  string pin = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_INPUT_ONLY];
}
`,
		want: "add `debug_redact = true` to `pin`",
		line: 2,
	},
	{
		id: "GROOVERR_READ_MASK",
		good: `
message UpdateThingRequest {
  google.protobuf.FieldMask update_mask = 1;
}
`,
		bad: `
message ListThingsRequest {
  google.protobuf.FieldMask read_mask = 1;
}
`,
		want: "use an enum `view` with `BASIC` and `FULL` in place of `read_mask`",
		line: 2,
	},
	{
		id: "GROOVERR_CREATE_REQUEST",
		good: `
message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string filter = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_REQUIRED];
}

message CreateProjectionRequest {
  option (buf.validate.message).cel = {
    id: "projection.filter"
    message: "must have a filter"
    expression: "has(this.projection.filter)"
  };
  Projection projection = 1;
}
`,
		bad: `
message Projection {
  option (aep.api.resource) = {
    type: "grooverr.dance/projection"
    singular: "projection"
    plural: "projections"
    pattern: "projections/{projection_id}"
  };
  string filter = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_REQUIRED];
}

message CreateProjectionRequest {
  Projection projection = 1;
}
`,
		want: "add a CEL rule to `CreateProjectionRequest` that `projection.filter` must be there",
		line: 11,
	},
	{
		id: "GROOVERR_UPDATE_REQUEST",
		good: `
message Pack {
  option (aep.api.resource) = {
    type: "grooverr.dance/pack"
    singular: "pack"
    plural: "packs"
    pattern: "packs/{pack_id}"
  };
  string display_name = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OPTIONAL];
  int32 year = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OPTIONAL];
}

message UpdatePackRequest {
  Pack pack = 1;
  google.protobuf.FieldMask update_mask = 2 [
    (buf.validate.field).field_mask = {
      in: ["display_name", "year"]
    }
  ];
}
`,
		bad: `
message Pack {
  option (aep.api.resource) = {
    type: "grooverr.dance/pack"
    singular: "pack"
    plural: "packs"
    pattern: "packs/{pack_id}"
  };
  string display_name = 1 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OPTIONAL];
  int32 year = 2 [(aep.api.field_info).field_behavior = FIELD_BEHAVIOR_OPTIONAL];
}

message UpdatePackRequest {
  Pack pack = 1;
  google.protobuf.FieldMask update_mask = 2 [
    (buf.validate.field).field_mask = {
      in: ["display_name"]
    }
  ];
}
`,
		want: "the mask must also have `year`",
		line: 14,
	},
	{
		id: "GROOVERR_LINK_NAME",
		good: `
message User {
  option (aep.api.resource) = {
    type: "grooverr.dance/user"
    singular: "user"
    plural: "users"
    pattern: "users/{user_id}"
  };
  string user_agent = 1;
  string unresolved_user = 2;
}
`,
		bad: `
message User {
  option (aep.api.resource) = {
    type: "grooverr.dance/user"
    singular: "user"
    plural: "users"
    pattern: "users/{user_id}"
  };
  string owner_user = 1;
}
`,
		want: "add `resource_reference = \"grooverr.dance/user\"` to `owner_user`",
		line: 8,
	},
	{
		id: "GROOVERR_RESOURCE_ORDER",
		good: `
message Shared {
  string pack = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/pack"];
}

message Song {
  option (aep.api.resource) = {
    type: "grooverr.dance/song"
    singular: "song"
    plural: "songs"
    pattern: "songs/{song_id}"
  };
  Shared shared = 1;
}
`,
		bad: `
message Shared {
  string projection = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/projection"];
}

message Song {
  option (aep.api.resource) = {
    type: "grooverr.dance/song"
    singular: "song"
    plural: "songs"
    pattern: "songs/{song_id}"
  };
  Shared shared = 1;
}
`,
		want: "`song` refers to `projection`, which comes later in the order",
		line: 2,
	},
	{
		id: "GROOVERR_LINK_NAME",
		good: `
message Projection {
  string owner_user = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/user"];
}
`,
		bad: `
message Projection {
  string owner = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/user"];
}
`,
		want: "rename `owner` to end in `user`",
		line: 2,
	},
	{
		id: "GROOVERR_LINK_NAME",
		good: `
message Issue {
  string resource = 1 [(aep.api.field_info) = {resource_reference: ["grooverr.dance/pack", "grooverr.dance/song"]}];
}
`,
		bad: `
message Issue {
  string song = 1 [(aep.api.field_info) = {resource_reference: ["grooverr.dance/pack", "grooverr.dance/song"]}];
}
`,
		want: "rename `song` to end in `resource`",
		line: 2,
	},
	{
		id: "GROOVERR_UNRESOLVED",
		good: `
message Score {
  oneof played {
    string chart = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/chart"];
    string unresolved_chart = 2;
  }
}
`,
		bad: `
message Score {
  string unresolved_chart = 1;
}
`,
		want: "add `chart`",
		line: 2,
	},
	{
		id: "GROOVERR_ENUM_VALUE_PREFIX",
		good: `
enum Sync {
  SYNC_UNSPECIFIED = 0;
  SYNC_UNKNOWN = 1;
  ITG_SYNC = 3;
}
`,
		bad: `
enum Sync {
  SYNC_UNSPECIFIED = 0;
  SYNC_LATE = 1;
}
`,
		want: "rename `SYNC_LATE` to `LATE`",
		line: 3,
	},
	{
		id: "GROOVERR_CREATE_TIME",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  google.protobuf.Timestamp create_time = 1;
}

service WidgetService {
  rpc CreateWidget(google.protobuf.Empty) returns (Widget);
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
}

service WidgetService {
  rpc CreateWidget(google.protobuf.Empty) returns (Widget);
}
`,
		want: "add `create_time` to `Widget`, because `CreateWidget` makes it",
		line: 12,
	},
	{
		id: "GROOVERR_UPDATE_TIME",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  google.protobuf.Timestamp update_time = 1;
}

service WidgetService {
  rpc UpdateWidget(google.protobuf.Empty) returns (Widget);
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
  string path = 1;
}

service WidgetService {
  rpc UpdateWidget(google.protobuf.Empty) returns (Widget);
}
`,
		want: "add `update_time` to `Widget`, because `UpdateWidget` changes it",
		line: 12,
	},
	{
		id: "GROOVERR_ENUM_VALUE_PREFIX",
		good: `
enum Sync {
  SYNC_UNSPECIFIED = 0;
  SYNC_UNKNOWN = 1;
  NULL_SYNC = 2;
}
`,
		bad: `
enum Sync {
  SYNC_UNSPECIFIED = 0;
  UNKNOWN = 1;
}
`,
		want: "rename `UNKNOWN` to `SYNC_UNKNOWN`",
		line: 3,
	},
	{
		id: "GROOVERR_IDEMPOTENCY",
		good: `
service ProjectionService {
  rpc GetProjection(google.protobuf.Empty) returns (google.protobuf.Empty) {
    option idempotency_level = NO_SIDE_EFFECTS;
  }
}
`,
		bad: `
service ProjectionService {
  rpc GetProjection(google.protobuf.Empty) returns (google.protobuf.Empty);
}
`,
		want: "set `idempotency_level` to `NO_SIDE_EFFECTS` on `GetProjection`",
		line: 2,
	},
	{
		id: "GROOVERR_LIST_CALL",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
}

message ListWidgetsRequest {
  // Supported:
  // - Text: ~display_name~.
  string filter = 1;
  // Supported: ~display_name~.
  string order_by = 2 [(buf.validate.field).cel = {
    id: "order_by"
    message: "must be a field"
    expression: "true"
  }];
  int32 max_page_size = 3 [(buf.validate.field).int32.gte = 0];
}

message ListWidgetsResponse {
  repeated Widget results = 1 [(buf.validate.field).repeated.max_items = 1000];
  int32 total_size = 2;
}

service WidgetService {
  rpc ListWidgets(ListWidgetsRequest) returns (ListWidgetsResponse) {
    option idempotency_level = NO_SIDE_EFFECTS;
  }
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
}

message ListWidgetsRequest {
  string filter = 1;
}

message ListWidgetsResponse {
  repeated Widget results = 1 [(buf.validate.field).repeated.max_items = 1000];
  int32 total_size = 2;
}

service WidgetService {
  rpc ListWidgets(ListWidgetsRequest) returns (ListWidgetsResponse) {
    option idempotency_level = NO_SIDE_EFFECTS;
  }
}
`,
		want: "say in the comment of `filter` what it supports, after `Supported:`",
		line: 11,
	},
	{
		id: "GROOVERR_LIST_CALL",
		good: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
}

message ListWidgetsRequest {
  // Supported:
  // - Text: ~display_name~.
  string filter = 1;
  // Supported: ~display_name~.
  string order_by = 2 [(buf.validate.field).cel = {
    id: "order_by"
    message: "must be a field"
    expression: "true"
  }];
  int32 max_page_size = 3 [(buf.validate.field).int32.gte = 0];
}

message ListWidgetsResponse {
  repeated Widget results = 1 [(buf.validate.field).repeated.max_items = 1000];
  int32 total_size = 2;
}

service WidgetService {
  rpc ListWidgets(ListWidgetsRequest) returns (ListWidgetsResponse) {
    option idempotency_level = NO_SIDE_EFFECTS;
  }
}
`,
		bad: `
message Widget {
  option (aep.api.resource) = {
    type: "grooverr.dance/widget"
    singular: "widget"
    plural: "widgets"
    pattern: "widgets/{widget_id}"
  };
}

message ListWidgetsRequest {
  // Supported:
  // - Text: ~display_name~.
  string filter = 1;
  // Supported: ~display_name~.
  string order_by = 2 [(buf.validate.field).cel = {
    id: "order_by"
    message: "must be a field"
    expression: "true"
  }];
  int32 max_page_size = 3 [(buf.validate.field).int32.gte = 0];
}

message ListWidgetsResponse {
  repeated Widget results = 1;
  int32 total_size = 2;
}

service WidgetService {
  rpc ListWidgets(ListWidgetsRequest) returns (ListWidgetsResponse) {
    option idempotency_level = NO_SIDE_EFFECTS;
  }
}
`,
		want: "set `(buf.validate.field).repeated.max_items = 1000` on `results`",
		line: 24,
	},
	{
		id: "GROOVERR_BATCH_CALL",
		good: `
message Thing {}

message BatchDeleteThingsRequest {
  option (buf.validate.message).cel = {
    id: "paths"
    message: "must have paths"
    expression: "this.paths.all(p, p.startsWith(this.parent + '/'))"
  };
  repeated string paths = 1 [(buf.validate.field).repeated.max_items = 1000];
}

message BatchDeleteThingsResponse {}

service ThingService {
  rpc DeleteThing(Thing) returns (Thing);
  rpc BatchDeleteThings(BatchDeleteThingsRequest) returns (BatchDeleteThingsResponse);
}
`,
		bad: `
message Thing {}

message BatchDeleteThingsRequest {
  option (buf.validate.message).cel = {
    id: "paths"
    message: "must have paths"
    expression: "this.paths.all(p, p.startsWith(this.parent + '/'))"
  };
  repeated string paths = 1;
}

message BatchDeleteThingsResponse {}

service ThingService {
  rpc DeleteThing(Thing) returns (Thing);
  rpc BatchDeleteThings(BatchDeleteThingsRequest) returns (BatchDeleteThingsResponse);
}
`,
		want: "set `max_items` on `paths`",
		line: 9,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "no option",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) {}
}
`,
		want: "say who can call `GetPack`",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "no real role",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ROLE_UNSPECIFIED; }
}
`,
		want: "set a real role",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "not public",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = false; }
}
`,
		want: "`public` is always `true`",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "no others",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER}; }
}
`,
		want: "set both `own` and `others`",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "others is not higher",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: EDITOR, others: EDITOR}; }
}
`,
		want: "must be a higher role",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "no owner",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Member for your own, and Editor for others.
  rpc UpdatePack(PackRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
}
`,
		want: "nobody can see whose it is in `PackRequest`",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "everybody can change it",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Member.
  rpc DeletePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
}
`,
		want: "use `by_owner`",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "no comment",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Deletes it.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
}
`,
		want: "write `Needs Admin.` in the comment",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "another role in the comment",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Editor.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
}
`,
		want: "write `Needs Admin.` in the comment",
		line: 57,
	},
	{
		id:   "GROOVERR_ACCESS",
		name: "comment of a read",
		good: accessSchema + `service S {
  // Deletes it. Needs Admin.
  rpc DeletePack(PackRequest) returns (google.protobuf.Empty) { option (access).role = ADMIN; }
  // Gets it.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
  // Needs Member for your own, and Editor for others.
  rpc UpdatePlaylist(PlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Makes
  // it. Needs Member for your own, and
  // Editor for others.
  rpc CreatePlaylist(NewPlaylistRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs Member for your own, and Editor for others.
  rpc CreateFavorite(FavoriteRequest) returns (google.protobuf.Empty) { option (access).by_owner = {own: MEMBER, others: EDITOR}; }
  // Needs no login.
  rpc CreateSession(google.protobuf.Empty) returns (google.protobuf.Empty) { option (access).public = true; }
}
`,
		bad: accessSchema + `service S {
  // Needs Admin.
  rpc GetPack(PackRequest) returns (google.protobuf.Empty) { option (access).role = MEMBER; }
}
`,
		want: "write `Needs Member.` in the comment",
		line: 57,
	},
}

// accessSchema has the options of access.proto and a few resources.
const accessSchema = `edition = "2024";

package grooverr.v1;

import "aep/api/field_info.proto";
import "aep/api/resource.proto";
import "google/protobuf/descriptor.proto";
import "google/protobuf/empty.proto";

extend google.protobuf.MethodOptions {
  Access access = 50001;
}
extend google.protobuf.FieldOptions {
  bool owner = 50001;
}
enum Role {
  ROLE_UNSPECIFIED = 0;
  MEMBER = 1;
  EDITOR = 2;
  ADMIN = 3;
}
message Access {
  oneof rule {
    Role role = 1;
    bool public = 2;
    ByOwner by_owner = 3;
  }
  message ByOwner {
    Role own = 1;
    Role others = 2;
  }
}
message Playlist {
  option (aep.api.resource) = {type: "grooverr.dance/playlist", pattern: "playlists/{playlist_id}"};
  string player = 1 [(owner) = true];
}
message Favorite {
  option (aep.api.resource) = {type: "grooverr.dance/favorite", pattern: "players/{player_id}/favorites/{favorite_id}"};
}
message Pack {
  option (aep.api.resource) = {type: "grooverr.dance/pack", pattern: "packs/{pack_id}"};
}
message PlaylistRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/playlist"];
}
message NewPlaylistRequest {
  Playlist playlist = 1;
}
message FavoriteRequest {
  string parent = 1 [(aep.api.field_info).resource_reference_child_type = "grooverr.dance/favorite"];
}
message PackRequest {
  string path = 1 [(aep.api.field_info).resource_reference = "grooverr.dance/pack"];
}
`

func TestSpec(t *testing.T) {
	checktest.SpecTest(t, spec)
}

func TestRules(t *testing.T) {
	for _, tc := range cases {
		t.Run(strings.TrimSpace(tc.id+" "+tc.name), func(t *testing.T) {
			t.Parallel()
			anns, _ := runRule(t, tc.id, tc.good)
			if len(anns) != 0 {
				t.Fatalf("good snippet gave %d annotations: %v", len(anns), anns)
			}
			anns, headerLines := runRule(t, tc.id, tc.bad)
			if len(anns) != 1 {
				t.Fatalf("bad snippet gave %d annotations, want 1: %v", len(anns), anns)
			}
			a := anns[0]
			if a.RuleID() != tc.id {
				t.Errorf("rule ID = %q, want %q", a.RuleID(), tc.id)
			}
			if !strings.Contains(a.Message(), tc.want) {
				t.Errorf("message = %q, want it to contain %q", a.Message(), tc.want)
			}
			if a.FileLocation() == nil {
				t.Fatal("annotation has no file location")
			}
			wantLine := headerLines + tc.line - 1
			if got := a.FileLocation().StartLine(); got != wantLine {
				t.Errorf("line = %d, want %d", got, wantLine)
			}
		})
	}
}

func TestEveryRuleHasCase(t *testing.T) {
	seen := map[string]bool{}
	for _, tc := range cases {
		seen[tc.id] = true
	}
	for _, r := range spec.Rules {
		if !seen[r.ID] {
			t.Errorf("rule %s has no case in the table", r.ID)
		}
	}
}

func TestOrderMatchesADR(t *testing.T) {
	b, err := os.ReadFile("../../docs/adr/0022-api-schema.md")
	if err != nil {
		t.Fatal(err)
	}
	var line string
	for _, l := range strings.Split(string(b), "\n") {
		if strings.Contains(l, "Series → Pack → Song") {
			line = l
			break
		}
	}
	if line == "" {
		t.Fatal("order line not found in ADR-0022")
	}
	start := strings.Index(line, "`")
	end := strings.LastIndex(line, "`")
	if start < 0 || end <= start {
		t.Fatal("order line has no quoted order")
	}
	got := strings.Join(order, " ")
	var wantNames []string
	for _, name := range strings.FieldsFunc(line[start+1:end], func(r rune) bool {
		return !(r >= 'a' && r <= 'z' || r >= 'A' && r <= 'Z' || r >= '0' && r <= '9')
	}) {
		wantNames = append(wantNames, strings.ReplaceAll(snakeCase(name), "_", "-"))
	}
	want := strings.Join(wantNames, " ")
	if got != want {
		t.Errorf("order = %q, want %q", got, want)
	}
}

// build compiles with buf itself, so that the examples can use the same edition and imports as the schema.
func build(t *testing.T, fileName, src string) *descriptorpb.FileDescriptorSet {
	t.Helper()
	dir := t.TempDir()
	lock, err := os.ReadFile("../../buf.lock")
	if err != nil {
		t.Fatal(err)
	}
	config := "version: v2\ndeps:\n  - buf.build/aep/api\n  - buf.build/bufbuild/protovalidate\n"
	for name, data := range map[string]string{"buf.yaml": config, "buf.lock": string(lock), fileName: src} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(data), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	var stderr strings.Builder
	cmd := exec.Command("buf", "build", "-o", "-#format=binpb")
	cmd.Dir = dir
	cmd.Stderr = &stderr
	image, err := cmd.Output()
	if err != nil {
		t.Fatalf("buf build: %v\n%s", err, &stderr)
	}
	files := &descriptorpb.FileDescriptorSet{}
	if err := proto.Unmarshal(image, files); err != nil {
		t.Fatal(err)
	}
	return files
}

func runRule(t *testing.T, id, snippet string) ([]check.Annotation, int) {
	t.Helper()
	ctx := context.Background()
	snippet = strings.ReplaceAll(strings.TrimPrefix(snippet, "\n"), "~", "`")
	src := header + snippet
	headerLines := strings.Count(header, "\n")
	if strings.Contains(snippet, "package ") {
		src = snippet
		headerLines = 0
	}
	const fileName = "test.proto"
	var protoFiles []*descriptorv1.FileDescriptor
	for _, fd := range build(t, fileName, src).GetFile() {
		protoFiles = append(protoFiles, descriptorv1.FileDescriptor_builder{
			FileDescriptorProto: fd,
			IsImport:            fd.GetName() != fileName,
		}.Build())
	}
	fds, err := descriptor.FileDescriptorsForProtoFileDescriptors(protoFiles)
	if err != nil {
		t.Fatalf("descriptors: %v", err)
	}
	req, err := check.NewRequest(fds, check.WithRuleIDs(id))
	if err != nil {
		t.Fatalf("request: %v", err)
	}
	client, err := check.NewClientForSpec(spec)
	if err != nil {
		t.Fatalf("client: %v", err)
	}
	resp, err := client.Check(ctx, req)
	if err != nil {
		t.Fatalf("check: %v", err)
	}
	return resp.Annotations(), headerLines
}

// Our own rules have no exceptions: a rule that does not fit is corrected.
func TestNoExceptionsToOurRules(t *testing.T) {
	config, err := os.ReadFile("../../buf.yaml")
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(config), "\n  disallow_comment_ignores: true\n") {
		t.Error("set `disallow_comment_ignores: true` in buf.yaml")
	}
	if strings.Contains(string(config), "GROOVERR_") {
		t.Error("buf.yaml turns off or picks single rules of GROOVERR: correct the rule or the schema")
	}
}
