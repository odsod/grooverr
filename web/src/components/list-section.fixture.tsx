import { ListSection, TableSection } from "@/components/list-section";

export default (
  <div className="max-w-md rounded-lg border bg-card">
    <ListSection name="">
      <li className="px-3 py-2">A row before the first heading</li>
    </ListSection>
    <ListSection name="Calm end" note="1 of 2 passed">
      <li className="px-3 py-2">A row below a heading</li>
    </ListSection>
    <table className="block">
      <TableSection name="In a table">
        <tr className="block">
          <td className="px-3 py-2">A row of a table</td>
        </tr>
      </TableSection>
    </table>
  </div>
);
