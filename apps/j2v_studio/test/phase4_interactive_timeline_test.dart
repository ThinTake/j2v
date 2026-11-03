import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';
import 'package:j2v_studio/src/timeline/timeline_clip_widget.dart';
import 'package:j2v_studio/src/timeline/timeline_snapping.dart';
import 'package:j2v_studio/src/timeline/timeline_view.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  final mockTimeline = ProjectTimelineData(
    scenes: [
      TimelineSceneInfo(
        id: 'scene-1',
        index: 0,
        startTime: 0.0,
        duration: 5.0,
        nodes: [
          TimelineNodeInfo(
            id: 'vo-intro',
            tag: 'narrator',
            sceneId: 'scene-1',
            jsonPointer: '/scenes/0/nodes/0',
            start: 0.0,
            end: 4.5,
            globalStart: 0.0,
            globalEnd: 4.5,
            depth: 0,
            isContainer: false,
            hasAudio: true,
            words: [
              WordTiming(text: 'Welcome', start: 0.0, end: 0.8),
              WordTiming(text: 'to', start: 0.9, end: 1.1),
              WordTiming(text: 'J2V', start: 1.2, end: 2.0),
            ],
            children: const [],
          ),
          TimelineNodeInfo(
            id: 'title-node',
            tag: 'title',
            sceneId: 'scene-1',
            jsonPointer: '/scenes/0/nodes/1',
            start: 0.5,
            end: 3.0,
            globalStart: 0.5,
            globalEnd: 3.0,
            depth: 0,
            isContainer: false,
            hasAudio: false,
            triggerBy: ['vo-intro@word:welcome'],
            durationExpr: 'until:card-node@start|1.5s',
            untilTarget: 'card-node',
            words: const [],
            children: const [],
          ),
          TimelineNodeInfo(
            id: 'card-node',
            tag: 'card',
            sceneId: 'scene-1',
            jsonPointer: '/scenes/0/nodes/2',
            start: 2.5,
            end: 4.8,
            globalStart: 2.5,
            globalEnd: 4.8,
            depth: 0,
            isContainer: false,
            hasAudio: false,
            triggerBy: ['title-node@end'],
            words: const [],
            children: const [],
          ),
        ],
      ),
      TimelineSceneInfo(
        id: 'scene-2',
        index: 1,
        startTime: 5.0,
        duration: 3.0,
        nodes: const [],
      ),
    ],
    totalDuration: 8.0,
    fps: 30.0,
    width: 1920,
    height: 1080,
    waveform: [0.1, 0.4, 0.8, 0.5, 0.2, 0.0],
  );

  group('Phase 4: Timeline Snapping Engine Tests', () {
    const pps = 100.0; // 100 px/sec -> 8px threshold is 0.08s

    test('Snaps to current playhead when within threshold', () {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: 1.54,
        pixelsPerSecond: pps,
        playheadTime: 1.50,
        timelineData: mockTimeline,
      );

      expect(snap.didSnap, isTrue);
      expect(snap.snappedTime, 1.50);
      expect(snap.snapType, TimelineSnapType.playhead);
      expect(snap.snapLabel, contains('Playhead'));
    });

    test('Snaps to scene cut boundary', () {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: 5.04,
        pixelsPerSecond: pps,
        playheadTime: 0.0,
        timelineData: mockTimeline,
      );

      expect(snap.didSnap, isTrue);
      expect(snap.snappedTime, 5.0);
      expect(snap.snapType, TimelineSnapType.scene);
      expect(snap.snapLabel, contains('scene-'));
    });

    test('Snaps to speech word start and end anchors', () {
      // Word 'J2V' starts at 1.2s and ends at 2.0s
      final snapStart = TimelineSnappingEngine.computeSnap(
        targetTime: 1.23,
        pixelsPerSecond: pps,
        playheadTime: 0.0,
        timelineData: mockTimeline,
      );
      expect(snapStart.didSnap, isTrue);
      expect(snapStart.snappedTime, 1.2);
      expect(snapStart.snapType, TimelineSnapType.word);
      expect(snapStart.snapLabel, contains('J2V'));

      final snapEnd = TimelineSnappingEngine.computeSnap(
        targetTime: 1.97,
        pixelsPerSecond: pps,
        playheadTime: 0.0,
        timelineData: mockTimeline,
      );
      expect(snapEnd.didSnap, isTrue);
      expect(snapEnd.snappedTime, 2.0);
      expect(snapEnd.snapType, TimelineSnapType.word);
    });

    test('Snaps to sibling clip edges excluding itself', () {
      // 'title-node' ends at 3.0s
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: 2.96,
        pixelsPerSecond: pps,
        playheadTime: 0.0,
        timelineData: mockTimeline,
        ignoreNodeId: 'card-node',
      );

      expect(snap.didSnap, isTrue);
      expect(snap.snappedTime, 3.0);
      expect(snap.snapType, TimelineSnapType.clip);
      expect(snap.snapLabel, contains('title-node'));
    });

    test('Does not snap when target is outside threshold distance', () {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: 3.65,
        pixelsPerSecond: pps,
        playheadTime: 1.0,
        timelineData: mockTimeline,
      );

      expect(snap.didSnap, isFalse);
      expect(snap.snappedTime, 3.65);
    });
  });

  group('Phase 4: TimelineView Widget & NLE Interaction Tests', () {
    testWidgets('Renders all track lanes, ruler, clips, and badges', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 1000,
              height: 400,
              child: TimelineView(
                timelineData: mockTimeline,
                currentTime: 1.5,
                selectedNodeId: 'title-node',
                onSeek: (_) {},
                onSelectNode: (_) {},
              ),
            ),
          ),
        ),
      );

      // Verify header controls
      expect(find.text('TIMELINE'), findsOneWidget);
      expect(find.byIcon(Icons.content_cut_rounded), findsOneWidget);
      expect(find.byIcon(Icons.flash_on_rounded), findsOneWidget);

      // Verify track labels
      expect(find.text('Scenes'), findsOneWidget);
      expect(find.text('Master Audio'), findsOneWidget);
      expect(find.text('Speech / Words'), findsOneWidget);
      expect(find.text('Visual Layers'), findsOneWidget);

      // Verify speech word chips
      expect(find.text('Welcome'), findsOneWidget);
      expect(find.text('to'), findsOneWidget);
      expect(find.text('J2V'), findsOneWidget);

      // Verify visual clip nodes
      expect(find.text('title-node'), findsOneWidget);
      expect(find.text('card-node'), findsOneWidget);

      // Verify trigger badge on title-node
      expect(find.textContaining('vo-intro@word:welcome'), findsOneWidget);
    });

    testWidgets('Razor Split button splits selected clip at playhead', (tester) async {
      String? splitTarget;
      double? splitTime;

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 1000,
              height: 400,
              child: TimelineView(
                timelineData: mockTimeline,
                currentTime: 1.5, // 1.5s is inside title-node (0.5s..3.0s)
                selectedNodeId: 'title-node',
                onSeek: (_) {},
                onSelectNode: (_) {},
                onSplitNode: (target, time) {
                  splitTarget = target;
                  splitTime = time;
                },
              ),
            ),
          ),
        ),
      );

      final splitButton = find.byTooltip('Razor Tool: Split Selected Clip at Playhead (S / Ctrl+K)');
      expect(splitButton, findsOneWidget);

      await tester.tap(splitButton);
      await tester.pump();

      expect(splitTarget, '/scenes/0/nodes/1');
      expect(splitTime, 1.5);
    });

    testWidgets('Clip trimming emits patch callback', (tester) async {
      String? emittedPatch;

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 1000,
              height: 400,
              child: TimelineView(
                timelineData: mockTimeline,
                currentTime: 0.0,
                selectedNodeId: 'title-node',
                onSeek: (_) {},
                onSelectNode: (_) {},
                onApplyPatch: (patch, _) {
                  emittedPatch = patch;
                },
              ),
            ),
          ),
        ),
      );

      // Drag clip right trim handle
      final clipWidget = find.byType(TimelineClipWidget).first;
      expect(clipWidget, findsOneWidget);

      // Drag right trim handle slightly to the right
      await tester.drag(clipWidget, const Offset(30, 0));
      await tester.pump();

      expect(emittedPatch, isNotNull);
      expect(emittedPatch, contains('/scenes/0/nodes/1/start'));
    });
  });
}
