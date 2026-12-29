import { Segments } from "@/components/segments";

const options = [
  { value: "week", name: "This week" },
  { value: "all", name: "All time" },
];

export default <Segments label="Popular" options={options} value="week" onChange={() => {}} />;
