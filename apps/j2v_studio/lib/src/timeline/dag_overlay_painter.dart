import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class DagOverlayPainter extends CustomPainter {
  final ProjectTimelineData? timelineData;
  final double pixelsPerSecond;
  final String? selectedNodeId;
  final String? hoveredNodeId;
  final Map<String, Rect> nodeRects;
  final Map<String, Rect> wordRects;
  final Offset? dragBindingFrom;
  final Offset? dragBindingTo;

  DagOverlayPainter({
    required this.timelineData,
    required this.pixelsPerSecond,
    required this.selectedNodeId,
    required this.hoveredNodeId,
    required this.nodeRects,
    required this.wordRects,
    this.dragBindingFrom,
    this.dragBindingTo,
  });

  @override
  void paint(Canvas canvas, Size size) {
    if (timelineData == null) return;

    // 1. Draw existing DAG connections
    for (final scene in timelineData!.scenes) {
      void drawNodeDag(TimelineNodeInfo node) {
        final dstRect = nodeRects[node.id];

        // A. triggerBy dependency lines
        if (dstRect != null && node.triggerBy.isNotEmpty) {
          for (final trigger in node.triggerBy) {
            _drawTriggerConnection(canvas, trigger, node.id, dstRect);
          }
        }

        // B. untilTarget dynamic stretch connections
        if (dstRect != null && node.untilTarget != null && node.untilTarget!.isNotEmpty) {
          _drawUntilConnection(canvas, node.untilTarget!, node.id, dstRect);
        }

        for (final child in node.children) {
          drawNodeDag(child);
        }
      }

      for (final n in scene.nodes) {
        drawNodeDag(n);
      }
    }

    // 2. Draw active drag-to-bind rubberband line
    if (dragBindingFrom != null && dragBindingTo != null) {
      final dragPaint = Paint()
        ..color = const Color(0xFF00E5FF)
        ..strokeWidth = 2.0
        ..style = PaintingStyle.stroke;

      final path = Path()
        ..moveTo(dragBindingFrom!.dx, dragBindingFrom!.dy);

      final dx = (dragBindingTo!.dx - dragBindingFrom!.dx).abs() * 0.5;
      path.cubicTo(
        dragBindingFrom!.dx + dx,
        dragBindingFrom!.dy,
        dragBindingTo!.dx - dx,
        dragBindingTo!.dy,
        dragBindingTo!.dx,
        dragBindingTo!.dy,
      );

      canvas.drawPath(path, dragPaint);

      // Endpoint circle
      final dotPaint = Paint()..color = const Color(0xFF00E5FF);
      canvas.drawCircle(dragBindingTo!, 4.0, dotPaint);
    }
  }

  void _drawTriggerConnection(
    Canvas canvas,
    String triggerExpr,
    String dstNodeId,
    Rect dstRect,
  ) {
    // Parse trigger target ID (e.g. "voice@50%", "vo3@word:freight", "clip_a@end + 0.2s")
    final atPos = triggerExpr.indexOf('@');
    final srcId = atPos > 0 ? triggerExpr.substring(0, atPos).trim() : triggerExpr.trim();

    Offset? srcPoint;
    bool isWordAnchor = false;

    // Check if targeting a word anchor chip in speech track
    if (triggerExpr.contains('@word:')) {
      final wordMatch = RegExp(r'@word:([a-zA-Z0-9_-]+)').firstMatch(triggerExpr);
      if (wordMatch != null) {
        final wordKey = '$srcId:${wordMatch.group(1)!.toLowerCase()}';
        final wordRect = wordRects[wordKey];
        if (wordRect != null) {
          srcPoint = wordRect.center;
          isWordAnchor = true;
        }
      }
    }

    // Fallback: look up source node box
    if (srcPoint == null) {
      final srcRect = nodeRects[srcId];
      if (srcRect != null) {
        if (triggerExpr.contains('@end')) {
          srcPoint = Offset(srcRect.right, srcRect.center.dy);
        } else if (triggerExpr.contains('@start')) {
          srcPoint = Offset(srcRect.left, srcRect.center.dy);
        } else {
          srcPoint = srcRect.center;
        }
      }
    }

    if (srcPoint == null) return;

    // Destination target point (leading edge of dependent clip)
    final dstPoint = Offset(dstRect.left, dstRect.center.dy);

    final isHighlighted = dstNodeId == selectedNodeId ||
        dstNodeId == hoveredNodeId ||
        srcId == selectedNodeId ||
        srcId == hoveredNodeId;

    final color = isHighlighted
        ? const Color(0xFF00E5FF)
        : (isWordAnchor ? const Color(0xFFD500F9).withValues(alpha: 0.65) : const Color(0xFF2979FF).withValues(alpha: 0.55));

    final curvePaint = Paint()
      ..color = color
      ..strokeWidth = isHighlighted ? 2.5 : 1.5
      ..style = PaintingStyle.stroke;

    final path = Path()..moveTo(srcPoint.dx, srcPoint.dy);
    final dx = (dstPoint.dx - srcPoint.dx).abs() * 0.45;
    path.cubicTo(
      srcPoint.dx + dx,
      srcPoint.dy,
      dstPoint.dx - dx,
      dstPoint.dy,
      dstPoint.dx,
      dstPoint.dy,
    );

    canvas.drawPath(path, curvePaint);

    // Draw small arrow head at dstPoint
    final arrowPaint = Paint()
      ..color = color
      ..style = PaintingStyle.fill;
    final arrowPath = Path()
      ..moveTo(dstPoint.dx, dstPoint.dy)
      ..lineTo(dstPoint.dx - 6, dstPoint.dy - 4)
      ..lineTo(dstPoint.dx - 6, dstPoint.dy + 4)
      ..close();
    canvas.drawPath(arrowPath, arrowPaint);

    // Draw small anchor ring at srcPoint
    final ringPaint = Paint()
      ..color = color
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;
    canvas.drawCircle(srcPoint, 3.0, ringPaint);
  }

  void _drawUntilConnection(
    Canvas canvas,
    String untilTargetId,
    String srcNodeId,
    Rect srcRect,
  ) {
    final tgtRect = nodeRects[untilTargetId];
    if (tgtRect == null) return;

    final srcPoint = Offset(srcRect.right, srcRect.center.dy);
    final dstPoint = Offset(tgtRect.left, tgtRect.center.dy);

    final isHighlighted = srcNodeId == selectedNodeId ||
        srcNodeId == hoveredNodeId ||
        untilTargetId == selectedNodeId ||
        untilTargetId == hoveredNodeId;

    final color = isHighlighted
        ? const Color(0xFFFFD600)
        : const Color(0xFFFFAB00).withValues(alpha: 0.6);

    final curvePaint = Paint()
      ..color = color
      ..strokeWidth = isHighlighted ? 2.2 : 1.5
      ..style = PaintingStyle.stroke;

    final path = Path()..moveTo(srcPoint.dx, srcPoint.dy);
    final dx = (dstPoint.dx - srcPoint.dx).abs() * 0.45;
    path.cubicTo(
      srcPoint.dx + dx,
      srcPoint.dy,
      dstPoint.dx - dx,
      dstPoint.dy,
      dstPoint.dx,
      dstPoint.dy,
    );

    canvas.drawPath(path, curvePaint);

    // Chevron elastic indicator at srcPoint
    final chevronPaint = Paint()
      ..color = color
      ..strokeWidth = 2.0
      ..style = PaintingStyle.stroke;
    canvas.drawLine(
      Offset(srcPoint.dx - 4, srcPoint.dy - 4),
      Offset(srcPoint.dx, srcPoint.dy),
      chevronPaint,
    );
    canvas.drawLine(
      Offset(srcPoint.dx, srcPoint.dy),
      Offset(srcPoint.dx - 4, srcPoint.dy + 4),
      chevronPaint,
    );
  }

  @override
  bool shouldRepaint(covariant DagOverlayPainter oldDelegate) => true;
}
