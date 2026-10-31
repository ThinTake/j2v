import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/main.dart';

void main() {
  testWidgets('J2vStudioApp launches and renders title', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1920, 1080);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    await tester.pumpWidget(const J2vStudioApp());
    expect(find.text('J2V STUDIO'), findsOneWidget);
    expect(find.text('Open Project'), findsOneWidget);
    expect(find.text('J2V Video Studio'), findsOneWidget);
  });
}
