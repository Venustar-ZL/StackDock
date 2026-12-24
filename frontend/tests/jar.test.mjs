import { test } from 'node:test';
import assert from 'node:assert/strict';
import { freeName, jarFile, startsSameJar, withJar } from '../src/utils/jar.ts';
import { jdkFor } from '../src/utils/runtimes.ts';

test('choosing another JAR keeps the options and arguments of the command', () => {
  const next = 'java -jar "my app-2.jar"';
  assert.equal(
    withJar('java -Xmx1g -jar app-1.jar --debug $1', next),
    'java -Xmx1g -jar "my app-2.jar" --debug $1',
  );
  assert.equal(withJar('java -jar "old one.jar"', 'java -jar $&.jar'), 'java -jar $&.jar');
  assert.equal(withJar('pnpm dev', next), next);
  assert.equal(withJar('', next), next);
});

test('a command is recognised by the JAR it starts', () => {
  assert.equal(jarFile('java -jar "D:\\out dir\\my app.jar" --x'), 'my app.jar');
  assert.equal(jarFile('pnpm dev'), null);
  assert.ok(startsSameJar('java -Xmx1g -jar a.jar --x', 'java -jar a.jar'));
  assert.ok(!startsSameJar('java -jar a.jar', 'java -jar b.jar'));
  assert.ok(!startsSameJar('', ''));
});

test('a second service from the same project gets a name of its own', () => {
  const taken = [{ name: 'order-service' }];
  const command = 'java -jar order-service-1.3.0.jar';
  assert.equal(freeName('order-service', command, []), 'order-service');
  assert.equal(freeName('order-service', command, taken), 'order-service-1.3.0');
  assert.equal(
    freeName('order-service', command, [...taken, { name: 'order-service-1.3.0' }]),
    'order-service',
  );
});

test('the nearest JDK that is recent enough is offered', () => {
  const jdk = (version, kind = 'jdk') => ({ id: version, kind, version });
  const all = [jdk('25.0.1'), jdk('1.8.0_402'), jdk('22', 'node'), jdk('21.0.5'), jdk('17.0.9')];
  assert.equal(jdkFor(18, all).id, '21.0.5');
  assert.equal(jdkFor(8, all).id, '1.8.0_402');
  assert.equal(jdkFor(26, all), undefined);
});
