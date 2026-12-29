import { Fold } from "@/components/fold";
import { ListBox } from "@/components/page";

export default (
  <ListBox>
    <Fold name="An open part" note="1 pack" isOpen onToggle={() => {}}>
      <li className="border-b p-3">A row</li>
    </Fold>
    <Fold name="A closed part" note="2 packs" isOpen={false} onToggle={() => {}}>
      <li className="border-b p-3">A row that does not show</li>
    </Fold>
  </ListBox>
);
