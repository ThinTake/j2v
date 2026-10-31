import 'dart:ui' as ui;
import 'package:flutter/material.dart';

class VideoCanvas extends StatelessWidget {
  final ui.Image? image;
  final int projectWidth;
  final int projectHeight;
  final VoidCallback onOpenProject;
  final TransformationController transformationController;

  const VideoCanvas({
    super.key,
    required this.image,
    required this.projectWidth,
    required this.projectHeight,
    required this.onOpenProject,
    required this.transformationController,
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
                'Open a J2V project JSON to preview and inspect animations in real-time.',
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
            color: Colors.black,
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
            child: RawImage(
              image: image,
              fit: BoxFit.contain,
              filterQuality: FilterQuality.medium,
            ),
          ),
        ),
      ),
    );
  }
}
