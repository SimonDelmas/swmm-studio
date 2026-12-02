import { useEffect, useState } from "react";
import { errorText } from "../../api";
import { tryEdit } from "../../actions/edit";
import type { Field, ObjectInfo, ObjRef } from "../../types";
import { ValueInput } from "./ValueInput";

const tagField = (value: string): Field => ({
  type: "text",
  name: "Tag",
  value,
  key: "tag",
  unit: "",
  default: "",
  required: false,
  present: true,
});

/** Description of an object: committed when leaving the box, Escape restores it. */
function DescriptionInput({ info }: { info: ObjectInfo }) {
  const [text, setText] = useState(info.description);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setText(info.description);
    setError(null);
  }, [info.description, info.object.kind, info.object.index]);
  const commit = () => {
    if (text.trimEnd() === info.description) return setError(null);
    tryEdit({ op: "set_description", object: info.object, text }).then(
      () => setError(null),
      (e) => setError(errorText(e)),
    );
  };
  return (
    <>
      <textarea
        className="description"
        rows={Math.min(6, Math.max(2, text.split("\n").length))}
        value={text}
        placeholder="No description"
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter" && e.ctrlKey) (e.target as HTMLTextAreaElement).blur();
          if (e.key === "Escape") {
            setText(info.description);
            setError(null);
          }
        }}
      />
      {error && <div className="field-error">{error}</div>}
    </>
  );
}

/** Description and tag of one object, as in the EPA SWMM GUI. */
export function TagDescription({ info }: { info: ObjectInfo }) {
  return (
    <table className="kv edit">
      <tbody>
        <tr>
          <td title="Comment lines above the object in the .inp file">Description</td>
          <td colSpan={2}>
            <DescriptionInput info={info} />
          </td>
        </tr>
        <tr>
          <td title="[TAGS]: one word to classify the object">Tag</td>
          <td colSpan={2}>
            <ValueInput field={tagField(info.tag)} onCommit={(v) => tryEdit({ op: "set_tag", objects: [info.object], value: v })} />
          </td>
        </tr>
      </tbody>
    </table>
  );
}

/** Sets (or clears) the tag of every selected object. */
export function BulkTag({ selection }: { selection: ObjRef[] }) {
  const [value, setValue] = useState("");
  const [error, setError] = useState<string | null>(null);
  const apply = (v: string) =>
    tryEdit({ op: "set_tag", objects: selection, value: v }).then(
      () => setError(null),
      (e) => setError(errorText(e)),
    );
  return (
    <div className="bulk">
      <h4>Tag</h4>
      <div className="row">
        <input
          className="value"
          value={value}
          placeholder="Tag"
          spellCheck={false}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && value.trim() && apply(value)}
        />
        <button disabled={!value.trim()} onClick={() => apply(value)} title="Give this tag to every selected object">
          Set
        </button>
        <button onClick={() => apply("")} title="Remove the tag of every selected object">
          Clear
        </button>
      </div>
      {error && <div className="field-error">{error}</div>}
    </div>
  );
}
