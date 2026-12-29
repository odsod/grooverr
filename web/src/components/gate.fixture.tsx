import { Field } from "@/components/field";
import { Gate } from "@/components/gate";
import { Button } from "@/components/ui/button";

export default (
  <div className="self-stretch">
    <Gate title="Log in">
      <Field label="Name" />
      <Field label="Password" type="password" />
      <Button>Log in</Button>
    </Gate>
  </div>
);
