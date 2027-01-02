import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";

import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import { type Site, Site_Provides, Site_State, SiteSchema } from "@/gen/api/grooverr/v1/site_pb";
import { SiteLine } from "@/settings/site-line";

const site = {
  displayName: "Step Harbor",
  pageUrl: "https://example.com/",
  enabled: true,
  state: Site_State.ACTIVE,
  provides: [Site_Provides.RELEASES, Site_Provides.LEVELS, Site_Provides.PLAY_COUNTS],
  readTime: timestampFromDate(new Date(2026, 0, 1, 11, 30)),
};
const problem = (message: string, reason = Problem_Reason.SITE_DOWN) => [{ message, reason }];
const sites: Site[] = [
  create(SiteSchema, { ...site, path: "sites/a" }),
  create(SiteSchema, { ...site, path: "sites/b", enabled: false }),
  create(SiteSchema, { ...site, path: "sites/f", state: Site_State.INITIALIZING, readTime: undefined }),
  create(SiteSchema, {
    ...site,
    path: "sites/c",
    state: Site_State.SUSPENDED,
    problems: problem("The site does not answer."),
    retryTime: timestampFromDate(new Date(2026, 0, 1, 14, 30)),
  }),
  create(SiteSchema, {
    ...site,
    path: "sites/d",
    state: Site_State.FAILED,
    problems: problem("The site changed, and this version of Grooverr cannot read it."),
  }),
  create(SiteSchema, {
    ...site,
    path: "sites/e",
    displayName: "Tide Box",
    provides: [Site_Provides.RELEASES],
    state: Site_State.SUSPENDED,
    problems: problem("The site refuses programs.", Problem_Reason.SITE_BLOCKED),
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
        canTest
        isTesting={index === 3}
        works={index === 0}
      />
    ))}
  </div>
);
