import { Segments } from "@/components/segments";

const options = [
  { value: "popular", name: "Popularity" },
  { value: "week", name: "This week" },
];

export default <Segments label="Popular" options={options} value="popular" onChange={() => {}} />;
