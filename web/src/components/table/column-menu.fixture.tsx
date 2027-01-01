import { ColumnMenu } from "@/components/table/column-menu";

const line = { isShown: true, isSorted: false, isWithoutRoom: false };
const columns = [
  { ...line, id: "plays", name: "Plays this week", isSorted: true },
  { ...line, id: "songs", name: "Songs" },
  { ...line, id: "year", name: "Year", isWithoutRoom: true },
  { ...line, id: "popularity", name: "Popularity", isShown: false },
];

export default <ColumnMenu columns={columns} onShow={() => {}} onMove={() => {}} onSetBack={() => {}} />;
