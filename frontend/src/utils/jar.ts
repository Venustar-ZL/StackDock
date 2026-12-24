import type { Service } from '../api';

const JAR_ARGUMENT = /(\s-jar\s+)("[^"]*"|\S+)/;

/** The file a `java -jar` command starts, as it is written there. */
function jarArgument(command: string): string | null {
  return command.match(JAR_ARGUMENT)?.[2] ?? null;
}

export function jarFile(command: string): string | null {
  const file = jarArgument(command)?.replaceAll('"', '');
  return file?.split(/[\\/]/).pop() || null;
}

export function startsSameJar(command: string, other: string): boolean {
  const file = jarArgument(command);
  return file !== null && file === jarArgument(other);
}

/** Starts another JAR with the options and arguments the command already has. */
export function withJar(command: string, next: string): string {
  const file = jarArgument(next);
  if (!file || !JAR_ARGUMENT.test(command)) return next;
  return command.replace(JAR_ARGUMENT, (_, option: string) => option + file);
}

/** A name of its own for a service whose usual one is taken: `order-service-1.3.0`. */
export function freeName(
  name: string,
  command: string,
  taken: Pick<Service, 'name'>[],
): string {
  const used = (value: string) => taken.some((service) => service.name === value);
  const stem = jarFile(command)?.replace(/\.jar$/i, '');
  return used(name) && stem && !used(stem) ? stem : name;
}
