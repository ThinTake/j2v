import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';
import 'package:j2v_studio/src/code/code_editor_view.dart';
import 'package:j2v_studio/src/export/project_bundle_dialog.dart';
import 'package:j2v_studio/src/export/render_dialog.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Phase 6 Models & Serialization Tests', () {
    test('RenderJobConfig serializes properly to JSON', () {
      const config = RenderJobConfig(
        outputPath: 'C:/render/output.mp4',
        width: 1920,
        height: 1080,
        fps: 60,
        crf: 18,
        encoder: 'nvenc',
        alpha: false,
      );

      final map = config.toJson();
      expect(map['outputPath'], 'C:/render/output.mp4');
      expect(map['width'], 1920);
      expect(map['height'], 1080);
      expect(map['fps'], 60);
      expect(map['crf'], 18);
      expect(map['encoder'], 'nvenc');
      expect(map['alpha'], false);

      final jsonStr = jsonEncode(map);
      expect(jsonStr.contains('1920'), isTrue);
      expect(jsonStr.contains('output.mp4'), isTrue);
    });

    test('RenderProgressEvent deserializes properly from JSON', () {
      final jsonMap = {
        'frame': 120,
        'totalFrames': 600,
        'fps': 59.8,
        'etaSeconds': 8.0,
        'stage': 'scene-1',
        'progress': 0.20,
      };

      final event = RenderProgressEvent.fromJson(jsonMap);
      expect(event.currentFrame, 120);
      expect(event.totalFrames, 600);
      expect(event.fps, 59.8);
      expect(event.etaSeconds, 8.0);
      expect(event.activeScene, 'scene-1');
      expect(event.percent, 0.20);
      expect(event.progressPercent, '20.0%');
      expect(event.formattedEta, '00:08');
    });

    test('ValidationReport & ValidationIssue deserialization', () {
      final jsonMap = {
        'success': false,
        'errors': [
          {
            'path': '/scenes/0/nodes/1/attrs/src',
            'message': 'File not found on disk: assets/intro.png',
            'severity': 'error',
          }
        ],
        'warnings': [
          {
            'path': '/scenes/0/transition',
            'message': 'Unknown transition name "wipeX", did you mean "wipe"?',
            'severity': 'warning',
          }
        ],
      };

      final report = ValidationReport.fromJson(jsonMap);
      expect(report.success, isFalse);
      expect(report.errors.length, 1);
      expect(report.warnings.length, 1);
      expect(report.errors.first.path, '/scenes/0/nodes/1/attrs/src');
      expect(report.errors.first.message, 'File not found on disk: assets/intro.png');
      expect(report.warnings.first.path, '/scenes/0/transition');
      expect(report.warnings.first.message, 'Unknown transition name "wipeX", did you mean "wipe"?');
    });
  });

  group('Phase 6 CodeEditorView Widget Tests', () {
    testWidgets('Renders with line numbers, format button, and action controls',
        (tester) async {
      String? appliedCode;
      const initialValidJson =
          '{\n  "meta": {\n    "width": 1920,\n    "height": 1080,\n    "fps": 30\n  },\n  "scenes": [\n    {\n      "id": "scene-1",\n      "duration": "5s",\n      "nodes": []\n    }\n  ]\n}';

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 800,
              height: 600,
              child: CodeEditorView(
                session: null,
                initialCode: initialValidJson,
                onApplyCode: (code) {
                  appliedCode = code;
                },
                onRefresh: () {},
              ),
            ),
          ),
        ),
      );

      await tester.pumpAndSettle();

      expect(find.text('Project JSON Source'), findsOneWidget);
      expect(find.text('Format JSON'), findsOneWidget);
      expect(find.text('Apply Changes'), findsOneWidget);

      // Line number gutter should be visible
      expect(find.text('1'), findsWidgets);
      expect(find.text('2'), findsWidgets);
      expect(find.text('3'), findsWidgets);

      // Click "Apply Changes"
      await tester.tap(find.text('Apply Changes'));
      await tester.pumpAndSettle();

      expect(appliedCode, isNotNull);
      expect(appliedCode!.contains('scene-1'), isTrue);
    });
  });

  group('Phase 6 RenderDialog Widget UI Tests', () {
    testWidgets('Renders preset options and resolution controls',
        (tester) async {
      tester.view.physicalSize = const Size(1280, 800);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final mockMeta = ProjectMetadata(
        projectPath: 'C:/projects/demo/project.json',
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration: 10.0,
        totalFrames: 300,
        scenes: const [],
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 680,
                height: 720,
                child: RenderDialog(
                  session: null,
                  projectPath: 'C:/projects/demo/project.json',
                  initialMetadata: mockMeta,
                ),
              ),
            ),
          ),
        ),
      );

      await tester.pumpAndSettle();

      expect(find.text('Export Production Video'), findsOneWidget);
      expect(find.text('TARGET PRESET'), findsOneWidget);
      expect(find.text('Hardware Video Encoder'), findsOneWidget);
      expect(find.text('OUTPUT DESTINATION'), findsOneWidget);
      expect(find.text('Close'), findsOneWidget);
      expect(find.text('Start Render'), findsOneWidget);
    });
  });

  group('Phase 6 ProjectBundleDialog Widget UI Tests', () {
    testWidgets('Renders bundle mode dialog correctly', (tester) async {
      tester.view.physicalSize = const Size(1280, 800);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 600,
                height: 500,
                child: ProjectBundleDialog(
                  session: null,
                  isSplitMode: false,
                  projectPath: 'C:/projects/my-video/project.json',
                ),
              ),
            ),
          ),
        ),
      );

      await tester.pumpAndSettle();

      expect(find.text('Bundle Project (j2v bundle)'), findsOneWidget);
      expect(
        find.textContaining('self-contained project JSON'),
        findsOneWidget,
      );
      expect(find.text('Bundle Standalone'), findsOneWidget);
      expect(find.text('Cancel'), findsOneWidget);
    });

    testWidgets('Renders split mode dialog correctly', (tester) async {
      tester.view.physicalSize = const Size(1280, 800);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 600,
                height: 500,
                child: ProjectBundleDialog(
                  session: null,
                  isSplitMode: true,
                  projectPath: 'C:/projects/my-video/project.json',
                ),
              ),
            ),
          ),
        ),
      );

      await tester.pumpAndSettle();

      expect(find.text('Modularize Project (j2v split)'), findsOneWidget);
      expect(
        find.textContaining('separate JSON files inside a scenes/ folder'),
        findsOneWidget,
      );
      expect(find.text('Split Scenes'), findsOneWidget);
      expect(find.text('Cancel'), findsOneWidget);
    });
  });
}
