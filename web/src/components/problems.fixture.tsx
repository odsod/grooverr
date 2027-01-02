import { create } from "@bufbuild/protobuf";

import { Problems } from "@/components/problems";
import { Problem_Reason, ProblemSchema } from "@/gen/api/grooverr/v1/problem_pb";

export default (
  <Problems
    problems={[
      create(ProblemSchema, { reason: Problem_Reason.STORAGE_FAILED, message: "`/data/songs` cannot be read." }),
      create(ProblemSchema, { reason: Problem_Reason.STORAGE_LOW, message: "The disk has only 1 GB left." }),
    ]}
  />
);
