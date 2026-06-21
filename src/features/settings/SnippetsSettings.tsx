import { useEffect, useState } from "react";
import { Plus, Trash2, Copy, Pencil, Eye, EyeOff, X, Check } from "lucide-react";
import { api } from "@/lib/api";
import type { Snippet } from "@/types";
import { Section } from "./SettingRow";
import { ShortcutRecorder } from "./ShortcutRecorder";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Label, Textarea, Kbd } from "@/components/ui/misc";
import { toast } from "@/components/ui/toast";
import { maskDots } from "@/lib/utils";

const EMPTY = { label: "", content: "", shortcut: "", sensitive: false };

export function SnippetsSettings() {
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [form, setForm] = useState({ ...EMPTY });
  const [editingId, setEditingId] = useState<string | null>(null);
  const [revealed, setRevealed] = useState<Set<string>>(new Set());

  const load = () => void api.listSnippets().then(setSnippets);
  useEffect(load, []);

  const reset = () => {
    setForm({ ...EMPTY });
    setEditingId(null);
  };

  const save = async () => {
    try {
      const shortcut = form.shortcut.trim() || null;
      if (editingId) {
        await api.updateSnippet(
          editingId,
          form.label,
          form.content,
          shortcut,
          form.sensitive,
        );
        toast.success("Snippet updated");
      } else {
        await api.addSnippet(form.label, form.content, shortcut, form.sensitive);
        toast.success("Snippet added");
      }
      reset();
      load();
    } catch (e) {
      toast.error(String(e));
    }
  };

  const edit = (s: Snippet) => {
    setEditingId(s.id);
    setForm({
      label: s.label,
      content: s.content,
      shortcut: s.shortcut ?? "",
      sensitive: s.is_sensitive,
    });
  };

  const remove = async (id: string) => {
    await api.deleteSnippet(id);
    if (editingId === id) reset();
    load();
  };

  const copy = async (id: string) => {
    await api.copySnippet(id);
    toast.success("Copied to clipboard");
  };

  const toggleReveal = (id: string) =>
    setRevealed((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <Section
      title="Snippets"
      description="Reusable text — emails, addresses, phone numbers, passwords — with an optional global shortcut to paste them anywhere. Snippets are never auto-deleted and aren't affected by Clear history."
    >
      <div className="space-y-4 p-4">
        {/* Editor */}
        <div className="space-y-3 rounded-md border border-border p-3">
          <div className="grid grid-cols-[1fr_auto] items-end gap-2">
            <div className="space-y-1.5">
              <Label>Label</Label>
              <Input
                value={form.label}
                placeholder="e.g. Work email"
                onChange={(e) => setForm({ ...form, label: e.target.value })}
              />
            </div>
            <label className="flex items-center gap-2 pb-2 text-sm">
              <Switch
                checked={form.sensitive}
                onCheckedChange={(v) => setForm({ ...form, sensitive: v })}
              />
              Sensitive
            </label>
          </div>
          <div className="space-y-1.5">
            <Label>Content</Label>
            <Textarea
              value={form.content}
              placeholder="The text to paste…"
              className="min-h-[60px]"
              onChange={(e) => setForm({ ...form, content: e.target.value })}
            />
          </div>
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Label>Shortcut</Label>
              <ShortcutRecorder
                value={form.shortcut || "—"}
                onChange={(accel) => setForm({ ...form, shortcut: accel })}
              />
              {form.shortcut && (
                <Button
                  variant="ghost"
                  size="icon-sm"
                  title="Clear shortcut"
                  onClick={() => setForm({ ...form, shortcut: "" })}
                >
                  <X />
                </Button>
              )}
            </div>
            <div className="flex gap-1.5">
              {editingId && (
                <Button variant="outline" size="sm" onClick={reset}>
                  Cancel
                </Button>
              )}
              <Button size="sm" onClick={() => void save()}>
                {editingId ? (
                  <>
                    <Check /> Save
                  </>
                ) : (
                  <>
                    <Plus /> Add snippet
                  </>
                )}
              </Button>
            </div>
          </div>
        </div>

        {/* List */}
        {snippets.length === 0 ? (
          <p className="text-xs text-muted-foreground">No snippets yet.</p>
        ) : (
          <div className="divide-y divide-border rounded-md border border-border">
            {snippets.map((s) => {
              const show = !s.is_sensitive || revealed.has(s.id);
              return (
                <div
                  key={s.id}
                  draggable
                  onDragStart={(e) => {
                    e.dataTransfer.setData("text/plain", s.content);
                    e.dataTransfer.effectAllowed = "copy";
                  }}
                  className="flex cursor-grab items-center gap-3 px-3 py-2 active:cursor-grabbing"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <p className="truncate text-sm font-medium">{s.label}</p>
                      {s.shortcut && <Kbd>{s.shortcut.replace(/\+/g, " + ")}</Kbd>}
                    </div>
                    <p className="truncate font-mono text-xs text-muted-foreground">
                      {show ? s.content : maskDots(s.content.length)}
                    </p>
                  </div>
                  {s.is_sensitive && (
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      title={show ? "Hide" : "Reveal"}
                      onClick={() => toggleReveal(s.id)}
                    >
                      {show ? <EyeOff /> : <Eye />}
                    </Button>
                  )}
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title="Copy"
                    onClick={() => void copy(s.id)}
                  >
                    <Copy />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title="Edit"
                    onClick={() => edit(s)}
                  >
                    <Pencil />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title="Delete"
                    onClick={() => void remove(s.id)}
                  >
                    <Trash2 />
                  </Button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </Section>
  );
}
