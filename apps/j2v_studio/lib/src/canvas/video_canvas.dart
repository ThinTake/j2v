import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';
import 'selection_overlay_painter.dart';

class VideoCanvas extends StatelessWidget {
  final ui.Image? image;
  final int projectWidth;
  final int projectHeight;
  final VoidCallback onOpenProject;
  final TransformationController transformationController;
  final bool showCheckerboard;
  final NodeBoundsInfo? selectedBounds;
  final NodeBoundsInfo? hoveredBounds;
  final void Function(double projectX, double projectY)? onTapProjectPoint;
  final void Function(double projectX, double projectY)? onHoverProjectPoint;

  const VideoCanvas({
    super.key,
    required this.image,
    required this.projectWidth,
    required this.projectHeight,
    required this.onOpenProject,
    required this.transformationController,
    this.showCheckerboard = true,
    this.selectedBounds,
    this.hoveredBounds,
    this.onTapProjectPoint,
    this.onHoverProjectPoint,
  });

  @override
  Widget build(BuildContext context) {
    if (image == null) {
      return Center(
        child: Container(
          width: 500,
          padding: const EdgeInsets.all(40),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1D21),
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: const Color(0xFF2E333D), width: 1.5),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.4),
                blurRadius: 24,
                spreadRadius: 4,
              ),
            ],
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 72,
                height: 72,
                decoration: BoxDecoration(
                  gradient: const LinearGradient(
                    colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                  ),
                  borderRadius: BorderRadius.circular(20),
                ),
                child: const Icon(
                  Icons.movie_creation_outlined,
                  size: 38,
                  color: Colors.white,
                ),
              ),
              const SizedBox(height: 24),
              const Text(
                'J2V Video Studio',
                style: TextStyle(
                  fontSize: 22,
                  fontWeight: FontWeight.bold,
                  color: Colors.white,
                  letterSpacing: 0.5,
                ),
              ),
              const SizedBox(height: 10),
              const Text(
                'Open a J2V project JSON to preview, inspect, and arrange timeline animations.',
                textAlign: TextAlign.center,
                style: TextStyle(
                  fontSize: 14,
                  color: Color(0xFF9EA3AE),
                  height: 1.4,
                ),
              ),
              const SizedBox(height: 28),
              ElevatedButton.icon(
                onPressed: onOpenProject,
                icon: const Icon(Icons.folder_open_rounded, size: 20),
                label: const Text('Open Project JSON'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: const Color(0xFF2979FF),
                  foregroundColor: Colors.white,
                  padding:
                      const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(10),
                  ),
                  elevation: 2,
                ),
              ),
            ],
          ),
        ),
      );
    }

    final aspectRatio = projectWidth / projectHeight;

    return InteractiveViewer(
      transformationController: transformationController,
      boundaryMargin: const EdgeInsets.all(500.0),
      minScale: 0.05,
      maxScale: 6.0,
      child: Center(
        child: Container(
          decoration: BoxDecoration(
            color: const Color(0xFF14171D),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.6),
                blurRadius: 30,
                spreadRadius: 8,
              ),
            ],
            border: Border.all(color: const Color(0xFF2A2E38), width: 1),
          ),
          child: AspectRatio(
            aspectRatio: aspectRatio,
            child: ClipRect(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  return GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTapUp: (details) {
                      if (onTapProjectPoint != null &&
                          constraints.maxWidth > 0 &&
                          constraints.maxHeight > 0) {
                        final px = details.localPosition.dx /
                            constraints.maxWidth *
                            projectWidth;
                        final py = details.localPosition.dy /
                            constraints.maxHeight *
                            projectHeight;
                        onTapProjectPoint!(px, py);
                      }
                    },
                    child: MouseRegion(
                      onHover: (event) {
                        if (onHoverProjectPoint != null &&
                            constraints.maxWidth > 0 &&
                            constraints.maxHeight > 0) {
                          final px = event.localPosition.dx /
                              constraints.maxWidth *
                              projectWidth;
                          final py = event.localPosition.dy /
                              constraints.maxHeight *
                              projectHeight;
                          onHoverProjectPoint!(px, py);
                        }
                      },
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          if (showCheckerboard)
                            const CustomPaint(
                              painter: CheckerboardPainter(
                                squareSize: 20.0,
                                color1: Color(0xFF14171D),
                                color2: Color(0xFF202530),
                              ),
                            ),
                          RawImage(
                            image: image,
                            fit: BoxFit.contain,
                            filterQuality: FilterQuality.medium,
                          ),
                          CustomPaint(
                            painter: SelectionOverlayPainter(
                              selectedBounds: selectedBounds,
                              hoveredBounds: hoveredBounds,
                              projectWidth: projectWidth.toDouble(),
                              projectHeight: projectHeight.toDouble(),
                            ),
                          ),
                        ],
                      ),
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Paints an alternating checkerboard pattern to indicate transparent video alpha.
class CheckerboardPainter extends CustomPainter {
  final double squareSize;
  final Color color1;
  final Color color2;

  const CheckerboardPainter({
    this.squareSize = 20.0,
    this.color1 = const Color(0xFF14171D),
    this.color2 = const Color(0xFF202530),
  });

  @override
  void paint(Canvas canvas, Size size) {
    final paint1 = Paint()..color = color1;
    final paint2 = Paint()..color = color2;

    // Fill base with color1
    canvas.drawRect(Rect.fromLTWH(0, 0, size.width, size.height), paint1);

    final cols = (size.width / squareSize).ceil();
    final rows = (size.height / squareSize).ceil();

    final path = Path();
    for (int r = 0; r < rows; r++) {
      for (int c = 0; c < cols; c++) {
        if ((r + c) % 2 == 1) {
          path.addRect(Rect.fromLTWH(
            c * squareSize,
            r * squareSize,
            squareSize,
            squareSize,
          ));
        }
      }
    }
    canvas.drawPath(path, paint2);
  }

  @override
  bool shouldRepaint(covariant CheckerboardPainter oldDelegate) =>
      oldDelegate.squareSize != squareSize ||
      oldDelegate.color1 != color1 ||
      oldDelegate.color2 != color2;
}
