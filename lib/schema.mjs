// Definitions that appear both in code and in text agents read (skills, the
// instruction block, the session note). Code imports them; tests check that
// the text still says the same thing.

export const BRIDGE_MARK = '## agent-flow — quy trình toàn cục';

// Convention layers, weakest first.
export const PRECEDENCE = [
  'mặc định trung tính',
  'sở thích ở `~/.agent-flow/user.json`',
  'quy ước đo được và tệp chỉ dẫn của dự án',
  'điều người dùng chốt',
];

export const DEFAULT_REVIEW_AT = 6;

export const SIZES = {
  S: { signs: 'Một module, vài tệp, không chạm tiền, auth, schema, hợp đồng', path: 'Sửa, rồi skill `flow-post`' },
  M: { signs: 'Nhiều tệp hoặc nhiều module, cần chia bước', path: 'Skill `flow-explore` → `flow-plan` → `flow-execute` → `flow-post`' },
  L: { signs: 'Nhiều repo, tiền, auth, schema, sự kiện, luật critical', path: 'Như M; ghi plan bằng `flow plan new` rồi xin người dùng duyệt trên chat' },
};

export const sizeTable = () =>
  ['| Cỡ | Dấu hiệu | Đường đi |', '|---|---|---|', ...Object.entries(SIZES).map(([k, v]) => `| ${k} | ${v.signs} | ${v.path} |`)].join('\n');

// When a plan must wait for the user's approval on chat.
export const REVIEW_WHEN = ['cỡ L', 'impact score ở `flow-explore` vượt `impact.humanReviewAt`', 'chạm vùng rủi ro cao hoặc critical'];

export const reviewSentence = () => `Plan phải có người dùng duyệt khi có một trong ba: ${REVIEW_WHEN.join('; ')}.`;

// Order the session note lists plans in: work in progress first.
export const PLAN_ORDER = ['EXECUTING', 'VERIFYING', 'APPROVED', 'DRAFT'];
