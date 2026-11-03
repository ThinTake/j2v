import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';
import 'snapping_engine.dart';
import 'transform_gizmo.dart';

class SelectionOverlayPainter extends CustomPainter {
  final NodeBoundsInfo? selectedBounds;
  final NodeBoundsInfo? hoveredBounds;
  final Rect? dragProjectRect;
  final double? dragRotationDeg;
  final List<SnapGuideLine> activeGuides;
  final double projectWidth;
  final double projectHeight;

  const SelectionOverlayPainter({
    required this.selectedBounds,
    required this.hoveredBounds,
    this.dragProjectRect,
    this.dragRotationDeg,
    this.activeGuides = const [],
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

    // 1. Paint Snap Guide Lines across the entire viewport
    for (final guide in activeGuides) {
      final guidePaint = Paint()
        ..color = guide.color
        ..strokeWidth = 1.5
        ..style = PaintingStyle.stroke;

      if (guide.orientation == Axis.vertical) {
        final screenX = guide.position * scaleX;
        canvas.drawLine(Offset(screenX, 0), Offset(screenX, size.height), guidePaint);
        _drawGuideLabel(canvas, Offset(screenX + 4, 12), guide.label, guide.color);
      } else {
        final screenY = guide.position * scaleY;
        canvas.drawLine(Offset(0, screenY), Offset(size.width, screenY), guidePaint);
        _drawGuideLabel(canvas, Offset(12, screenY - 18), guide.label, guide.color);
      }
    }

    // 2. Paint hovered outline (dashed cyan) if different from selected
    if (hoveredBounds != null &&
        (selectedBounds == null || hoveredBounds!.nodeId != selectedBounds!.nodeId)) {
      final hRect = _toScreenRect(
        Rect.fromLTWH(
          hoveredBounds!.x,
          hoveredBounds!.y,
          hoveredBounds!.width,
          hoveredBounds!.height,
        ),
        scaleX,
        scaleY,
      );
      _drawDashedRect(
        canvas,
        hRect,
        Paint()
          ..color = const Color(0xFF00E5FF).withValues(alpha: 0.75)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5,
      );
    }

    // 3. Paint selected outline, transform handles, rotation pivot, and dimension badge
    if (selectedBounds != null) {
      final targetProjectRect = dragProjectRect ??
          Rect.fromLTWH(
            selectedBounds!.x,
            selectedBounds!.y,
            selectedBounds!.width,
            selectedBounds!.height,
          );

      final sRect = _toScreenRect(targetProjectRect, scaleX, scaleY);
      final rotation = dragRotationDeg ?? 0.0;

      canvas.save();
      if (rotation != 0.0) {
        final center = sRect.center;
        canvas.translate(center.dx, center.dy);
        canvas.rotate(rotation * math.pi / 180.0);
        canvas.translate(-center.dx, -center.dy);
      }

      // Tinted fill for clear feedback
      final fillPaint = Paint()
        ..color = const Color(0xFF00E5FF).withValues(alpha: 0.08)
        ..style = PaintingStyle.fill;
      canvas.drawRect(sRect, fillPaint);

      // Bounding box outline
      final borderPaint = Paint()
        ..color = const Color(0xFF00E5FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.0;
      canvas.drawRect(sRect, borderPaint);

      // Rotation stem connecting top center to rotation handle
      final stemStart = Offset(sRect.center.dx, sRect.top);
      final stemEnd = TransformGizmo.rotationHandleCenter(sRect);
      final stemPaint = Paint()
        ..color = const Color(0xFF00E5FF)
        ..strokeWidth = 1.5;
      canvas.drawLine(stemStart, stemEnd, stemPaint);

      // Rotation handle (circular)
      final rotFill = Paint()
        ..color = Colors.white
        ..style = PaintingStyle.fill;
      final rotBorder = Paint()
        ..color = const Color(0xFF00E5FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5;
      canvas.drawCircle(stemEnd, TransformGizmo.rotationHandleRadius, rotFill);
      canvas.drawCircle(stemEnd, TransformGizmo.rotationHandleRadius, rotBorder);

      // 8 Resize Handles (corners and edge centers)
      final handlePaint = Paint()
        ..color = Colors.white
        ..style = PaintingStyle.fill;
      final handleStroke = Paint()
        ..color = const Color(0xFF00E5FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5;

      final handleRects = TransformGizmo.getHandleRects(sRect);
      for (final r in handleRects.values) {
        canvas.drawRect(r, handlePaint);
        canvas.drawRect(r, handleStroke);
      }

      // Dimension & Tag badge above selection
      _drawDimensionBadge(
        canvas,
        sRect,
        selectedBounds!,
        targetProjectRect,
        rotation,
      );

      canvas.restore();
    }
  }

  Rect _toScreenRect(Rect projectRect, double scaleX, double scaleY) {
    return Rect.fromLTWH(
      projectRect.left * scaleX,
      projectRect.top * scaleY,
      math.max(projectRect.width * scaleX, 2.0),
      math.max(projectRect.height * scaleY, 2.0),
    );
  }

  void _drawGuideLabel(Canvas canvas, Offset pos, String label, Color color) {
    final textSpan = TextSpan(
      text: label,
      style: TextStyle(
        color: color,
        fontSize: 10.0,
        fontWeight: FontWeight.bold,
        fontFamily: 'Segoe UI',
        backgroundColor: const Color(0xFF14171D).withValues(alpha: 0.85),
      ),
    );

    final textPainter = TextPainter(
      text: textSpan,
      textDirection: TextDirection.ltr,
    )..layout();

    textPainter.paint(canvas, pos);
  }

  void _drawDashedRect(Canvas canvas, Rect rect, Paint paint) {
    const dashWidth = 5.0;
    const dashSpace = 4.0;

    void drawDashedLine(Offset p1, Offset p2) {
      final dx = p2.dx - p1.dx;
      final dy = p2.dy - p1.dy;
      final distance = math.sqrt(dx * dx + dy * dy);
      if (distance <= 0) return;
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

  void _drawDimensionBadge(
    Canvas canvas,
    Rect screenRect,
    NodeBoundsInfo bounds,
    Rect projectRect,
    double rotation,
  ) {
    final w = projectRect.width.round();
    final h = projectRect.height.round();
    final x = projectRect.left.round();
    final y = projectRect.top.round();
    String text = '${bounds.tag}  #${bounds.nodeId}  •  ${w} × ${h} at (${x}, ${y})';
    if (rotation.abs() > 0.05) {
      text += '  •  ${rotation.round()}°';
    }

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

    double badgeX = screenRect.left;
    // Position badge above rotation handle if present
    double badgeY = screenRect.top - TransformGizmo.rotationStemLength - badgeH - 12.0;

    if (badgeY < 2.0) {
      badgeY = screenRect.bottom + 8.0;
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
        oldDelegate.dragProjectRect != dragProjectRect ||
        oldDelegate.dragRotationDeg != dragRotationDeg ||
        oldDelegate.activeGuides != activeGuides ||
        oldDelegate.hoveredBounds?.nodeId != hoveredBounds?.nodeId ||
        oldDelegate.projectWidth != projectWidth ||
        oldDelegate.projectHeight != projectHeight;
  }
}
