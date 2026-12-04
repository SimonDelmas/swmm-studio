// Values of the input attributes the map labels show.

import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import { notify } from "../store";
import type { LabelFields, StyledKind } from "../uiTypes";

/** Attribute values by `kind:attribute`. */
export type LabelValues = Record<string, Float32Array>;

const NONE: LabelValues = {};

/** The `kind:attribute` keys the labels need (names come from the store's IDs). */
export function labelAttributes(fields: LabelFields): string[] {
  const keys = new Set<string>();
  for (const kind of Object.keys(fields) as StyledKind[]) {
    for (const f of fields[kind].flat()) if (f !== "name") keys.add(`${kind}:${f}`);
  }
  return [...keys].sort();
}

/**
 * Loads the attributes the labels show (none while `fields` is null), again when the model
 * changes (`modelKey`, which changes with every edit). Values of an earlier model are not returned.
 */
export function useLabelValues(fields: LabelFields | null, modelKey: string | null): LabelValues {
  const wanted = fields ? labelAttributes(fields) : [];
  const key = wanted.join("|");
  const [loaded, setLoaded] = useState<{ modelKey: string | null; values: LabelValues }>({ modelKey: null, values: NONE });
  const current = loaded.modelKey === modelKey ? loaded.values : NONE;

  useEffect(() => {
    const missing = wanted.filter((k) => !current[k]);
    if (!modelKey || missing.length === 0) return;
    let live = true;
    Promise.all(missing.map((k) => api.attribute(k.slice(0, k.indexOf(":")) as StyledKind, k.slice(k.indexOf(":") + 1))))
      .then((arrays) => {
        if (!live) return;
        setLoaded((prev) => {
          const values = { ...(prev.modelKey === modelKey ? prev.values : NONE) };
          missing.forEach((k, i) => (values[k] = arrays[i]));
          return { modelKey, values };
        });
      })
      .catch((e) => live && notify(errorText(e), true));
    return () => {
      live = false;
    };
  }, [key, modelKey]);

  return current;
}
