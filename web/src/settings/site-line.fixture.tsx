import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";

import { type Indexer, Indexer_Provides, Indexer_State, IndexerSchema } from "@/gen/api/grooverr/v1/indexer_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import { SiteLine } from "@/settings/site-line";

const site = {
  displayName: "Step Harbor",
  siteUrl: "https://example.com/",
  enabled: true,
  state: Indexer_State.ACTIVE,
  provides: [Indexer_Provides.RELEASES, Indexer_Provides.LEVELS, Indexer_Provides.PLAY_COUNTS],
  readTime: timestampFromDate(new Date(2026, 0, 1, 11, 30)),
};
const problem = (message: string, reason = Problem_Reason.SITE_DOWN) => [{ message, reason }];
const sites: Indexer[] = [
  create(IndexerSchema, { ...site, path: "indexers/a" }),
  create(IndexerSchema, { ...site, path: "indexers/b", enabled: false }),
  create(IndexerSchema, { ...site, path: "indexers/f", state: Indexer_State.CREATING, readTime: undefined }),
  create(IndexerSchema, {
    ...site,
    path: "indexers/c",
    state: Indexer_State.SUSPENDED,
    problems: problem("The site does not answer."),
    retryTime: timestampFromDate(new Date(2026, 0, 1, 14, 30)),
  }),
  create(IndexerSchema, {
    ...site,
    path: "indexers/d",
    state: Indexer_State.FAILED,
    problems: problem("The site changed, and this version of Grooverr cannot read it."),
  }),
  create(IndexerSchema, {
    ...site,
    path: "indexers/e",
    displayName: "Tide Box",
    provides: [Indexer_Provides.RELEASES],
    state: Indexer_State.SUSPENDED,
    problems: problem("The site refuses programs.", Problem_Reason.INDEXER_BLOCKED),
    retryTime: timestampFromDate(new Date(2026, 0, 2, 14, 10)),
  }),
];
const nothing = () => {};

export default (
  <div className="w-160 max-w-full divide-y rounded-lg border bg-card pl-3 text-card-foreground">
    {sites.map((each, index) => (
      <SiteLine
        key={each.path}
        site={each}
        disabled={index === 1}
        onTurn={nothing}
        onTest={nothing}
        isTesting={index === 3}
        works={index === 0}
      />
    ))}
  </div>
);
