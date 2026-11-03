import 'dart:convert';
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/assets/asset_palette_view.dart';
import 'package:j2v_studio/src/bridge/j2v_bridge.dart';
import 'package:j2v_studio/src/canvas/video_canvas.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Phase 5 Model & Serialization Tests', () {
    test('ProjectAssetInfo deserializes properly from JSON', () {
      final jsonMap = {
        'name': 'logo.png',
        'relativePath': 'assets/images/logo.png',
        'absolutePath': 'C:/projects/my-video/assets/images/logo.png',
        'assetType': 'image',
        'sizeBytes': 1048576,
        'extension': 'png',
      };

      final asset = ProjectAssetInfo.fromJson(jsonMap);
      expect(asset.name, 'logo.png');
      expect(asset.relativePath, 'assets/images/logo.png');
      expect(asset.absolutePath, 'C:/projects/my-video/assets/images/logo.png');
      expect(asset.assetType, 'image');
      expect(asset.sizeBytes, 1048576);
      expect(asset.extension, 'png');
      expect(asset.formattedSize, '1.0 MB');
    });

    test('ProjectTemplateInfo deserializes properly from JSON', () {
      final jsonMap = {
        'tag': 'ui-card',
        'description': 'A high-contrast Glassmorphic card component',
        'params': ['title', 'subtitle', 'badge'],
        'sourcePath': 'templates/ui_card.json',
      };

      final template = ProjectTemplateInfo.fromJson(jsonMap);
      expect(template.tag, 'ui-card');
      expect(template.description, 'A high-contrast Glassmorphic card component');
      expect(template.params, ['title', 'subtitle', 'badge']);
      expect(template.sourcePath, 'templates/ui_card.json');
    });

    test('PaletteItemPayload round-trip serialization', () {
      const payload = PaletteItemPayload(
        kind: 'component',
        tag: 'chart',
        name: 'Bar Chart',
        defaultAttrs: {'chartType': 'bar', 'title': 'Revenue Growth'},
        defaultStyle: {'width': '800px', 'height': '500px'},
        defaultContent: null,
      );

      final json = payload.toJson();
      final revived = PaletteItemPayload.fromJson(json);

      expect(revived.kind, 'component');
      expect(revived.tag, 'chart');
      expect(revived.name, 'Bar Chart');
      expect(revived.defaultAttrs['chartType'], 'bar');
      expect(revived.defaultStyle['width'], '800px');
    });

    test('Built-in component library contains all required rich primitives', () {
      final tags = kBuiltInComponents.map((c) => c.tag).toSet();
      expect(tags.contains('text'), isTrue);
      expect(tags.contains('div'), isTrue);
      expect(tags.contains('image'), isTrue);
      expect(tags.contains('card'), isTrue);
      expect(tags.contains('chart'), isTrue);
      expect(tags.contains('rich-code'), isTrue);
      expect(tags.contains('terminal'), isTrue);
      expect(tags.contains('callout'), isTrue);
      expect(tags.contains('compare'), isTrue);
      expect(tags.contains('qrcode'), isTrue);
      expect(tags.contains('progress'), isTrue);
      expect(tags.contains('counter'), isTrue);
    });
  });

  group('Phase 5 AssetPaletteView Widget Tests', () {
    testWidgets('AssetPaletteView renders tab switcher and switches tabs', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 320,
              height: 600,
              child: AssetPaletteView(
                session: null,
                onInsertItem: (payload, px, py) {},
                onRefresh: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Verify the three tabs exist
      expect(find.text('Assets'), findsOneWidget);
      expect(find.text('Built-in'), findsOneWidget);
      expect(find.text('Templates'), findsOneWidget);

      // Default tab is Media Assets empty state
      expect(find.text('No Media Assets Found'), findsOneWidget);

      // Switch to Built-in tab
      await tester.tap(find.text('Built-in'));
      await tester.pumpAndSettle();

      // Should display built-in components like Heading / Text, Container, Chart, etc.
      expect(find.text('Heading / Text'), findsOneWidget);
      expect(find.text('Container (Div)'), findsOneWidget);
      expect(find.text('Data Visualizer'), findsOneWidget);

      // Switch to Templates tab
      await tester.tap(find.text('Templates'));
      await tester.pumpAndSettle();

      // Without a session, it displays empty template message
      expect(find.text('No Custom Templates Defined'), findsOneWidget);
    });

    testWidgets('AssetPaletteView filters built-in components via search', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 320,
              height: 600,
              child: AssetPaletteView(
                session: null,
                onInsertItem: (payload, px, py) {},
                onRefresh: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Switch to Built-in tab
      await tester.tap(find.text('Built-in'));
      await tester.pumpAndSettle();

      // Enter search query "qr"
      final searchField = find.byType(TextField);
      expect(searchField, findsOneWidget);
      await tester.enterText(searchField, 'qr');
      await tester.pumpAndSettle();

      // QR Code component should be found, but Data Visualizer (Chart) should be filtered out
      expect(find.text('Brand QR Code'), findsOneWidget);
      expect(find.text('Data Visualizer'), findsNothing);
    });

    testWidgets('AssetPaletteView fires onInsertItem callback when clicking Add button', (tester) async {
      PaletteItemPayload? insertedPayload;
      double? insertedX;
      double? insertedY;

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SizedBox(
              width: 350,
              height: 700,
              child: AssetPaletteView(
                session: null,
                onInsertItem: (payload, px, py) {
                  insertedPayload = payload;
                  insertedX = px;
                  insertedY = py;
                },
                onRefresh: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Switch to Built-in tab
      await tester.tap(find.text('Built-in'));
      await tester.pumpAndSettle();

      // Find first add button and tap it
      final addButtons = find.byIcon(Icons.add_circle_outline_rounded);
      expect(addButtons, findsWidgets);
      await tester.tap(addButtons.first);
      await tester.pumpAndSettle();

      expect(insertedPayload, isNotNull);
      expect(insertedPayload!.tag, 'text');
      expect(insertedPayload!.kind, 'component');
    });
  });

  group('Phase 5 VideoCanvas Drag & Drop Tests', () {
    testWidgets('VideoCanvas accepts dropped PaletteItemPayload and computes canvas coordinates', (tester) async {
      PaletteItemPayload? droppedPayload;
      double? dropPx;
      double? dropPy;

      // Create a test frame image
      final recorder = ui.PictureRecorder();
      final canvas = Canvas(recorder);
      canvas.drawRect(const Rect.fromLTWH(0, 0, 1920, 1080), Paint()..color = Colors.black);
      final testImage = await recorder.endRecording().toImage(1920, 1080);

      tester.view.physicalSize = const Size(1920, 1080);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 960,
                height: 540,
                child: VideoCanvas(
                  image: testImage,
                  projectWidth: 1920,
                  projectHeight: 1080,
                  onOpenProject: () {},
                  transformationController: TransformationController(),
                  onItemDropped: (payload, px, py) {
                    droppedPayload = payload;
                    dropPx = px;
                    dropPy = py;
                  },
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Verify DragTarget is present
      final dragTargetFinder = find.byType(DragTarget<PaletteItemPayload>);
      expect(dragTargetFinder, findsOneWidget);

      // Simulate dropping a component payload into the center of the canvas
      const testPayload = PaletteItemPayload(
        kind: 'component',
        tag: 'rich-code',
        name: 'Code Snippet',
        defaultAttrs: {'language': 'rust'},
      );

      final dragTargetWidget = tester.widget<DragTarget<PaletteItemPayload>>(dragTargetFinder);
      // Directly invoke onAcceptWithDetails
      dragTargetWidget.onAcceptWithDetails?.call(
        DragTargetDetails<PaletteItemPayload>(
          data: testPayload,
          offset: const Offset(480, 270),
        ),
      );
      await tester.pumpAndSettle();

      expect(droppedPayload, isNotNull);
      expect(droppedPayload!.tag, 'rich-code');
      expect(droppedPayload!.defaultAttrs['language'], 'rust');
      // Drop coordinates should be mapped to the project scale
      expect(dropPx, isNotNull);
      expect(dropPy, isNotNull);
    });
  });
}
