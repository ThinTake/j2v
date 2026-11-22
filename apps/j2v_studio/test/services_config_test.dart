import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:j2v_studio/src/services/services_config.dart';

void main() {
  test('ServicesConfig defaults produce expected JSON options', () {
    final cfg = ServicesConfig.defaults();
    expect(cfg.overrideProjectConfig, isTrue);
    expect(cfg.defaultTtsService, equals('supertonic'));
    expect(cfg.supertonicEndpoint, equals('http://127.0.0.1:7788/v1'));
    expect(cfg.alignEndpoint, equals('http://127.0.0.1:7799/align'));
    expect(cfg.alignMode, equals('auto'));

    final jsonStr = cfg.toJsonString();
    final map = jsonDecode(jsonStr) as Map<String, dynamic>;
    expect(map['overrideProjectConfig'], isTrue);
    expect(map['alignMode'], equals('auto'));
    expect(map['tts']['defaultModel'], equals('supertonic-local:supertonic-3'));
    expect(map['tts']['services']['supertonic-local']['baseUrl'],
        equals('http://127.0.0.1:7788/v1'));
    expect(map['tts']['align']['endpoint'], equals('http://127.0.0.1:7799/align'));
  });

  test('ServicesConfig roundtrip serialization works', () {
    final original = ServicesConfig(
      overrideProjectConfig: false,
      defaultTtsService: 'sarvam',
      supertonicEndpoint: 'http://custom:7788/v1',
      supertonicTimeout: 45,
      sarvamApiKey: 'test_key',
      sarvamBaseUrl: 'https://api.sarvam.ai',
      alignEndpoint: 'http://custom:7799/align',
      alignMode: 'estimate',
      alignTimeout: 90,
    );

    final map = original.toMap();
    final restored = ServicesConfig.fromMap(map);

    expect(restored.overrideProjectConfig, isFalse);
    expect(restored.defaultTtsService, equals('sarvam'));
    expect(restored.supertonicEndpoint, equals('http://custom:7788/v1'));
    expect(restored.supertonicTimeout, equals(45));
    expect(restored.sarvamApiKey, equals('test_key'));
    expect(restored.sarvamBaseUrl, equals('https://api.sarvam.ai'));
    expect(restored.alignEndpoint, equals('http://custom:7799/align'));
    expect(restored.alignMode, equals('estimate'));
    expect(restored.alignTimeout, equals(90));
  });

  test('ServicesConfig reads legacy pre-refactor maps', () {
    final restored = ServicesConfig.fromMap({
      'tts': {
        'defaultService': 'sarvam',
        'supertonic': {'endpoint': 'http://legacy:7788/v1/tts'},
        'sarvam': {'apiKey': 'legacy_key'},
      },
    });
    expect(restored.defaultTtsService, equals('sarvam'));
    expect(restored.supertonicEndpoint, equals('http://legacy:7788/v1/tts'));
    expect(restored.sarvamApiKey, equals('legacy_key'));
  });
}
