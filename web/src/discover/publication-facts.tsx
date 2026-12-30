import { Link } from "@tanstack/react-router";
import { Fragment } from "react";

import { dayText } from "@/discover/format";
import { PopularityLines } from "@/discover/popularity";
import { useEventNames, useStepArtist } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";

const LINK =
  "text-primary outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring rounded-sm wrap-anywhere";

/** What the sites know about a pack. What none of them says has no place here. */
export function PublicationFacts({ publication }: { publication: Publication }) {
  const { publishTime, event, stepArtists, tags, rankingEntries } = publication;
  const nameOf = useEventNames();
  return (
    <dl className="grid grid-cols-[auto_1fr] items-baseline gap-x-4 gap-y-1">
      {event !== "" && (
        <Fact name="Event">
          <Link to="/discover" search={{ view: "events", event }} className={LINK}>
            {nameOf(event)}
          </Link>
        </Fact>
      )}
      {stepArtists.length > 0 && (
        <Fact name="Steps by">
          <StepArtistLinks paths={stepArtists} />
        </Fact>
      )}
      {publishTime && <Fact name="Published">{dayText(publishTime)}</Fact>}
      {tags.length > 0 && (
        <Fact name="Tags">
          <Tags tags={tags} />
        </Fact>
      )}
      <PopularityLines entries={rankingEntries} />
    </dl>
  );
}

function Fact({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <div className="contents">
      <dt className="text-muted-foreground">{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}

export function StepArtistLinks({ paths }: { paths: string[] }) {
  return paths.map((path, index) => (
    <Fragment key={path}>
      {index > 0 && ", "}
      <StepArtistLink path={path} />
    </Fragment>
  ));
}

function StepArtistLink({ path }: { path: string }) {
  const { data } = useStepArtist(path);
  return (
    <Link to="/discover" search={{ view: "artists", artist: path }} className={LINK}>
      {data?.displayName ?? path.replace("step-artists/", "")}
    </Link>
  );
}

/** The words that sites use for a pack, as small quiet marks. */
export function Tags({ tags }: { tags: string[] }) {
  return tags.map((tag) => (
    <span key={tag} className="mr-1 inline-block shrink-0 rounded-sm bg-muted px-1 text-xs text-muted-foreground">
      {tag}
    </span>
  ));
}
