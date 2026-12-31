import { isFieldSet } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { siteOf, sizeText } from "@/discover/format";
import { useReleases, useSiteNames } from "@/discover/use-catalogue";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import { PublicationService } from "@/gen/api/grooverr/v1/publication_service_pb";
import { type Release, ReleaseSchema } from "@/gen/api/grooverr/v1/release_pb";
import { useCanChange } from "@/playlists/use-can-change";

/** Which copy of the pack the library has. Nobody guesses it: a download sets it, or a person (ADR-0037). */
export function PackRelease({ publication }: { publication: Publication }) {
  const [isOpen, setIsOpen] = useState(false);
  const nameOf = useSiteNames();
  const canLink = useCanChange()("");
  const known = useReleases(publication.releases, isOpen);
  const link = useLink(publication.path);
  const text =
    publication.packRelease === ""
      ? "Nobody knows where this copy is from"
      : `From ${nameOf(siteOf(publication.packRelease))}`;
  if (!canLink) return <p className="text-muted-foreground">{text}</p>;
  return (
    <div className="grid justify-items-start gap-2">
      <DropdownMenu open={isOpen} onOpenChange={setIsOpen}>
        <DropdownMenuTrigger asChild>
          <Button
            variant="outline"
            disabled={link.isPending}
            title="Say which site this copy is from. No file changes."
          >
            {text}
            <ChevronDownIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start">
          <DropdownMenuRadioGroup value={publication.packRelease} onValueChange={(release) => link.mutate(release)}>
            {publication.releases.map((release, index) => (
              <DropdownMenuRadioItem key={release} value={release}>
                {nameOf(siteOf(release))}
                <span className="ml-auto pl-4 text-muted-foreground tabular-nums">{sizeOf(known[index]?.data)}</span>
              </DropdownMenuRadioItem>
            ))}
            <DropdownMenuRadioItem value="">Not known</DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
      {link.error && <ErrorNotice error={link.error} />}
    </div>
  );
}

/** What makes one copy different from another, as far as the site says it. */
function sizeOf(release: Release | undefined): string {
  if (release === undefined) return "…";
  const { songCount, sizeBytes } = ReleaseSchema.field;
  const known = [
    isFieldSet(release, songCount) && counted(release.songCount, "song"),
    isFieldSet(release, sizeBytes) && sizeText(release.sizeBytes),
  ];
  return known.filter(Boolean).join(" · ");
}

function useLink(path: string) {
  const transport = useTransport();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (release: string) =>
      createClient(PublicationService, transport).linkPublication(release === "" ? { path } : { path, release }),
    onSuccess: () => queryClient.invalidateQueries(),
  });
}
