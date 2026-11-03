import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Phase 2 Data Models & JSON Deserialization', () {
    test('NodeBoundsInfo deserialization', () {
      final json = {
        'nodeId': 'hero-title',
        'tag': 'h1',
        'sceneId': 'scene-1',
        'x': 100.0,
        'y': 200.0,
        'width': 500.0,
        'height': 80.0,
        'isContainer': false,
        'depth': 1,
      };

      final bounds = NodeBoundsInfo.fromJson(json);
      expect(bounds.nodeId, 'hero-title');
      expect(bounds.tag, 'h1');
      expect(bounds.sceneId, 'scene-1');
      expect(bounds.x, 100.0);
      expect(bounds.y, 200.0);
      expect(bounds.width, 500.0);
      expect(bounds.height, 80.0);
      expect(bounds.isContainer, isFalse);
      expect(bounds.depth, 1);
    });

    test('ComputedNodeDetails deserialization', () {
      final json = {
        'nodeId': 'card-box',
        'tag': 'container',
        'sceneId': 'scene-intro',
        'activeInterval': [0.0, 4.5],
        'computedX': 50.0,
        'computedY': 60.0,
        'computedWidth': 400.0,
        'computedHeight': 300.0,
        'margin': [10.0, 10.0, 10.0, 10.0],
        'padding': [16.0, 16.0, 16.0, 16.0],
        'fontFamily': 'Google Sans',
        'fontSize': 24.0,
        'fontWeight': 700,
        'textColor': '#FFFFFF',
        'background': '#1A1D24',
        'borderRadius': 12.0,
        'opacity': 0.95,
        'display': 'Flex',
        'flexDirection': 'Column',
        'justifyContent': 'Center',
        'alignItems': 'Center',
        'animationIn': 'FadeIn',
        'animationOut': 'FadeOut',
        'attrs': {'src': 'test.png'},
        'content': 'Welcome to J2V',
      };

      final details = ComputedNodeDetails.fromJson(json);
      expect(details.nodeId, 'card-box');
      expect(details.tag, 'container');
      expect(details.sceneId, 'scene-intro');
      expect(details.activeInterval, [0.0, 4.5]);
      expect(details.computedWidth, 400.0);
      expect(details.computedHeight, 300.0);
      expect(details.margin, [10.0, 10.0, 10.0, 10.0]);
      expect(details.padding, [16.0, 16.0, 16.0, 16.0]);
      expect(details.fontFamily, 'Google Sans');
      expect(details.fontSize, 24.0);
      expect(details.fontWeight, 700);
      expect(details.textColor, '#FFFFFF');
      expect(details.content, 'Welcome to J2V');
      expect(details.attrs['src'], 'test.png');
    });

    test('ProjectTimelineData & WordTimings deserialization', () {
      final json = {
        'totalDuration': 12.5,
        'fps': 30.0,
        'width': 1920,
        'height': 1080,
        'waveform': [0.1, 0.5, 0.8, 0.3],
        'scenes': [
          {
            'id': 'scene-1',
            'index': 0,
            'startTime': 0.0,
            'duration': 5.0,
            'background': '#101216',
            'transitionKind': 'Fade',
            'transitionDuration': 0.5,
            'nodes': [
              {
                'id': 'vo-1',
                'tag': 'narrator',
                'sceneId': 'scene-1',
                'start': 0.0,
                'end': 4.0,
                'globalStart': 0.0,
                'globalEnd': 4.0,
                'depth': 0,
                'isContainer': false,
                'hasAudio': true,
                'words': [
                  {
                    'text': 'Hello',
                    'start': 0.2,
                    'end': 0.6,
                    'score': 0.98,
                    'estimated': false,
                  },
                  {
                    'text': 'World',
                    'start': 0.7,
                    'end': 1.1,
                    'score': 0.95,
                    'estimated': false,
                  }
                ],
                'children': [],
              }
            ],
          }
        ],
      };

      final data = ProjectTimelineData.fromJson(json);
      expect(data.totalDuration, 12.5);
      expect(data.fps, 30.0);
      expect(data.width, 1920);
      expect(data.height, 1080);
      expect(data.waveform.length, 4);
      expect(data.scenes.length, 1);

      final scene = data.scenes[0];
      expect(scene.id, 'scene-1');
      expect(scene.nodes.length, 1);

      final node = scene.nodes[0];
      expect(node.id, 'vo-1');
      expect(node.hasAudio, isTrue);
      expect(node.words.length, 2);
      expect(node.words[0].text, 'Hello');
      expect(node.words[1].text, 'World');
    });
  });

  group('Phase 2 Engine FFI Live Inspection', () {
    test('Session live timeline and node bounds inspection', () async {
      const demoPath = r'../../examples/text-showcase-test.json';
      if (!File(demoPath).existsSync()) {
        return;
      }

      final session = await J2vSession.open(demoPath);
      try {
        // 1. Timeline Data
        final timeline = session.getTimelineData();
        expect(timeline.scenes, isNotEmpty);
        expect(timeline.totalDuration, greaterThan(0.0));
        expect(timeline.width, greaterThan(0));
        expect(timeline.height, greaterThan(0));

        final firstScene = timeline.scenes.first;
        expect(firstScene.id, isNotEmpty);
        expect(firstScene.nodes, isNotEmpty);

        final firstNode = firstScene.nodes.first;
        expect(firstNode.id, isNotEmpty);

        // 2. Visible Node Bounds
        final bounds = session.getNodeBounds(0.5);
        expect(bounds, isNotEmpty);
        final firstBound = bounds.first;
        expect(firstBound.width, greaterThan(0.0));
        expect(firstBound.height, greaterThan(0.0));

        // 3. Hit-testing
        final hitNode = session.hitTest(
          0.5,
          firstBound.x + firstBound.width / 2.0,
          firstBound.y + firstBound.height / 2.0,
        );
        expect(hitNode, isNotNull);

        // 4. Node Details for Inspector
        final details = session.getNodeDetails(firstNode.id, 0.5);
        expect(details, isNotNull);
        expect(details!.nodeId, firstNode.id);
        expect(details.sceneId, firstScene.id);
      } finally {
        session.dispose();
      }
    });
  });
}
