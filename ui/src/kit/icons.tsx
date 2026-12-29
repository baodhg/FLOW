import type { ReactNode } from "react";
import { fileTypeOf, shapes } from "./fileTypes";

function Icon({ children, size, status }: { children: ReactNode; size?: number; status?: string | null }) {
  return (
    <svg className="fl-icon" viewBox="0 0 20 20" style={size === undefined ? undefined : { width: size, height: size }} data-status={status ?? undefined} aria-hidden="true">
      {children}
    </svg>
  );
}

export const SidebarIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M7.5 3.5v13" />
  </Icon>
);

export const SwapIcon = () => (
  <Icon>
    <path d="M4 7h12l-3-3M16 13H4l3 3" />
  </Icon>
);

export const AskIcon = () => (
  <Icon>
    <path d="M5.5 3.5h9a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9l-4 3v-3a2 2 0 0 1-1.5-2v-6a2 2 0 0 1 2-2z" />
  </Icon>
);

export const SearchIcon = () => (
  <Icon>
    <circle cx="9" cy="9" r="5" />
    <path d="M13 13l3.5 3.5" />
  </Icon>
);

export const MachineIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <rect x="5" y="5" width="10" height="10" rx="2" />
    <path d="M8 2.5V5M12 2.5V5M8 15v2.5M12 15v2.5M2.5 8H5M2.5 12H5M15 8h2.5M15 12h2.5" />
  </Icon>
);

export const SendIcon = () => (
  <Icon>
    <path d="M10 16V4.5M5 9.2l5-4.9 5 4.9" />
  </Icon>
);

export const RefreshIcon = () => (
  <Icon>
    <path d="M16 10a6 6 0 1 1-1.8-4.3L16.5 8M16.5 4v4h-4" />
  </Icon>
);

export const OverviewIcon = () => (
  <Icon>
    <rect x="3" y="3" width="6" height="6" rx="1.5" />
    <rect x="11" y="3" width="6" height="6" rx="1.5" />
    <rect x="3" y="11" width="6" height="6" rx="1.5" />
    <rect x="11" y="11" width="6" height="6" rx="1.5" />
  </Icon>
);

export const ThemeIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="6.5" />
    <path d="M10 3.5a6.5 6.5 0 0 1 0 13z" fill="currentColor" />
  </Icon>
);

export const ClockIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="6.5" />
    <path d="M10 6.3V10l2.5 1.7" />
  </Icon>
);

export const CopyIcon = () => (
  <Icon>
    <rect x="7" y="7" width="9.5" height="9.5" rx="2.5" />
    <path d="M13 4.6A2 2 0 0 0 11.2 3.5H5.5a2 2 0 0 0-2 2v5.7A2 2 0 0 0 4.6 13" />
  </Icon>
);

export const CheckIcon = () => (
  <Icon>
    <path d="M4.5 10.6l3.7 3.7 7.3-8" />
  </Icon>
);

export const ChevronDownIcon = () => (
  <Icon>
    <path d="M5 7.8l5 5 5-5" />
  </Icon>
);

export const FoldUpIcon = () => (
  <Icon>
    <path d="M6 7.4l4-4 4 4M10 3.8v8M4 16h12" />
  </Icon>
);

export const FoldDownIcon = () => (
  <Icon>
    <path d="M6 12.6l4 4 4-4M10 16.2v-8M4 4h12" />
  </Icon>
);

export const FoldAllIcon = () => (
  <Icon>
    <path d="M6.6 6.2L10 2.8l3.4 3.4M6.6 13.8l3.4 3.4 3.4-3.4M4 10h12" />
  </Icon>
);

export const SparkIcon = () => (
  <Icon>
    <path d="M8.5 4.5l1.5 4 4 1.5-4 1.5-1.5 4-1.5-4-4-1.5 4-1.5zM15 2.8v3.4M13.3 4.5h3.4M15.5 14v2.8M14.1 15.4h2.8" />
  </Icon>
);

export const StopIcon = () => (
  <Icon>
    <rect x="5" y="5" width="10" height="10" rx="2.5" />
  </Icon>
);

export const FolderIcon = () => (
  <Icon>
    <path d="M2.5 6a2 2 0 0 1 2-2h3.2l1.8 2h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" />
  </Icon>
);

export const PullRequestIcon = () => (
  <Icon>
    <circle cx="5.4" cy="4.8" r="1.8" />
    <circle cx="5.4" cy="15.2" r="1.8" />
    <circle cx="14.6" cy="15.2" r="1.8" />
    <path d="M5.4 6.6v6.8M14.6 13.4V8.2c0-1.9-1-2.9-2.9-2.9H9.6M11.8 3.2L9.6 5.3l2.2 2.1" />
  </Icon>
);

export const PullDraftIcon = () => (
  <Icon>
    <circle cx="5.4" cy="4.8" r="1.8" />
    <circle cx="5.4" cy="15.2" r="1.8" />
    <circle cx="14.6" cy="15.2" r="1.8" />
    <path d="M5.4 6.6v6.8M14.6 9.6v.4M14.6 4.8v.4" />
  </Icon>
);

export const PullClosedIcon = () => (
  <Icon>
    <circle cx="5.4" cy="4.8" r="1.8" />
    <circle cx="5.4" cy="15.2" r="1.8" />
    <circle cx="14.6" cy="15.2" r="1.8" />
    <path d="M5.4 6.6v6.8M14.6 13.4V9.4M12.6 2.8l4 4M16.6 2.8l-4 4" />
  </Icon>
);

export const MergeIcon = () => (
  <Icon>
    <circle cx="5.4" cy="4.8" r="1.8" />
    <circle cx="5.4" cy="15.2" r="1.8" />
    <circle cx="14.6" cy="10.8" r="1.8" />
    <path d="M5.4 6.6v6.8M5.4 6.6c.4 2.8 3 4.2 7.4 4.2" />
  </Icon>
);

export const BranchIcon = () => (
  <Icon>
    <circle cx="6" cy="4.8" r="1.8" />
    <circle cx="6" cy="15.2" r="1.8" />
    <circle cx="14" cy="6.8" r="1.8" />
    <path d="M6 6.6v6.8M14 8.6c0 3.4-8 2.6-8 4.8" />
  </Icon>
);

export const SelectAllIcon = () => (
  <Icon>
    <rect x="3.5" y="3.5" width="13" height="13" rx="3.5" />
    <path d="M7 10.2l2.2 2.2 4-4.6" />
  </Icon>
);

export const SelectNoneIcon = () => (
  <Icon>
    <rect x="3.5" y="3.5" width="13" height="13" rx="3.5" />
  </Icon>
);

export const OnlyIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="6.5" />
    <circle cx="10" cy="10" r="2" fill="currentColor" stroke="none" />
  </Icon>
);

export const SettingsIcon = () => (
  <Icon>
    <path d="M8.53 4.70L8.71 2.51L11.29 2.51L11.47 4.70L12.71 5.21L14.39 3.79L16.21 5.61L14.79 7.29L15.30 8.53L17.49 8.71L17.49 11.29L15.30 11.47L14.79 12.71L16.21 14.39L14.39 16.21L12.71 14.79L11.47 15.30L11.29 17.49L8.71 17.49L8.53 15.30L7.29 14.79L5.61 16.21L3.79 14.39L5.21 12.71L4.70 11.47L2.51 11.29L2.51 8.71L4.70 8.53L5.21 7.29L3.79 5.61L5.61 3.79L7.29 5.21z" />
    <circle cx="10" cy="10" r="2.4" />
  </Icon>
);

export const LayoutIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M11 3.5v13M11 10h6.5" />
  </Icon>
);

export const KeyboardIcon = () => (
  <Icon>
    <rect x="2.5" y="5" width="15" height="10" rx="2.5" />
    <path d="M5.8 8.3h.01M8.6 8.3h.01M11.4 8.3h.01M14.2 8.3h.01M7 11.8h6" />
  </Icon>
);

export const LayersIcon = () => (
  <Icon>
    <path d="M10 3.5l6.5 3.3-6.5 3.3-6.5-3.3zM3.5 10.2l6.5 3.3 6.5-3.3M3.5 13.4l6.5 3.3 6.5-3.3" />
  </Icon>
);

export const RulesIcon = () => (
  <Icon>
    <path d="M5.5 3.5h9a1.5 1.5 0 0 1 1.5 1.5v11.5H6A2 2 0 0 1 4 14.5V5a1.5 1.5 0 0 1 1.5-1.5zM4 14.5a2 2 0 0 1 2-2h10M7.5 7h5" />
  </Icon>
);

export const ShareIcon = () => (
  <Icon>
    <circle cx="5" cy="10" r="2" />
    <circle cx="14.5" cy="5" r="2" />
    <circle cx="14.5" cy="15" r="2" />
    <path d="M6.8 9l5.9-3.1M6.8 11l5.9 3.1" />
  </Icon>
);

export const LockIcon = () => (
  <Icon>
    <rect x="4.5" y="9" width="11" height="7.5" rx="2.2" />
    <path d="M7 9V6.5a3 3 0 0 1 6 0V9" />
  </Icon>
);

export function FileIcon({ path = "", status }: { path?: string; status?: string | null }) {
  const type = fileTypeOf(path);
  const shape = type && shapes[type];
  if (!shape) return <Icon status={status}><path d="M6 3.5h5.5l4 4v7.5a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 15V5A1.5 1.5 0 0 1 6 3.5zM11.5 3.5v4h4" /></Icon>;
  return <svg className="fl-icon fl-file-type" viewBox={shape.box} data-status={status ?? undefined} aria-hidden="true"><path d={shape.path} /></svg>;
}

export const UndoIcon = () => (
  <Icon>
    <path d="M7.5 5L4 8.5 7.5 12M4 8.5h8a4 4 0 0 1 0 8H9" />
  </Icon>
);

export const MinusIcon = () => (
  <Icon>
    <path d="M5 10h10" />
  </Icon>
);

export const PlusIcon = () => (
  <Icon>
    <path d="M5 10h10M10 5v10" />
  </Icon>
);

export const SunIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="3.2" />
    <path d="M10 2.8v1.7M10 15.5v1.7M2.8 10h1.7M15.5 10h1.7M4.9 4.9l1.2 1.2M13.9 13.9l1.2 1.2M4.9 15.1l1.2-1.2M13.9 6.1l1.2-1.2" />
  </Icon>
);

export const MoonIcon = () => (
  <Icon>
    <path d="M16.2 11.8A6.7 6.7 0 0 1 8.2 3.8a6.7 6.7 0 1 0 8 8z" />
  </Icon>
);

export const MonitorIcon = () => (
  <Icon>
    <rect x="2.8" y="3.8" width="14.4" height="9.6" rx="2.2" />
    <path d="M7.2 16.5h5.6M10 13.4v3.1" />
  </Icon>
);

export const MotionIcon = () => (
  <Icon>
    <circle cx="12.6" cy="10" r="4" />
    <path d="M2.8 7.5h4M2.8 10h3M2.8 12.5h4" />
  </Icon>
);

export const StillIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="6.7" />
    <path d="M8.2 7.7v4.6M11.8 7.7v4.6" />
  </Icon>
);

export const TextSizeIcon = () => (
  <Icon>
    <path d="M2.8 15.5l4.4-11 4.4 11M4.3 11.8h5.8M12.7 15.5l2.5-6.2 2.5 6.2M13.5 13.5h3.4" />
  </Icon>
);

export const LanguageIcon = () => (
  <Icon>
    <circle cx="10" cy="10" r="7.2" />
    <path d="M2.8 10h14.4M10 2.8c2.1 2 3.1 4.4 3.1 7.2s-1 5.2-3.1 7.2c-2.1-2-3.1-4.4-3.1-7.2s1-5.2 3.1-7.2" />
  </Icon>
);

export const WrapIcon = () => (
  <Icon>
    <path d="M3 5h14M3 10h11a2.7 2.7 0 0 1 0 5.4h-3.5M12.3 13.4l-2 2 2 2M3 15.4h3.5" />
  </Icon>
);

export const ColumnLeftIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M10 3.5v13" />
    <path d="M5 7.5h2.5M5 10h2.5M5 12.5h2.5" />
  </Icon>
);

export const ColumnRightIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M10 3.5v13" />
    <path d="M12.5 7.5H15M12.5 10H15M12.5 12.5H15" />
  </Icon>
);

export const WidthIcon = () => (
  <Icon>
    <path d="M3 4.5v11M17 4.5v11M5.8 10h8.4M8 7.8L5.8 10 8 12.2M12 7.8l2.2 2.2-2.2 2.2" />
  </Icon>
);

export const LetterCaseIcon = () => (
  <Icon>
    <path d="M2.5 14.5l3.8-9 3.8 9M3.8 11.5h5" />
    <circle cx="14.3" cy="11.8" r="2.7" />
    <path d="M17 9v5.5" />
  </Icon>
);

export const WholeWordIcon = () => (
  <Icon>
    <path d="M3 13v3h14v-3" />
    <circle cx="6.8" cy="9.2" r="2.3" />
    <path d="M9.1 6.8v4.8M11.5 4.5v7.1" />
    <circle cx="13.8" cy="9.2" r="2.3" />
  </Icon>
);

export const RegexIcon = () => (
  <Icon>
    <path d="M12.3 3.8v7M9.3 5.5l6 3.6M15.3 5.5l-6 3.6" />
    <circle cx="5.5" cy="14.5" r="1.3" fill="currentColor" stroke="none" />
  </Icon>
);

export const GaugeIcon = () => (
  <Icon>
    <path d="M4.3 15.2a7 7 0 1 1 11.4 0M10 11.5l3-3.7" />
    <circle cx="10" cy="11.5" r="1.1" />
  </Icon>
);

export const ListIcon = () => (
  <Icon>
    <path d="M8 5.5h9M8 10h9M8 14.5h9M3.5 5.5h1.2M3.5 10h1.2M3.5 14.5h1.2" />
  </Icon>
);

export const ServerIcon = () => (
  <Icon>
    <rect x="3" y="3.8" width="14" height="5.2" rx="1.8" />
    <rect x="3" y="11" width="14" height="5.2" rx="1.8" />
    <path d="M6 6.4h.01M6 13.6h.01M9 6.4h5M9 13.6h5" />
  </Icon>
);

export const TerminalIcon = () => (
  <Icon>
    <rect x="2.5" y="3.8" width="15" height="12.4" rx="2.8" />
    <path d="M5.8 7.8L8 10l-2.2 2.2M10 12.5h4" />
  </Icon>
);

export const FileLockIcon = () => (
  <Icon>
    <path d="M9 16.5H6A1.5 1.5 0 0 1 4.5 15V5A1.5 1.5 0 0 1 6 3.5h5l4 4v1" />
    <rect x="11" y="12.5" width="6" height="4.3" rx="1.2" />
    <path d="M12.5 12.5v-.8a1.5 1.5 0 0 1 3 0v.8" />
  </Icon>
);

export const EyeIcon = () => (
  <Icon>
    <path d="M2.5 10a8.2 8.2 0 0 1 15 0 8.2 8.2 0 0 1-15 0z" />
    <circle cx="10" cy="10" r="2.3" />
  </Icon>
);

export const EyeOffIcon = () => (
  <Icon>
    <path d="M3.5 3.5l13 13M8 5.2A8 8 0 0 1 17.5 10a10 10 0 0 1-2 2.6M5.5 6.7A9.5 9.5 0 0 0 2.5 10a8 8 0 0 0 10 4.5M8.5 8.5a2.2 2.2 0 0 0 3 3" />
  </Icon>
);

export const UnlinkIcon = () => (
  <Icon>
    <path d="M8.5 6l1.5-1.5a3.5 3.5 0 0 1 5 5L13.5 11M11.5 14L10 15.5a3.5 3.5 0 0 1-5-5L6.5 9M3.5 3.5l13 13" />
  </Icon>
);

export const CodeSearchIcon = () => (
  <Icon>
    <path d="M6.5 5.5L2.5 10l4 4.5M13.5 5.5l4 4.5-4 4.5M11.2 3.5l-2.4 13" />
  </Icon>
);

export const AgentIcon = () => (
  <Icon><path d="M10 2.5l2 2 2.8-.2.7 2.7 2.2 1.8-1.2 2.5-2.8.4L14 14.2l-2.5-.6L10 16l-1.5-2.4-2.5.6-1.7-2.1-2.8-.4-1.2-2.5 2.2-1.8.7-2.7 2.8.2z" transform="translate(1.5 1) scale(.85)" /><circle cx="10" cy="10" r="2.5" /></Icon>
);
export const FoldIcon = () => <Icon><rect x="3" y="3" width="14" height="14" rx="2" /><path d="M8 3v14M13.5 7.5L11 10l2.5 2.5" /></Icon>;
export const UnfoldIcon = () => <Icon><rect x="3" y="3" width="14" height="14" rx="2" /><path d="M8 3v14M11 7.5l2.5 2.5-2.5 2.5" /></Icon>;

export const MoreIcon = () => <Icon><circle cx="4.5" cy="10" r=".9" /><circle cx="10" cy="10" r=".9" /><circle cx="15.5" cy="10" r=".9" /></Icon>;
export const CommitIcon = () => <Icon><circle cx="10" cy="10" r="3.2" /><path d="M2.5 10h4.3M13.2 10h4.3" /></Icon>;
export const SkipIcon = () => (
  <Icon>
    <path d="M5 5l8 5-8 5zM15 5v10" />
  </Icon>
);

export const CloseIcon = () => (
  <Icon>
    <path d="M5.5 5.5l9 9M14.5 5.5l-9 9" />
  </Icon>
);

export const SplitRightIcon = () => (
  <Icon>
    <rect x="2.5" y="3.8" width="15" height="12.4" rx="2.8" />
    <path d="M10 3.8v12.4M13.75 8.2v3.6M11.95 10h3.6" />
  </Icon>
);

export const SplitDownIcon = () => (
  <Icon>
    <rect x="2.5" y="3.3" width="15" height="13.4" rx="2.8" />
    <path d="M2.5 10h15M10 11.6v3.6M8.2 13.4h3.6" />
  </Icon>
);

export const ChevronUpIcon = () => (
  <Icon>
    <path d="M5 12.5l5-5 5 5" />
  </Icon>
);

export const MaximizeIcon = () => (
  <Icon>
    <path d="M11.5 3.5h5v5M16.5 3.5l-5.5 5.5M8.5 16.5h-5v-5M3.5 16.5l5.5-5.5" />
  </Icon>
);

export const RestoreIcon = () => (
  <Icon>
    <path d="M16 9h-5V4M11 9l5.5-5.5M4 11h5v5M9 11l-5.5 5.5" />
  </Icon>
);

export const AttachIcon = () => (
  <Icon>
    <path d="M15.5 9.2l-5.6 5.6a3.4 3.4 0 0 1-4.8-4.8l6-6a2.3 2.3 0 0 1 3.2 3.2l-5.9 5.9a1.1 1.1 0 0 1-1.6-1.6l5.2-5.2" />
  </Icon>
);

export const AttachLinesIcon = () => (
  <Icon>
    <path d="M3.5 5h13M3.5 10h7M3.5 15h5M14 10.5v6M11 13.5h6" />
  </Icon>
);

export const DiffIcon = () => (
  <Icon>
    <rect x="3" y="3" width="14" height="14" rx="3" />
    <path d="M10 5.8v5M7.5 8.3h5M7.5 13.8h5" />
  </Icon>
);

export const CommentIcon = () => (
  <Icon>
    <path d="M5.5 3.5h9a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9l-4 3v-3a2 2 0 0 1-1.5-2v-6a2 2 0 0 1 2-2zM10 6v5M7.5 8.5h5" />
  </Icon>
);

export const EditIcon = () => (
  <Icon>
    <path d="M4 16l.8-3.2L13.2 4.4a1.4 1.4 0 0 1 2 0l.4.4a1.4 1.4 0 0 1 0 2L7.2 15.2zM12 5.6l2.4 2.4" />
  </Icon>
);

export const TrashIcon = () => (
  <Icon>
    <path d="M4 5.5h12M8 5.5V3.8h4v1.7M5.5 5.5l.7 10.2a1 1 0 0 0 1 .8h5.6a1 1 0 0 0 1-.8l.7-10.2M8.5 8.5v5M11.5 8.5v5" />
  </Icon>
);

export const SplitIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M10 3.5v13M5.5 8h2M5.5 11h2M12.5 8h2M12.5 11h2" />
  </Icon>
);

export const InlineIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M6 7.5h8M6 10h8M6 12.5h5" />
  </Icon>
);

export const OpenFileIcon = () => (
  <Icon>
    <path d="M11 3.5H6A1.5 1.5 0 0 0 4.5 5v10A1.5 1.5 0 0 0 6 16.5h8a1.5 1.5 0 0 0 1.5-1.5V9.5M12.5 3.5h4v4M16.2 3.8L10 10" />
  </Icon>
);

export const WorkspaceIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M7 3.5v13M7 12h10.5" />
  </Icon>
);

export const ToCentreIcon = () => (
  <Icon>
    <path d="M10 13V4M6.5 7.5L10 4l3.5 3.5M4 16.5h12" />
  </Icon>
);

export const ToPanelIcon = () => (
  <Icon>
    <path d="M10 3.5v9M6.5 9l3.5 3.5L13.5 9M4 16.5h12" />
  </Icon>
);

export const RightBarIcon = () => (
  <Icon>
    <rect x="2.5" y="3.5" width="15" height="13" rx="3" />
    <path d="M12.5 3.5v13" />
  </Icon>
);

export const WorktreeIcon = () => (
  <Icon>
    <circle cx="5.5" cy="4.5" r="2" />
    <circle cx="5.5" cy="15.5" r="2" />
    <path d="M5.5 6.5v7M5.5 10h5a3 3 0 0 0 3-3V5.5M14.5 12v5M12 14.5h5" />
  </Icon>
);
export const QuestionIcon = () => <Icon><path d="M4 15.5V6a2.5 2.5 0 0 1 2.5-2.5h7A2.5 2.5 0 0 1 16 6v5a2.5 2.5 0 0 1-2.5 2.5H7z" /><path d="M8.4 7.4a1.7 1.7 0 0 1 3.2.6c0 1.2-1.6 1.4-1.6 2.4M10 12.1v.1" /></Icon>;
export const CloudIcon = () => <Icon><path d="M6 15.5h8.2a3.3 3.3 0 0 0 .4-6.6 4.6 4.6 0 0 0-8.9 1.2A2.7 2.7 0 0 0 6 15.5z" /></Icon>;
export const DotsChartIcon = () => (
  <Icon>
    <path d="M4 15.5h.01M8 15.5h.01M8 11.5h.01M12 15.5h.01M12 11.5h.01M12 7.5h.01M16 15.5h.01M16 11.5h.01M16 7.5h.01M16 3.5h.01" strokeWidth="2.6" />
  </Icon>
);
export const ColumnsChartIcon = () => (
  <Icon>
    <path d="M3 17h14M4.5 17v-5.5h3V17M8.5 17V7.5h3V17M12.5 17V3.5h3V17" />
  </Icon>
);
export const WavesChartIcon = () => (
  <Icon>
    <path d="M3 8c2.3-4 4.7-4 7 0s4.7 4 7 0M3 14c2.3-4 4.7-4 7 0s4.7 4 7 0" />
  </Icon>
);
export const SourceIcon = () => (
  <Icon>
    <ellipse cx="10" cy="5" rx="6" ry="2.3" />
    <path d="M4 5v10c0 1.3 2.7 2.3 6 2.3s6-1 6-2.3V5M4 10c0 1.3 2.7 2.3 6 2.3s6-1 6-2.3" />
  </Icon>
);
export const BellIcon = () => <Icon><path d="M15.2 8.5a5.2 5.2 0 0 0-10.4 0c0 6-2 6-2 7.2h14.4c0-1.2-2-1.2-2-7.2ZM8 18h4" /></Icon>;
