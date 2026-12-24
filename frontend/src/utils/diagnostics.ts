import type { LogEntry, ServiceStatus } from '../api';

// Prefer specific root causes over generic build failures and connection errors.
const rules = [
  ['port', /EADDRINUSE|address already in use|port \d+ (?:is |was )?already in use|端口.{0,10}被占用|WinError 10048|Only one usage of each socket address/i],
  ['antivirus', /contains a virus or potentially unwanted software|文件包含病毒或潜在的垃圾软件/i],
  ['jarMissing', /Unable to access jarfile|无法访问 ?jarfile/i],
  ['jarBroken', /no main manifest attribute|没有主清单属性|Invalid or corrupt jarfile|jarfile .{1,300}(?:无效或(?:已)?损坏|已损坏)/i],
  ['jdk', /UnsupportedClassVersionError|invalid (?:target |source )?release|release version .{1,16} not supported|class file (?:major )?version|JAVA_HOME.{0,80}(?:invalid|not set|not defined)|未找到.{0,10}JDK/i],
  ['secret', /missing secret|secret .{1,64} not found|缺少凭据|凭据.{0,64}不存在|could not resolve placeholder|(?:required|missing) (?:environment variable|env var)/i],
  ['python', /ModuleNotFoundError|No module named|ImportError:|No matching distribution found|未找到 Python/i],
  ['go', /missing go\.sum entry|no required module provides package|cannot find module providing package|go\.mod file not found|go\.mod requires go >=|build constraints exclude all Go files|\S\.go:\d+:\d+: /i],
  ['node', /ERR_MODULE_NOT_FOUND|Cannot find (?:module|package)|ERR_PNPM_OUTDATED_LOCKFILE|npm (?:err!|error) (?:code ERESOLVE|missing script)|ERR_REQUIRE_ESM/i],
  ['redis', /RedisConnectionFailureException|Unable to connect to Redis|JedisConnectionException|redis.{0,100}(?:refused|timed? ?out|NOAUTH)|NOAUTH Authentication required/i],
  ['nacos', /NacosException|nacos.{0,120}(?:fail|refused|unavailable|not connected|timeout)|failed to connect to nacos/i],
  ['database', /Communications link failure|CannotGetJdbcConnection|PSQLException|Access denied for user|SQLNonTransientConnection|failed to configure a datasource|(?:database|mysql|postgres|jdbc).{0,90}(?:refused|unreachable|failed)/i],
  ['build', /Could not resolve (?:all |dependencies|artifact)|Could not (?:find|transfer) artifact|Non-resolvable parent POM|Plugin .{0,80} was not found|Could not download .{0,80}gradle/i],
  ['tool', /command not found|is not recognized as an internal|不是内部或外部命令|No such file or directory|工作目录不存在|working directory does not exist|找不到指定的文件|executable file not found/i],
  ['connection', /ECONNREFUSED|connection refused|connect timed out|connection timed out/i],
] as const;

export interface Finding {
  key: (typeof rules)[number][0] | 'unknown';
  seq: number | null;
  /** The Java release the program needs, and the one it was started with. */
  need?: number;
  have?: number;
  /** The JAR that could not be opened. */
  file?: string;
}

/** Class files name their release as a number that is 44 higher. */
function javaDetails(text: string): Pick<Finding, 'need' | 'have'> {
  const built = Number(text.match(/class file version (\d+)/i)?.[1]) - 44;
  const upTo = Number(text.match(/versions? up to (\d+)/i)?.[1]) - 44;
  const target = Number(text.match(/release(?: version)?:? (\d+)/i)?.[1]);
  const need = built || target;
  return { ...(need >= 5 && { need }), ...(need >= 5 && upTo >= 5 && { have: upTo }) };
}

function details(key: Finding['key'], text: string): Partial<Finding> {
  if (key === 'jdk') return javaDetails(text);
  const file = key === 'jarMissing' && text.match(/jarfile\s+(.+?)\s*$/i)?.[1];
  return file ? { file: file.split(/[\\/]/).pop() } : {};
}

/** The line that best explains a failure: a known cause, else the last error, else the last line. */
export function failureLine(logs: LogEntry[], status: ServiceStatus): number | null {
  const known = diagnoseFailure(logs, status)?.seq;
  if (known) return known;
  let fallback: LogEntry | undefined;
  for (let i = logs.length - 1; i >= 0; i--) {
    const entry = logs[i];
    if (entry.stream === 'system') {
      // Do not look past the start of the last run.
      if (entry.text.startsWith('▶')) break;
      continue;
    }
    if (entry.level === 'error' && !entry.detail) return entry.seq;
    fallback ??= entry;
  }
  return (fallback ?? logs.at(-1))?.seq ?? null;
}

export function diagnoseFailure(logs: LogEntry[], status: ServiceStatus): Finding | null {
  if (status !== 'crashed' && status !== 'stopped') return null;
  const last = logs.at(-1);
  const launchError = last?.stream === 'system' && /^✖ (启动失败|Launch failed)/.test(last.text);
  if (status !== 'crashed' && !launchError) return null;
  const recent: { seq: number; text: string; level: string; detail?: boolean }[] = [];
  for (let i = logs.length - 1; i >= 0 && recent.length < 200; i--) {
    const entry = logs[i];
    if (entry.stream === 'system' && entry.text.startsWith('▶')) break;
    if (entry.stream !== 'system' || entry.text.startsWith('✖')) {
      recent.push({
        seq: entry.seq,
        level: entry.level,
        detail: entry.detail,
        text: entry.text.slice(0, 2048).replace(/\x1b\[[0-9;]*m/g, ''),
      });
    }
    if (launchError) break;
  }
  for (const [key, match] of rules) {
    const hits = recent.filter((entry) => match.test(entry.text));
    // The error itself, rather than a detail repeated further down its stack trace.
    const errors = hits.filter((entry) => entry.level === 'error');
    const hit = errors.find((entry) => !entry.detail) ?? errors[0] ?? hits[0];
    if (hit) return { key, seq: hit.seq, ...details(key, hit.text) };
  }
  return { key: 'unknown', seq: null };
}
