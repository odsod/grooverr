import { clone, type DescMessage, type MessageShape } from "@bufbuild/protobuf";

/** A copy of a message with other values. With `{ ...message }`, a field that is not set would be `undefined`, and not `""` or 0. */
export function change<Desc extends DescMessage>(
  schema: Desc,
  message: MessageShape<Desc>,
  values: Partial<MessageShape<Desc>>,
): MessageShape<Desc> {
  return Object.assign(clone(schema, message), values);
}
