/** Such as `1 song` or `1,234 songs`. */
export function counted(count: number, name: string, plural = `${name}s`): string {
  return `${count.toLocaleString("en")} ${count === 1 ? name : plural}`;
}
