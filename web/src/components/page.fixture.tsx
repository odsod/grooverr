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
      <Page title="Library">
        <Loading />
      </Page>
    </div>
  </>
);
