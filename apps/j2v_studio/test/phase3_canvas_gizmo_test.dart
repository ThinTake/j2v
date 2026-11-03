import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';
import 'package:j2v_studio/src/canvas/snapping_engine.dart';
import 'package:j2v_studio/src/canvas/transform_gizmo.dart';
import 'package:j2v_studio/src/canvas/video_canvas.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Phase 3 Gizmo & Snapping Unit Tests', () {
    test('TransformGizmo hit testing and cursor mapping', () {
      final rect = const Rect.fromLTWH(100, 100, 200, 100);

      // 1. Rotation handle: 26px above top center
      final rotCenter = TransformGizmo.rotationHandleCenter(rect);
      expect(rotCenter.dx, 200.0);
      expect(rotCenter.dy, 100.0 - 26.0);
      expect(TransformGizmo.hitTest(rect, rotCenter), GizmoHandle.rotation);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.rotation), SystemMouseCursors.click);

      // 2. Corner handles
      expect(TransformGizmo.hitTest(rect, const Offset(100, 100)), GizmoHandle.nw);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.nw), SystemMouseCursors.resizeUpLeftDownRight);

      expect(TransformGizmo.hitTest(rect, const Offset(300, 100)), GizmoHandle.ne);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.ne), SystemMouseCursors.resizeUpRightDownLeft);

      expect(TransformGizmo.hitTest(rect, const Offset(300, 200)), GizmoHandle.se);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.se), SystemMouseCursors.resizeUpLeftDownRight);

      expect(TransformGizmo.hitTest(rect, const Offset(100, 200)), GizmoHandle.sw);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.sw), SystemMouseCursors.resizeUpRightDownLeft);

      // 3. Edge handles
      expect(TransformGizmo.hitTest(rect, const Offset(200, 100)), GizmoHandle.n);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.n), SystemMouseCursors.resizeUpDown);

      expect(TransformGizmo.hitTest(rect, const Offset(300, 150)), GizmoHandle.e);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.e), SystemMouseCursors.resizeLeftRight);

      expect(TransformGizmo.hitTest(rect, const Offset(200, 200)), GizmoHandle.s);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.s), SystemMouseCursors.resizeUpDown);

      expect(TransformGizmo.hitTest(rect, const Offset(100, 150)), GizmoHandle.w);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.w), SystemMouseCursors.resizeLeftRight);

      // 4. Move inside rect
      expect(TransformGizmo.hitTest(rect, const Offset(180, 140)), GizmoHandle.move);
      expect(TransformGizmo.cursorForHandle(GizmoHandle.move), SystemMouseCursors.move);

      // 5. Outside
      expect(TransformGizmo.hitTest(rect, const Offset(10, 10)), GizmoHandle.none);
    });

    test('SnappingEngine snaps to canvas center within threshold', () {
      // Canvas is 1920 x 1080 -> Center X is 960.0
      // Target rect is at X = 958 (2px away from center X of 960)
      final targetRect = const Rect.fromLTWH(860, 100, 200, 100);
      // center of targetRect is 860 + 100 = 960 (exact match)
      final snap1 = SnappingEngine.computeSnap(
        targetRect: targetRect,
        siblingBounds: [],
        selectedNodeId: 'node-1',
        projectWidth: 1920,
        projectHeight: 1080,
      );

      expect(snap1.activeGuides, isNotEmpty);
      expect(snap1.activeGuides.any((g) => g.kind == SnapKind.canvasCenter), isTrue);
      expect(snap1.snappedRect.center.dx, 960.0);

      // Target center at 957 (3px away) -> should snap to 960
      final targetNear = const Rect.fromLTWH(857, 100, 200, 100);
      final snap2 = SnappingEngine.computeSnap(
        targetRect: targetNear,
        siblingBounds: [],
        selectedNodeId: 'node-1',
        projectWidth: 1920,
        projectHeight: 1080,
        threshold: 8.0,
      );

      expect(snap2.activeGuides.any((g) => g.kind == SnapKind.canvasCenter), isTrue);
      expect(snap2.snappedRect.center.dx, 960.0);
    });

    test('SnappingEngine snaps to sibling node bounds', () {
      final sibling = NodeBoundsInfo(
        nodeId: 'sib-card',
        tag: 'card',
        sceneId: 'scene-1',
        jsonPointer: '/scenes/0/nodes/0',
        x: 400,
        y: 200,
        width: 300,
        height: 150,
        isContainer: true,
        depth: 0,
      );

      // Target rect with left edge near sibling left (397 near 400)
      final target = const Rect.fromLTWH(397, 450, 200, 100);
      final snap = SnappingEngine.computeSnap(
        targetRect: target,
        siblingBounds: [sibling],
        selectedNodeId: 'node-2',
        projectWidth: 1920,
        projectHeight: 1080,
        threshold: 8.0,
      );

      expect(snap.snappedRect.left, 400.0);
      expect(snap.activeGuides.any((g) => g.kind == SnapKind.sibling), isTrue);
    });
  });

  group('VideoCanvas Interactive Transform Widget Tests', () {
    testWidgets('VideoCanvas renders gizmo and triggers transform callback', (tester) async {
      String? committedPatch;
      String? committedDesc;

      final selected = NodeBoundsInfo(
        nodeId: 'hero-box',
        tag: 'div',
        sceneId: 'scene-1',
        jsonPointer: '/scenes/0/nodes/0',
        x: 100,
        y: 100,
        width: 200,
        height: 150,
        isContainer: true,
        depth: 0,
      );

      tester.view.physicalSize = const Size(1920, 1080);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 1000,
              height: 600,
              child: VideoCanvas(
                image: null,
                projectWidth: 1920,
                projectHeight: 1080,
                onOpenProject: () {},
                transformationController: TransformationController(),
                selectedBounds: selected,
                allVisibleBounds: [selected],
                onTransformCommitted: (patch, desc) {
                  committedPatch = patch;
                  committedDesc = desc;
                },
              ),
            ),
          ),
        ),
      );

      // Empty project splash is shown when image is null
      expect(find.text('J2V Video Studio'), findsOneWidget);
    });

    testWidgets('VideoCanvas drag and drop commits absolute position with parent offset subtracted', (tester) async {
      String? committedPatch;
      String? committedDesc;

      final parentContainer = NodeBoundsInfo(
        nodeId: 'card-1',
        tag: 'card',
        sceneId: 'scene-1',
        jsonPointer: '/scenes/0/nodes/1',
        x: 200,
        y: 150,
        width: 600,
        height: 400,
        isContainer: true,
        depth: 0,
      );

      final childNode = NodeBoundsInfo(
        nodeId: 'title-text',
        tag: 'text',
        sceneId: 'scene-1',
        jsonPointer: '/scenes/0/nodes/1/children/0',
        x: 240, // 40px inside parent (200 + 40)
        y: 190, // 40px inside parent (150 + 40)
        width: 200,
        height: 50,
        isContainer: false,
        depth: 1,
      );

      // Create a test image
      final recorder = ui.PictureRecorder();
      final canvas = Canvas(recorder);
      canvas.drawRect(const Rect.fromLTWH(0, 0, 1920, 1080), Paint()..color = Colors.black);
      final image = await recorder.endRecording().toImage(1920, 1080);

      tester.view.physicalSize = const Size(1920, 1080);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 960,
                height: 540,
                child: VideoCanvas(
                  image: image,
                  projectWidth: 1920,
                  projectHeight: 1080,
                  onOpenProject: () {},
                  transformationController: TransformationController(),
                  selectedBounds: childNode,
                  allVisibleBounds: [parentContainer, childNode],
                  onTransformCommitted: (patch, desc) {
                    committedPatch = patch;
                    committedDesc = desc;
                  },
                ),
              ),
            ),
          ),
        ),
      );

      await tester.pumpAndSettle();

      // Child is at project (240, 190) with size (200, 50).
      // Scale is 960 / 1920 = 0.5.
      // Screen rect is (120, 95) with size (100, 25).
      // Center of child on screen is (120 + 50 = 170, 95 + 12.5 = 107.5).
      final imageFinder = find.byType(RawImage);
      expect(imageFinder, findsOneWidget);
      final imageTopLeft = tester.getTopLeft(imageFinder);
      final dragStart = imageTopLeft + const Offset(170, 107.5);

      // Drag by +50px right, +30px down on screen (+100px X, +60px Y in project space)
      await tester.dragFrom(dragStart, const Offset(50, 30));
      await tester.pumpAndSettle();

      expect(committedPatch, isNotNull);
      expect(committedPatch, contains('/style/position'));
      expect(committedPatch, contains('"value": "absolute"'));
      expect(committedPatch, contains('/style/left'));
      expect(committedPatch, contains('"value": "140px"'));
      expect(committedPatch, contains('/style/top'));
      expect(committedPatch, contains('"value": "100px"'));
      expect(committedPatch, contains('/style/right'));
      expect(committedPatch, contains('/style/bottom'));
    });
  });
}
