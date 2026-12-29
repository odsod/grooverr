import { ListBox, Loading, Page } from "@/components/page";

export default (
  <>
    <div className="flex h-64 self-stretch">
      <Page title="Library" note="3 packs" details={<p>What is open</p>}>
        <ListBox>
          <p className="p-3">A list</p>
        </ListBox>
      </Page>
    </div>
    <div className="flex h-40 self-stretch">
      <Page
        from={<a href="/">Picks</a>}
        title="A playlist with a name that is too long for the small screen of a phone"
      >
        <Loading />
      </Page>
    </div>
  </>
);
