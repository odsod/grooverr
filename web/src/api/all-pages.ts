/** The most results that Grooverr gives in one answer. */
export const LARGEST_PAGE = 1000;

/** All results of a list, page after page. For lists that a page needs whole, such as the packs of a library. */
export async function allPages<Result>(
  read: (pageToken: string) => Promise<{ results: Result[]; nextPageToken: string }>,
): Promise<Result[]> {
  const results: Result[] = [];
  let pageToken = "";
  do {
    const page = await read(pageToken);
    results.push(...page.results);
    pageToken = page.nextPageToken;
  } while (pageToken !== "");
  return results;
}
