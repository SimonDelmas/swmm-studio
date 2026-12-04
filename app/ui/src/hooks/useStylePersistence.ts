import { useEffect } from "react";
import { updateProjectUi } from "../actions/project";
import { getState, useStore } from "../store";
import { defaultLabelFields, defaultStyle, type StyledKind } from "../uiTypes";

const STYLED: StyledKind[] = ["node", "link", "subcatchment"];
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Saves the map styles and labels in the project, a moment after they change. */
export function useStylePersistence() {
  const styles = useStore((s) => s.styles);
  const labels = useStore((s) => s.labels);
  const labelFields = useStore((s) => s.labelFields);
  useEffect(() => {
    const m = getState().model;
    // A project that never had styles is not given the default ones just for being opened.
    const untouched =
      m?.project.ui.styles === undefined &&
      !labels &&
      same(labelFields, defaultLabelFields()) &&
      STYLED.every((k) => same(styles[k], defaultStyle(k)));
    if (!m || untouched) return;
    const t = setTimeout(() => updateProjectUi({ styles, labels, labelFields }, m.path), 1000);
    return () => clearTimeout(t);
  }, [styles, labels, labelFields]);
}
