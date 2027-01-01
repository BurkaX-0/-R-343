// Giriş ekranındaki örnek projeler: yalnız varsayılandan farklı alanlar.
import { MOTOR, PROP } from "./drive";
import { Vehicle } from "./project";

const bat = (series: string, cellAh: string) => ({ chemistry: "lipo", series, parallel: "1", cellAh, cRate: "45", rCell: "", temp: "25" });
const row = (y: string, chord: string, offset: string, twist: string, airfoil: string) => ({ y, chord, offset, dihedral: "3", twist, airfoil });

export const EXAMPLES: { name: "exTrainer" | "exQuad" | "exVtol"; vehicle: Vehicle; doc: Record<string, unknown> }[] = [
  {
    name: "exTrainer",
    vehicle: "fixed",
    doc: {
      "airfoil.source": "lib",
      "airfoil.libId": "clarky",
      "airfoil.reText": "250000",
      "wing.rows": [row("0", "0.28", "0", "0", "clarky"), row("0.9", "0.28", "0", "-1", "clarky")],
      "wing.method": "llt",
      "wing.speed": 14,
      "plane.massText": "2.0",
      "plane.speed": "14",
      "plane.xRefText": "0.112",
      "plane.ht": { on: true, span: "0.62", root: "0.18", tip: "0.15", sweep: "0.02", x: "0.90", z: "0.03", incidence: "-1", dihedral: "0", airfoil: "0009" },
      "plane.vt": { on: true, span: "0.24", root: "0.20", tip: "0.12", sweep: "0.08", x: "0.88", z: "0.03", incidence: "0", dihedral: "0", airfoil: "0009" },
      "plane.viscous": true,
      "fwd.prop": { ...PROP.fwd, diameter: "11", pitch: "7" },
      "fwd.motor": { ...MOTOR.fwd, kv: "850", rm: "60", iMax: "40", mass: "120" },
      bat: bat("3", "4"),
    },
  },
  {
    name: "exQuad",
    vehicle: "multirotor",
    doc: {
      "copter.mass": "1.5",
      "lift.prop": { ...PROP.lift, diameter: "10", pitch: "4.7" },
      "lift.motor": { ...MOTOR.lift, kv: "920", rm: "115", i0: "0.5", iMax: "20", mass: "56" },
      "lift.esc": { a: "30", r: "" },
      bat: bat("3", "5"),
    },
  },
  {
    name: "exVtol",
    vehicle: "vtol",
    doc: {
      "wing.rows": [row("0", "0.30", "0", "0", "clarky"), row("1.0", "0.20", "0.025", "-2", "clarky")],
      "plane.massText": "3.5",
      "plane.xRefText": "0.11",
      "plane.speed": "17",
      "lift.prop": { ...PROP.lift, diameter: "11", pitch: "4.7" },
      "lift.motor": { ...MOTOR.lift, kv: "880", rm: "40", i0: "0.9", iMax: "50", mass: "150" },
      "lift.esc": { a: "60", r: "" },
      "fwd.prop": { ...PROP.fwd, diameter: "11", pitch: "7" },
      "fwd.motor": { ...MOTOR.fwd, kv: "800", rm: "50", iMax: "45", mass: "140" },
      "fwd.esc": { a: "50", r: "" },
      bat: bat("4", "10"),
    },
  },
];
