// Task size from the files a change touches. Pure: the caller resolves files,
// modules and matching critical rules; this only weighs them.

const SCHEMA = /(^|\/)(migrations?|migrate)\/|\.sql$|(^|\/)schema\.(prisma|graphql|gql|sql)$|\.prisma$/i;
const CONTRACT = /(^|\/)(openapi|swagger|asyncapi)[^/]*\.(ya?ml|json)$|\.(proto|avsc)$|(^|\/)(events?|contracts?)\//i;
const MONEY = /(^|\/)(payments?|billing|checkout|invoices?|wallets?|money)(\/|[._-])/i;
const AUTH = /(^|\/)(auth|authn|authz|login|oauth|permissions?)(\/|[._-])/i;

const DEFAULT_REVIEW_AT = 6;
const MANY_FILES = 3;

export function assessSize({ files = [], modules = [], criticalRules = [], humanReviewAt = DEFAULT_REVIEW_AT } = {}) {
  const paths = files.map((x) => (typeof x === 'string' ? x : x.file));
  const repos = [...new Set(files.map((x) => (typeof x === 'string' ? '' : x.repo || '')))];
  const hit = (re) => paths.filter((p) => re.test(p));
  const schema = hit(SCHEMA);
  const contract = hit(CONTRACT);
  const money = hit(MONEY);
  const auth = hit(AUTH);
  const large = [];
  if (criticalRules.length) large.push(`chạm luật critical ${criticalRules.join(', ')}`);
  if (repos.length > 1) large.push(`${repos.length} repo: ${repos.join(', ')}`);
  if (schema.length) large.push(`schema: ${schema.slice(0, 3).join(', ')}`);
  if (contract.length) large.push(`hợp đồng: ${contract.slice(0, 3).join(', ')}`);
  if (money.length) large.push(`tiền: ${money.slice(0, 3).join(', ')}`);
  if (auth.length) large.push(`xác thực: ${auth.slice(0, 3).join(', ')}`);
  const medium = [];
  if (modules.length > 1) medium.push(`${modules.length} module: ${modules.slice(0, 4).join(', ')}`);
  if (paths.length > MANY_FILES) medium.push(`${paths.length} tệp`);

  const risk = criticalRules.length ? 4 : schema.length || contract.length || money.length || auth.length ? 3 : modules.length > 1 ? 2 : 1;
  const crossRepo = contract.length && repos.length > 1 ? 2 : 1;
  const score = Math.max(1, modules.length) * risk * crossRepo;
  const size = large.length ? 'L' : medium.length ? 'M' : 'S';
  const reasons = large.length ? large : medium.length ? medium : [`${Math.max(1, modules.length)} module, ${paths.length} tệp, không chạm tiền, xác thực, schema, hợp đồng hay luật critical`];
  reasons.push(`điểm ảnh hưởng ${Math.max(1, modules.length)} module × rủi ro ${risk}${crossRepo > 1 ? ' × 2 (hợp đồng có bên tiêu thụ khác repo)' : ''} = ${score}`);
  return { size, score, review: size === 'L' || score > humanReviewAt, reviewAt: humanReviewAt, reasons };
}

export const SIZE_PATH = {
  S: 'sửa, rồi skill flow-post',
  M: 'flow-explore → flow-plan → flow-execute → flow-post',
  L: 'như M; ghi plan bằng flow plan new rồi xin người dùng duyệt trên chat',
};
