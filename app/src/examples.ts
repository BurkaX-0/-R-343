// Giriş ekranındaki örnekler, depodaki examples/ klasörünün dosyalarıdır.
import trainer from "../../examples/trainer-2kg.gr343?raw";
import quad from "../../examples/quad-1.5kg-hover.gr343?raw";
import vtol from "../../examples/vtol-3.5kg-transition.gr343?raw";
import { Vehicle } from "./project";

const load = (name: "exTrainer" | "exQuad" | "exVtol", text: string) => {
  const d = JSON.parse(text) as { vehicle: Vehicle; fields: Record<string, unknown> };
  return { name, vehicle: d.vehicle, doc: d.fields };
};
export const EXAMPLES = [load("exTrainer", trainer), load("exQuad", quad), load("exVtol", vtol)];
