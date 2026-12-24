import type { ServiceKind } from '../api';
import { IS_MAC } from './platform';

export function prebuildExample(kind: ServiceKind): string {
  switch (kind) {
    case 'java_maven':
      return `${IS_MAC ? './mvnw' : 'mvnw.cmd'} -pl gateway -am install -DskipTests`;
    case 'java_gradle':
      return `${IS_MAC ? './gradlew' : 'gradlew.bat'} :gateway:classes`;
    case 'node':
      return 'pnpm run build';
    case 'python':
      return 'pip install -r requirements.txt';
    case 'go':
      return 'go build ./...';
    default:
      return '';
  }
}
