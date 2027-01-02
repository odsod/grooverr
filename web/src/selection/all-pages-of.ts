type Paged<Page> = {
  fetchNextPage: () => Promise<{ data: { pages: Page[] } | undefined; hasNextPage: boolean; isError: boolean }>;
};

/** Loads the pages of a list that are not there yet, and gives all. Nothing if one fails, and the list then says why. */
export async function allPagesOf<Page>(list: Paged<Page>): Promise<Page[] | undefined> {
  const { data, hasNextPage, isError } = await list.fetchNextPage();
  if (isError) return undefined;
  return hasNextPage ? allPagesOf(list) : data?.pages;
}
