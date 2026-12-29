import { Few } from "@/components/few";
import { ListBox } from "@/components/page";

export default (
  <ListBox>
    <Few name="More than show" total={1234} onAll={() => {}}>
      <p className="border-b p-3">The first ones</p>
    </Few>
    <Few
      name="With a choice"
      note="on Step Harbor"
      tools={<button type="button">This week</button>}
      total={12}
      onAll={() => {}}
    >
      <p className="border-b p-3">The first ones</p>
    </Few>
    <Few name="All of them" total={2} onAll={() => {}}>
      <p className="border-b p-3">Both</p>
    </Few>
  </ListBox>
);
