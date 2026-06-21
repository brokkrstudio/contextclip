import {
  Link2,
  Code2,
  TerminalSquare,
  Mail,
  AtSign,
  User,
  MapPin,
  Phone,
  Hash,
  Palette,
  Image as ImageIcon,
  File,
  Folder,
  Table2,
  ShieldAlert,
  Type,
  HelpCircle,
  Pin,
  Clock,
  LayoutGrid,
  StickyNote,
  Tag,
  Star,
  Bookmark,
  Braces,
  KeyRound,
  Globe,
  Database,
  type LucideIcon,
} from "lucide-react";
import type { Category, CustomCategory } from "@/types";

export interface CategoryMeta {
  key: string;
  label: string;
  icon: LucideIcon;
  color: string; // tailwind text-color class for the icon
  description: string;
}

/** Built-in sidebar order, including synthetic views. Snippets sits above Pinned. */
export const SIDEBAR_ITEMS: CategoryMeta[] = [
  { key: "all", label: "All", icon: LayoutGrid, color: "text-zinc-500", description: "Everything you've copied" },
  { key: "snippets", label: "Snippets", icon: StickyNote, color: "text-amber-500", description: "Your saved, reusable snippets" },
  { key: "pinned", label: "Pinned", icon: Pin, color: "text-zinc-500", description: "Items you've pinned" },
  { key: "recent", label: "Recent", icon: Clock, color: "text-zinc-500", description: "Most recent first" },
  { key: "link", label: "Links", icon: Link2, color: "text-blue-500", description: "Web links and URLs" },
  { key: "code", label: "Code", icon: Code2, color: "text-violet-500", description: "Code and structured snippets" },
  { key: "command", label: "Commands", icon: TerminalSquare, color: "text-emerald-500", description: "Shell, PowerShell and CMD commands" },
  { key: "email", label: "Emails", icon: Mail, color: "text-sky-500", description: "Email addresses" },
  { key: "username", label: "Usernames", icon: AtSign, color: "text-teal-500", description: "Usernames and login handles" },
  { key: "person", label: "People", icon: User, color: "text-amber-500", description: "People's names" },
  { key: "phone", label: "Phone numbers", icon: Phone, color: "text-green-500", description: "Phone numbers" },
  { key: "address", label: "Addresses", icon: MapPin, color: "text-rose-500", description: "Postal addresses" },
  { key: "color", label: "Colors", icon: Palette, color: "text-pink-500", description: "Hex, RGB and HSL colors" },
  { key: "number_id", label: "Numbers & IDs", icon: Hash, color: "text-orange-500", description: "Numbers, IDs and references" },
  { key: "image", label: "Images", icon: ImageIcon, color: "text-fuchsia-500", description: "Copied images" },
  { key: "file", label: "Files", icon: File, color: "text-cyan-500", description: "File paths" },
  { key: "table", label: "Tables", icon: Table2, color: "text-indigo-500", description: "Tabular data" },
  { key: "credential_sensitive", label: "Sensitive", icon: ShieldAlert, color: "text-red-500", description: "Passwords, keys and secrets" },
  { key: "plain_text", label: "Text", icon: Type, color: "text-zinc-500", description: "Plain text" },
  { key: "unknown", label: "Uncategorized", icon: HelpCircle, color: "text-zinc-400", description: "Uncategorized" },
];

const CATEGORY_META: Record<Category, CategoryMeta> = {
  link: { key: "link", label: "Link", icon: Link2, color: "text-blue-500", description: "Web link or URL" },
  code: { key: "code", label: "Code", icon: Code2, color: "text-violet-500", description: "Code or structured snippet" },
  command: { key: "command", label: "Command", icon: TerminalSquare, color: "text-emerald-500", description: "Shell / PowerShell / CMD command" },
  email: { key: "email", label: "Email", icon: Mail, color: "text-sky-500", description: "Email address" },
  username: { key: "username", label: "Username", icon: AtSign, color: "text-teal-500", description: "Username or login handle" },
  person: { key: "person", label: "Person", icon: User, color: "text-amber-500", description: "A person's name" },
  address: { key: "address", label: "Address", icon: MapPin, color: "text-rose-500", description: "Postal address" },
  phone: { key: "phone", label: "Phone", icon: Phone, color: "text-green-500", description: "Phone number" },
  color: { key: "color", label: "Color", icon: Palette, color: "text-pink-500", description: "Hex / RGB / HSL color" },
  number_id: { key: "number_id", label: "Number / ID", icon: Hash, color: "text-orange-500", description: "Number, ID or reference" },
  image: { key: "image", label: "Image", icon: ImageIcon, color: "text-fuchsia-500", description: "Copied image" },
  file: { key: "file", label: "File", icon: File, color: "text-cyan-500", description: "File path" },
  table: { key: "table", label: "Table", icon: Table2, color: "text-indigo-500", description: "Tabular data" },
  credential_sensitive: { key: "credential_sensitive", label: "Sensitive", icon: ShieldAlert, color: "text-red-500", description: "Password, key or secret" },
  plain_text: { key: "plain_text", label: "Text", icon: Type, color: "text-zinc-500", description: "Plain text" },
  unknown: { key: "unknown", label: "Uncategorized", icon: HelpCircle, color: "text-zinc-400", description: "Uncategorized" },
};

/** Curated icon set users can pick for custom categories. */
export const CUSTOM_ICONS: Record<string, LucideIcon> = {
  Tag,
  TerminalSquare,
  Code2,
  Link2,
  Mail,
  Hash,
  File,
  Folder,
  Star,
  Bookmark,
  Braces,
  KeyRound,
  Globe,
  Database,
};

export function iconByName(name: string): LucideIcon {
  return CUSTOM_ICONS[name] ?? Tag;
}

/** Resolve any category key (built-in or `custom:<id>`) to display metadata. */
export function resolveCategory(
  category: string,
  custom: CustomCategory[] = [],
): { label: string; icon: LucideIcon; color: string; description: string } {
  if (category.startsWith("custom:")) {
    const id = category.slice("custom:".length);
    const c = custom.find((x) => x.id === id);
    if (c)
      return {
        label: c.name,
        icon: iconByName(c.icon),
        color: "text-zinc-500",
        description: "Custom category",
      };
    return { label: "Custom", icon: Tag, color: "text-zinc-500", description: "Custom category" };
  }
  const m = CATEGORY_META[category as Category] ?? CATEGORY_META.unknown;
  return { label: m.label, icon: m.icon, color: m.color, description: m.description };
}

export function categoryMeta(category: Category): CategoryMeta {
  return CATEGORY_META[category] ?? CATEGORY_META.unknown;
}
