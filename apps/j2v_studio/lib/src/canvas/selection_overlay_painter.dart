import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class SelectionOverlayPainter extends CustomPainter {
  final NodeBoundsInfo? selectedBounds;
  final NodeBoundsInfo? hoveredBounds;
  final double projectWidth;
  final double projectHeight;

  const SelectionOverlayPainter({
    required this.selectedBounds,
    required this.hoveredBounds,
    required this.projectWidth,
    required this.projectHeight,
  });

  @override
  void paint(Canvas canvas, Size size) {
    if (projectWidth <= 0 || projectHeight <= 0 || size.width <= 0 || size.height <= 0) {
      return;
    }

    final scaleX = size.width / projectWidth;
    final scaleY = size.height / projectHeight;

    // 1. Paint hovered outline (dashed cyan) if different from selected
    if (hoveredBounds != null &&
        (selectedBounds == null || hoveredBounds!.nodeId != selectedBounds!.nodeId)) {
      final hRect = _toScreenRect(hoveredBounds!, scaleX, scaleY);
      _drawDashedRect(
        canvas,
        hRect,
        Paint()
          ..color = const Color(0xFF00E5FF).withValues(alpha: 0.75)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5,
      );
    }

    // 2. Paint selected outline (solid vibrant blue/cyan) with handles and badge
    if (selectedBounds != null) {
      final sRect = _toScreenRect(selectedBounds!, scaleX, scaleY);

      // Bounding box outline
      final borderPaint = Paint()
        ..color = const Color(0xFF00E5FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.0;
      canvas.drawRect(sRect, borderPaint);

      // Tinted fill for clear feedback
      final fillPaint = Paint()
        ..color = const Color(0xFF00E5FF).withValues(alpha: 0.08)
        ..style = PaintingStyle.fill;
      canvas.drawRect(sRect, fillPaint);

      // 8 Resize Handles (corners and edge centers)
      final handlePaint = Paint()
        ..color = Colors.white
        ..style = PaintingStyle.fill;
      final handleStroke = Paint()
        ..color = const Color(0xFF00E5FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5;

      const handleSize = 7.0;
      final handles = [
        sRect.topLeft,
        Offset(sRect.center.dx, sRect.top),
        sRect.topRight,
        Offset(sRect.right, sRect.center.dy),
        sRect.bottomRight,
        Offset(sRect.center.dx, sRect.bottom),
        sRect.bottomLeft,
        Offset(sRect.left, sRect.center.dy),
      ];

      for (final pt in handles) {
        final r = Rect.fromCenter(center: pt, width: handleSize, height: handleSize);
        canvas.drawRect(r, handlePaint);
        canvas.drawRect(r, handleStroke);
      }

      // Dimension & Tag badge above selection
      _drawDimensionBadge(canvas, sRect, selectedBounds!);
    }
  }

  Rect _toScreenRect(NodeBoundsInfo bounds, double scaleX, double scaleY) {
    return Rect.fromLTWH(
      bounds.x * scaleX,
      bounds.y * scaleY,
      math.max(bounds.width * scaleX, 2.0),
      math.max(bounds.height * scaleY, 2.0),
    );
  }

  void _drawDashedRect(Canvas canvas, Rect rect, Paint paint) {
    const dashWidth = 5.0;
    const dashSpace = 4.0;

    void drawDashedLine(Offset p1, Offset p2) {
      final dx = p2.dx - p1.dx;
      final dy = p2.dy - p1.dy;
      final distance = math.sqrt(dx * dx + dy * dy);
      final count = (distance / (dashWidth + dashSpace)).floor();
      final unitX = dx / distance;
      final unitY = dy / distance;

      for (int i = 0; i < count; i++) {
        final startDist = i * (dashWidth + dashSpace);
        final start = Offset(p1.dx + unitX * startDist, p1.dy + unitY * startDist);
        final endDist = math.min(startDist + dashWidth, distance);
        final end = Offset(p1.dx + unitX * endDist, p1.dy + unitY * endDist);
        canvas.drawLine(start, end, paint);
      }
    }

    drawDashedLine(rect.topLeft, rect.topRight);
    drawDashedLine(rect.topRight, rect.bottomRight);
    drawDashedLine(rect.bottomRight, rect.bottomLeft);
    drawDashedLine(rect.bottomLeft, rect.topLeft);
  }

  void _drawDimensionBadge(Canvas canvas, Rect rect, NodeBoundsInfo bounds) {
    final text = '${bounds.tag}  #${bounds.nodeId}  •  ${bounds.width.round()} × ${bounds.height.round()}';

    final textSpan = TextSpan(
      text: text,
      style: const TextStyle(
        color: Colors.white,
        fontSize: 10.5,
        fontWeight: FontWeight.w600,
        fontFamily: 'Segoe UI',
      ),
    );

    final textPainter = TextPainter(
      text: textSpan,
      textDirection: TextDirection.ltr,
    )..layout();

    const hPadding = 6.0;
    const vPadding = 3.0;
    final badgeW = textPainter.width + hPadding * 2;
    final badgeH = textPainter.height + vPadding * 2;

    double badgeX = rect.left;
    double badgeY = rect.top - badgeH - 5.0;

    if (badgeY < 2.0) {
      badgeY = rect.bottom + 5.0;
    }

    final badgeRect = RRect.fromRectAndRadius(
      Rect.fromLTWH(badgeX, badgeY, badgeW, badgeH),
      const Radius.circular(4),
    );

    final bgPaint = Paint()..color = const Color(0xFF14171D);
    final borderPaint = Paint()
      ..color = const Color(0xFF00E5FF)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.0;

    canvas.drawRRect(badgeRect, bgPaint);
    canvas.drawRRect(badgeRect, borderPaint);

    textPainter.paint(
      canvas,
      Offset(badgeX + hPadding, badgeY + vPadding),
    );
  }

  @override
  bool shouldRepaint(covariant SelectionOverlayPainter oldDelegate) {
    return oldDelegate.selectedBounds?.nodeId != selectedBounds?.nodeId ||
        oldDelegate.selectedBounds?.x != selectedBounds?.x ||
        oldDelegate.selectedBounds?.y != selectedBounds?.y ||
        oldDelegate.selectedBounds?.width != selectedBounds?.width ||
        oldDelegate.selectedBounds?.height != selectedBounds?.height ||
        oldDelegate.hoveredBounds?.nodeId != hoveredBounds?.nodeId ||
        oldDelegate.projectWidth != projectWidth ||
        oldDelegate.projectHeight != projectHeight;
  }
}
