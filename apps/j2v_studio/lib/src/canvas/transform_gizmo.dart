import 'dart:math' as math;
import 'package:flutter/material.dart';

enum GizmoHandle {
  none,
  move,
  nw,
  n,
  ne,
  e,
  se,
  s,
  sw,
  w,
  rotation,
}

class TransformGizmo {
  static const double handleSize = 9.0;
  static const double handleHitSize = 14.0;
  static const double rotationStemLength = 26.0;
  static const double rotationHandleRadius = 6.0;

  static MouseCursor cursorForHandle(GizmoHandle handle) {
    switch (handle) {
      case GizmoHandle.nw:
      case GizmoHandle.se:
        return SystemMouseCursors.resizeUpLeftDownRight;
      case GizmoHandle.ne:
      case GizmoHandle.sw:
        return SystemMouseCursors.resizeUpRightDownLeft;
      case GizmoHandle.n:
      case GizmoHandle.s:
        return SystemMouseCursors.resizeUpDown;
      case GizmoHandle.e:
      case GizmoHandle.w:
        return SystemMouseCursors.resizeLeftRight;
      case GizmoHandle.rotation:
        return SystemMouseCursors.click;
      case GizmoHandle.move:
        return SystemMouseCursors.move;
      case GizmoHandle.none:
        return SystemMouseCursors.basic;
    }
  }

  static Offset rotationHandleCenter(Rect rect) {
    return Offset(rect.center.dx, rect.top - rotationStemLength);
  }

  static Map<GizmoHandle, Rect> getHandleRects(Rect rect) {
    return {
      GizmoHandle.nw: Rect.fromCenter(center: rect.topLeft, width: handleSize, height: handleSize),
      GizmoHandle.n: Rect.fromCenter(center: Offset(rect.center.dx, rect.top), width: handleSize, height: handleSize),
      GizmoHandle.ne: Rect.fromCenter(center: rect.topRight, width: handleSize, height: handleSize),
      GizmoHandle.e: Rect.fromCenter(center: Offset(rect.right, rect.center.dy), width: handleSize, height: handleSize),
      GizmoHandle.se: Rect.fromCenter(center: rect.bottomRight, width: handleSize, height: handleSize),
      GizmoHandle.s: Rect.fromCenter(center: Offset(rect.center.dx, rect.bottom), width: handleSize, height: handleSize),
      GizmoHandle.sw: Rect.fromCenter(center: rect.bottomLeft, width: handleSize, height: handleSize),
      GizmoHandle.w: Rect.fromCenter(center: Offset(rect.left, rect.center.dy), width: handleSize, height: handleSize),
    };
  }

  static GizmoHandle hitTest(Rect rect, Offset screenPoint) {
    // 1. Rotation handle
    final rotCenter = rotationHandleCenter(rect);
    if ((screenPoint - rotCenter).distance <= rotationHandleRadius + 4.0) {
      return GizmoHandle.rotation;
    }

    // 2. Corner and Edge handles (tested with larger hit box for comfortable touch/mouse targeting)
    final centers = {
      GizmoHandle.nw: rect.topLeft,
      GizmoHandle.ne: rect.topRight,
      GizmoHandle.se: rect.bottomRight,
      GizmoHandle.sw: rect.bottomLeft,
      GizmoHandle.n: Offset(rect.center.dx, rect.top),
      GizmoHandle.s: Offset(rect.center.dx, rect.bottom),
      GizmoHandle.e: Offset(rect.right, rect.center.dy),
      GizmoHandle.w: Offset(rect.left, rect.center.dy),
    };

    for (final entry in centers.entries) {
      final hitRect = Rect.fromCenter(center: entry.value, width: handleHitSize, height: handleHitSize);
      if (hitRect.contains(screenPoint)) {
        return entry.key;
      }
    }

    // 3. Move handle (inside bounding box)
    if (rect.contains(screenPoint)) {
      return GizmoHandle.move;
    }

    return GizmoHandle.none;
  }
}
