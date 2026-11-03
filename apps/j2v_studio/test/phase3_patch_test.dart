import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Phase 3 Models & FFI Patch Engine Tests', () {
    test('NodeBoundsInfo & ComputedNodeDetails with jsonPointer', () {
      final boundsJson = {
        'nodeId': 'hero-title',
        'tag': 'h1',
        'sceneId': 'scene-1',
        'jsonPointer': '/scenes/0/nodes/1',
        'x': 100.0,
        'y': 200.0,
        'width': 500.0,
        'height': 80.0,
        'isContainer': false,
        'depth': 1,
      };

      final bounds = NodeBoundsInfo.fromJson(boundsJson);
      expect(bounds.jsonPointer, '/scenes/0/nodes/1');

      final detailsJson = {
        'nodeId': 'card-box',
        'tag': 'container',
        'sceneId': 'scene-intro',
        'jsonPointer': '/scenes/0/nodes/0',
        'activeInterval': [0.0, 4.5],
        'computedX': 50.0,
        'computedY': 60.0,
        'computedWidth': 400.0,
        'computedHeight': 300.0,
        'margin': [0.0, 0.0, 0.0, 0.0],
        'padding': [0.0, 0.0, 0.0, 0.0],
        'attrs': {},
      };

      final details = ComputedNodeDetails.fromJson(detailsJson);
      expect(details.jsonPointer, '/scenes/0/nodes/0');
    });

    test('Live FFI applyPatch, undo, and redo', () async {
      final dllPath = J2vSession.resolvedDylibPath;
      if (!File(dllPath).existsSync()) {
        return;
      }

      final fixturePath = '../../examples/text-showcase-test.json';
      if (!File(fixturePath).existsSync()) {
        return;
      }

      final session = await J2vSession.open(fixturePath);
      try {
        expect(session.canUndo(), isFalse);
        expect(session.canRedo(), isFalse);

        final bounds = session.getNodeBounds(0.5);
        expect(bounds, isNotEmpty);
        final first = bounds.first;
        expect(first.jsonPointer, isNotEmpty);

        final origWidth = first.width;

        // Apply width resize patch
        final patchJson = '[{"op": "add", "path": "${first.jsonPointer}/style/width", "value": "650px"}]';
        session.applyPatch(patchJson, 'Resize width to 650px');

        expect(session.canUndo(), isTrue);
        expect(session.canRedo(), isFalse);
        expect(session.getUndoDescription(), 'Resize width to 650px');

        // Check updated bound
        final updatedBounds = session.getNodeBounds(0.5);
        final updated = updatedBounds.firstWhere((b) => b.jsonPointer == first.jsonPointer);
        // Note: outer box includes 160px padding
        expect(updated.width, 650.0 + 160.0);

        // Undo
        final undone = session.undo();
        expect(undone, isTrue);
        expect(session.canUndo(), isFalse);
        expect(session.canRedo(), isTrue);
        expect(session.getRedoDescription(), 'Resize width to 650px');

        final revertedBounds = session.getNodeBounds(0.5);
        final reverted = revertedBounds.firstWhere((b) => b.jsonPointer == first.jsonPointer);
        expect(reverted.width, origWidth);

        // Redo
        final redone = session.redo();
        expect(redone, isTrue);
        expect(session.canUndo(), isTrue);
        expect(session.canRedo(), isFalse);

        final redoneBounds = session.getNodeBounds(0.5);
        final redoneTarget = redoneBounds.firstWhere((b) => b.jsonPointer == first.jsonPointer);
        expect(redoneTarget.width, 650.0 + 160.0);

        // Check project JSON output
        final projectJson = session.getProjectJson();
        expect(projectJson, contains('650px'));
      } finally {
        session.dispose();
      }
    });
  });
}
