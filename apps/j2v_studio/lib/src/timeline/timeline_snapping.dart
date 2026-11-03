import '../bridge/j2v_bridge.dart';

enum TimelineSnapType {
  playhead,
  word,
  scene,
  clip,
}

class TimelineSnapResult {
  final double snappedTime;
  final double originalTime;
  final bool didSnap;
  final TimelineSnapType? snapType;
  final String? snapLabel;
  final double snapX;

  const TimelineSnapResult({
    required this.snappedTime,
    required this.originalTime,
    required this.didSnap,
    this.snapType,
    this.snapLabel,
    required this.snapX,
  });

  const TimelineSnapResult.noSnap(double time, double pixelsPerSecond)
      : snappedTime = time,
        originalTime = time,
        didSnap = false,
        snapType = null,
        snapLabel = null,
        snapX = time * pixelsPerSecond;
}

class TimelineSnappingEngine {
  /// Snaps [targetTime] to playhead, speech word boundaries, scene cuts, or sibling clip edges.
  static TimelineSnapResult computeSnap({
    required double targetTime,
    required double pixelsPerSecond,
    required double playheadTime,
    required ProjectTimelineData? timelineData,
    String? ignoreNodeId,
    double snapThresholdPx = 8.0,
  }) {
    if (timelineData == null || pixelsPerSecond <= 0) {
      return TimelineSnapResult.noSnap(targetTime, pixelsPerSecond);
    }

    final thresholdSec = snapThresholdPx / pixelsPerSecond;
    double closestDist = double.infinity;
    double bestTime = targetTime;
    TimelineSnapType? bestType;
    String? bestLabel;

    void testCandidate(double candTime, TimelineSnapType type, String label) {
      final dist = (candTime - targetTime).abs();
      if (dist <= thresholdSec && dist < closestDist) {
        closestDist = dist;
        bestTime = candTime;
        bestType = type;
        bestLabel = label;
      }
    }

    // 1. Playhead Snap
    testCandidate(playheadTime, TimelineSnapType.playhead, 'Playhead (${playheadTime.toStringAsFixed(2)}s)');

    // 2. Scene Boundary Snapping
    for (final scene in timelineData.scenes) {
      testCandidate(scene.startTime, TimelineSnapType.scene, 'Scene Start: ${scene.id}');
      testCandidate(scene.startTime + scene.duration, TimelineSnapType.scene, 'Scene End: ${scene.id}');
    }

    // 3. Speech Word Anchors Snapping
    for (final scene in timelineData.scenes) {
      void collectWords(TimelineNodeInfo node) {
        for (final w in node.words) {
          final wordStart = node.globalStart + w.start;
          final wordEnd = node.globalStart + w.end;
          testCandidate(wordStart, TimelineSnapType.word, 'Word "${w.text}" start');
          testCandidate(wordEnd, TimelineSnapType.word, 'Word "${w.text}" end');
        }
        for (final child in node.children) {
          collectWords(child);
        }
      }

      for (final n in scene.nodes) {
        collectWords(n);
      }
    }

    // 4. Sibling Clip Edges Snapping
    for (final scene in timelineData.scenes) {
      void collectClips(TimelineNodeInfo node) {
        if (node.id != ignoreNodeId) {
          testCandidate(node.globalStart, TimelineSnapType.clip, '${node.tag} #${node.id} start');
          testCandidate(node.globalEnd, TimelineSnapType.clip, '${node.tag} #${node.id} end');
        }
        for (final child in node.children) {
          collectClips(child);
        }
      }

      for (final n in scene.nodes) {
        collectClips(n);
      }
    }

    if (bestType != null) {
      return TimelineSnapResult(
        snappedTime: bestTime,
        originalTime: targetTime,
        didSnap: true,
        snapType: bestType,
        snapLabel: bestLabel,
        snapX: bestTime * pixelsPerSecond,
      );
    }

    return TimelineSnapResult.noSnap(targetTime, pixelsPerSecond);
  }
}
