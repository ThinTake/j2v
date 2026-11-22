import 'dart:convert';
import 'dart:io';
import 'package:flutter/foundation.dart';

class ServicesConfig {
  bool overrideProjectConfig;
  String defaultTtsService;
  String supertonicEndpoint;
  int supertonicTimeout;
  String sarvamApiKey;
  String sarvamBaseUrl;
  String alignEndpoint;
  String alignMode;
  int alignTimeout;

  ServicesConfig({
    this.overrideProjectConfig = true,
    this.defaultTtsService = 'supertonic',
    this.supertonicEndpoint = 'http://127.0.0.1:7788/v1',
    this.supertonicTimeout = 30,
    this.sarvamApiKey = '',
    this.sarvamBaseUrl = 'https://api.sarvam.ai',
    this.alignEndpoint = 'http://127.0.0.1:7799/align',
    this.alignMode = 'auto',
    this.alignTimeout = 60,
  });

  factory ServicesConfig.defaults() => ServicesConfig();

  factory ServicesConfig.fromMap(Map<String, dynamic> map) {
    final tts = map['tts'] as Map<String, dynamic>? ?? {};
    final services = tts['services'] as Map<String, dynamic>? ?? {};
    final local = services['supertonic-local'] as Map<String, dynamic>? ?? {};
    // Legacy shape fallback (pre-refactor studio_services.json files).
    final legacySupertonic = tts['supertonic'] as Map<String, dynamic>? ?? {};
    final legacySarvam = tts['sarvam'] as Map<String, dynamic>? ?? {};
    final sarvam = services['sarvam'] as Map<String, dynamic>? ?? {};
    final align = (tts['align'] as Map<String, dynamic>?) ??
        (map['align'] as Map<String, dynamic>?) ??
        {};

    var defaultModel = tts['defaultModel'] as String? ?? '';
    if (defaultModel.isEmpty) {
      final legacy = tts['defaultService'] as String? ?? 'supertonic';
      defaultModel = legacy == 'sarvam'
          ? 'sarvam:bulbul:v4-flash'
          : 'supertonic-local:supertonic-3';
    }
    final defaultTtsService =
        defaultModel.startsWith('sarvam:') ? 'sarvam' : 'supertonic';

    return ServicesConfig(
      overrideProjectConfig: map['overrideProjectConfig'] as bool? ?? true,
      defaultTtsService: defaultTtsService,
      supertonicEndpoint: local['baseUrl'] as String? ??
          legacySupertonic['endpoint'] as String? ??
          'http://127.0.0.1:7788/v1',
      supertonicTimeout: (local['timeoutMs'] as num?)?.toInt() ??
          (legacySupertonic['timeout'] as num?)?.toInt() ??
          30,
      sarvamApiKey: sarvam['apiKey'] as String? ??
          legacySarvam['apiKey'] as String? ??
          '',
      sarvamBaseUrl: sarvam['baseUrl'] as String? ??
          legacySarvam['baseUrl'] as String? ??
          'https://api.sarvam.ai',
      alignEndpoint: align['endpoint'] as String? ??
          'http://127.0.0.1:7799/align',
      alignMode: align['mode'] as String? ??
          map['alignMode'] as String? ??
          'auto',
      alignTimeout: (align['timeoutSecs'] as num?)?.toInt() ?? 60,
    );
  }

  Map<String, dynamic> toMap() {
    return {
      'overrideProjectConfig': overrideProjectConfig,
      'alignMode': alignMode,
      'tts': {
        'defaultModel': defaultTtsService == 'sarvam'
            ? 'sarvam:bulbul:v4-flash'
            : 'supertonic-local:supertonic-3',
        'services': {
          'supertonic-local': {
            'kind': 'openaiCompatible',
            'enabled': true,
            'baseUrl': supertonicEndpoint.trim(),
            'timeoutMs': supertonicTimeout,
            'defaultModel': 'supertonic-3',
          },
          if (sarvamApiKey.trim().isNotEmpty || sarvamBaseUrl.trim().isNotEmpty)
            'sarvam': {
              'kind': 'sarvam',
              'enabled': true,
              if (sarvamApiKey.trim().isNotEmpty) 'apiKey': sarvamApiKey.trim(),
              if (sarvamBaseUrl.trim().isNotEmpty) 'baseUrl': sarvamBaseUrl.trim(),
              'apiKeyEnv': 'SARVAM_API_KEY',
              'defaultModel': 'bulbul:v4-flash',
            },
        },
        'align': {
          'endpoint': alignEndpoint.trim(),
          'mode': alignMode,
          'timeoutSecs': alignTimeout,
        },
      },
    };
  }

  String toJsonString() => jsonEncode(toMap());

  ServicesConfig copyWith({
    bool? overrideProjectConfig,
    String? defaultTtsService,
    String? supertonicEndpoint,
    int? supertonicTimeout,
    String? sarvamApiKey,
    String? sarvamBaseUrl,
    String? alignEndpoint,
    String? alignMode,
    int? alignTimeout,
  }) {
    return ServicesConfig(
      overrideProjectConfig:
          overrideProjectConfig ?? this.overrideProjectConfig,
      defaultTtsService: defaultTtsService ?? this.defaultTtsService,
      supertonicEndpoint: supertonicEndpoint ?? this.supertonicEndpoint,
      supertonicTimeout: supertonicTimeout ?? this.supertonicTimeout,
      sarvamApiKey: sarvamApiKey ?? this.sarvamApiKey,
      sarvamBaseUrl: sarvamBaseUrl ?? this.sarvamBaseUrl,
      alignEndpoint: alignEndpoint ?? this.alignEndpoint,
      alignMode: alignMode ?? this.alignMode,
      alignTimeout: alignTimeout ?? this.alignTimeout,
    );
  }

  static Future<File> _getConfigFile() async {
    String dirPath;
    if (Platform.isWindows) {
      final appData =
          Platform.environment['APPDATA'] ?? r'C:\Users\Default\AppData\Roaming';
      dirPath = '$appData\\j2v';
    } else {
      final home = Platform.environment['HOME'] ?? '.';
      dirPath = '$home/.j2v';
    }
    final dir = Directory(dirPath);
    if (!dir.existsSync()) {
      dir.createSync(recursive: true);
    }
    return File('$dirPath/studio_services.json');
  }

  Future<void> saveToDisk() async {
    try {
      final file = await _getConfigFile();
      await file.writeAsString(jsonEncode(toMap()), flush: true);
    } catch (e) {
      debugPrint('Failed to save services config: $e');
    }
  }

  static Future<ServicesConfig> loadFromDisk() async {
    try {
      final file = await _getConfigFile();
      if (await file.exists()) {
        final content = await file.readAsString();
        final map = jsonDecode(content) as Map<String, dynamic>;
        return ServicesConfig.fromMap(map);
      }
    } catch (e) {
      debugPrint('Failed to load services config: $e');
    }
    return ServicesConfig.defaults();
  }

  /// Probes whether a given HTTP URL or host:port endpoint is reachable via socket.
  static Future<bool> testEndpoint(String urlString) async {
    try {
      final uri = Uri.parse(urlString.trim());
      final host = uri.host.isNotEmpty ? uri.host : '127.0.0.1';
      final port = uri.hasPort
          ? uri.port
          : (uri.scheme == 'https' ? 443 : 80);
      final socket = await Socket.connect(
        host,
        port,
        timeout: const Duration(milliseconds: 700),
      );
      socket.destroy();
      return true;
    } catch (_) {
      return false;
    }
  }
}
