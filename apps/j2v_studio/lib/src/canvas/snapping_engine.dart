import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

enum SnapKind {
  canvasCenter,
  safeZone,
  sibling,
}

class SnapGuideLine {
  final Axis orientation; // horizontal or vertical
  final double position; // project coordinate (X for vertical, Y for horizontal)
  final SnapKind kind;
  final String label;

  const SnapGuideLine({
    required this.orientation,
    required this.position,
    required this.kind,
    required this.label,
  });

  Color get color {
    switch (kind) {
      case SnapKind.canvasCenter:
        return const Color(0xFF00E5FF); // Vibrant cyan
      case SnapKind.safeZone:
        return const Color(0xFFFF007F); // Vibrant magenta
      case SnapKind.sibling:
        return const Color(0xFF00E5FF); // Cyan
    }
  }
}

class SnapResult {
  final Rect snappedRect;
  final List<SnapGuideLine> activeGuides;

  const SnapResult({
    required this.snappedRect,
    required this.activeGuides,
  });
}

class SnappingEngine {
  static const double defaultSnapThreshold = 8.0; // in project coordinates

  static SnapResult computeSnap({
    required Rect targetRect,
    required List<NodeBoundsInfo> siblingBounds,
    required String selectedNodeId,
    required double projectWidth,
    required double projectHeight,
    double threshold = defaultSnapThreshold,
    bool snapX = true,
    bool snapY = true,
  }) {
    if (projectWidth <= 0 || projectHeight <= 0) {
      return SnapResult(snappedRect: targetRect, activeGuides: const []);
    }

    double deltaX = 0.0;
    double deltaY = 0.0;
    final List<SnapGuideLine> guides = [];

    // 1. Candidate X lines (vertical guides)
    if (snapX) {
      final List<_SnapCandidate> xCandidates = [
        _SnapCandidate(0.0, SnapKind.safeZone, '0px'),
        _SnapCandidate(projectWidth * 0.05, SnapKind.safeZone, 'Action Safe (5%)'),
        _SnapCandidate(projectWidth * 0.10, SnapKind.safeZone, 'Title Safe (10%)'),
        _SnapCandidate(projectWidth / 2.0, SnapKind.canvasCenter, 'Center (X)'),
        _SnapCandidate(projectWidth * 0.90, SnapKind.safeZone, 'Title Safe (90%)'),
        _SnapCandidate(projectWidth * 0.95, SnapKind.safeZone, 'Action Safe (95%)'),
        _SnapCandidate(projectWidth, SnapKind.safeZone, 'Width'),
      ];

      for (final sib in siblingBounds) {
        if (sib.nodeId == selectedNodeId) continue;
        xCandidates.add(_SnapCandidate(sib.x, SnapKind.sibling, sib.tag));
        xCandidates.add(_SnapCandidate(sib.x + sib.width / 2.0, SnapKind.sibling, '${sib.tag} center'));
        xCandidates.add(_SnapCandidate(sib.x + sib.width, SnapKind.sibling, sib.tag));
      }

      // Test Left, Center, and Right of targetRect
      double bestDistX = threshold;
      double chosenDeltaX = 0.0;
      SnapGuideLine? chosenGuideX;

      final testPointsX = [
        (targetRect.left, 'left'),
        (targetRect.center.dx, 'center'),
        (targetRect.right, 'right'),
      ];

      for (final (ptX, _) in testPointsX) {
        for (final cand in xCandidates) {
          final dist = (cand.position - ptX).abs();
          if (dist < bestDistX) {
            bestDistX = dist;
            chosenDeltaX = cand.position - ptX;
            chosenGuideX = SnapGuideLine(
              orientation: Axis.vertical,
              position: cand.position,
              kind: cand.kind,
              label: cand.label,
            );
          }
        }
      }

      if (chosenGuideX != null) {
        deltaX = chosenDeltaX;
        guides.add(chosenGuideX);
      }
    }

    // 2. Candidate Y lines (horizontal guides)
    if (snapY) {
      final List<_SnapCandidate> yCandidates = [
        _SnapCandidate(0.0, SnapKind.safeZone, '0px'),
        _SnapCandidate(projectHeight * 0.05, SnapKind.safeZone, 'Action Safe (5%)'),
        _SnapCandidate(projectHeight * 0.10, SnapKind.safeZone, 'Title Safe (10%)'),
        _SnapCandidate(projectHeight / 2.0, SnapKind.canvasCenter, 'Center (Y)'),
        _SnapCandidate(projectHeight * 0.90, SnapKind.safeZone, 'Title Safe (90%)'),
        _SnapCandidate(projectHeight * 0.95, SnapKind.safeZone, 'Action Safe (95%)'),
        _SnapCandidate(projectHeight, SnapKind.safeZone, 'Height'),
      ];

      for (final sib in siblingBounds) {
        if (sib.nodeId == selectedNodeId) continue;
        yCandidates.add(_SnapCandidate(sib.y, SnapKind.sibling, sib.tag));
        yCandidates.add(_SnapCandidate(sib.y + sib.height / 2.0, SnapKind.sibling, '${sib.tag} center'));
        yCandidates.add(_SnapCandidate(sib.y + sib.height, SnapKind.sibling, sib.tag));
      }

      // Test Top, Center, and Bottom of targetRect
      double bestDistY = threshold;
      double chosenDeltaY = 0.0;
      SnapGuideLine? chosenGuideY;

      final testPointsY = [
        (targetRect.top, 'top'),
        (targetRect.center.dy, 'center'),
        (targetRect.bottom, 'bottom'),
      ];

      for (final (ptY, _) in testPointsY) {
        for (final cand in yCandidates) {
          final dist = (cand.position - ptY).abs();
          if (dist < bestDistY) {
            bestDistY = dist;
            chosenDeltaY = cand.position - ptY;
            chosenGuideY = SnapGuideLine(
              orientation: Axis.horizontal,
              position: cand.position,
              kind: cand.kind,
              label: cand.label,
            );
          }
        }
      }

      if (chosenGuideY != null) {
        deltaY = chosenDeltaY;
        guides.add(chosenGuideY);
      }
    }

    final snapped = Rect.fromLTWH(
      targetRect.left + deltaX,
      targetRect.top + deltaY,
      targetRect.width,
      targetRect.height,
    );

    return SnapResult(snappedRect: snapped, activeGuides: guides);
  }
}

class _SnapCandidate {
  final double position;
  final SnapKind kind;
  final String label;

  const _SnapCandidate(this.position, this.kind, this.label);
}
