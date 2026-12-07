/** The last PC Checkup report (Step 7), kept locally so Home and the Health Score can use it. */
import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import type { CheckupReport } from "../backend/generated/CheckupReport";

interface CheckupState {
  last: CheckupReport | null;
  setLast: (r: CheckupReport | null) => void;
}

export const useCheckup = create<CheckupState>()(
  persist(
    (set) => ({
      last: null,
      setLast: (last) => set({ last }),
    }),
    { name: "otx-checkup", storage: createJSONStorage(() => localStorage), version: 1 },
  ),
);
