import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";

import { ErrorNotice, Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { ErrorInfoSchema } from "@/gen/errors/google/rpc/error_details_pb";

const roleTooLow = new ConnectError(
  "Nothing was changed. DownloadService needs the role EDITOR.",
  Code.PermissionDenied,
  undefined,
  [{ desc: ErrorInfoSchema, value: create(ErrorInfoSchema, { reason: "ROLE_TOO_LOW" }) }],
);

export default (
  <>
    <Notice title="No charts">The library has no charts yet, or none fits the search.</Notice>
    <Notice title="There is no such page" action={<Button variant="outline">Go to the charts</Button>} />
    <ErrorNotice error={roleTooLow} />
    <ErrorNotice error={new TypeError("Failed to fetch")} action={<Button variant="outline">Try again</Button>} />
  </>
);
