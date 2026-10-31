import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';

void main() {
  test('J2vSession.open runs in isolate and reports progress stages', () async {
    final projectPath = 'examples/narrator-demo.json';
    if (!File(projectPath).existsSync()) {
      // If run from apps/j2v_studio cwd, try relative to repo root
      final altPath = '../../examples/narrator-demo.json';
      if (!File(altPath).existsSync()) {
        return;
      }
    }

    final stages = <String>[];
    final progressValues = <double>[];

    final targetPath = File(projectPath).existsSync()
        ? projectPath
        : '../../examples/narrator-demo.json';

    final session = await J2vSession.open(
      targetPath,
      onProgress: (stage, progress) {
        stages.add(stage);
        progressValues.add(progress);
      },
    );

    expect(session.metadata.width, 1920);
    expect(session.metadata.height, 1080);
    expect(session.metadata.fps, 30.0);
    expect(stages.isNotEmpty, isTrue);
    expect(progressValues.isNotEmpty, isTrue);
    expect(progressValues.last, 1.0);

    session.dispose();
  });
}
