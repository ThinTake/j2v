import 'package:flutter/material.dart';
import 'services_config.dart';

class ServicesDialog extends StatefulWidget {
  final ServicesConfig currentConfig;

  const ServicesDialog({super.key, required this.currentConfig});

  static Future<ServicesConfig?> show(
    BuildContext context,
    ServicesConfig config,
  ) {
    return showDialog<ServicesConfig>(
      context: context,
      builder: (ctx) => ServicesDialog(currentConfig: config),
    );
  }

  @override
  State<ServicesDialog> createState() => _ServicesDialogState();
}

class _ServicesDialogState extends State<ServicesDialog> {
  late bool _overrideProjectConfig;
  late String _defaultTtsService;
  late TextEditingController _supertonicEndpointController;
  late TextEditingController _alignEndpointController;
  late TextEditingController _sarvamApiKeyController;
  late TextEditingController _sarvamBaseUrlController;
  late String _alignMode;
  bool _obscureSarvamKey = true;

  bool _isTestingSupertonic = false;
  bool? _supertonicOnline;

  bool _isTestingAligner = false;
  bool? _alignerOnline;

  @override
  void initState() {
    super.initState();
    _overrideProjectConfig = widget.currentConfig.overrideProjectConfig;
    _defaultTtsService = widget.currentConfig.defaultTtsService;
    _supertonicEndpointController = TextEditingController(
      text: widget.currentConfig.supertonicEndpoint,
    );
    _alignEndpointController = TextEditingController(
      text: widget.currentConfig.alignEndpoint,
    );
    _sarvamApiKeyController = TextEditingController(
      text: widget.currentConfig.sarvamApiKey,
    );
    _sarvamBaseUrlController = TextEditingController(
      text: widget.currentConfig.sarvamBaseUrl,
    );
    _alignMode = widget.currentConfig.alignMode;

    _checkInitialEndpoints();
  }

  void _checkInitialEndpoints() {
    _testSupertonic();
    _testAligner();
  }

  Future<void> _testSupertonic() async {
    setState(() {
      _isTestingSupertonic = true;
    });
    final ok = await ServicesConfig.testEndpoint(_supertonicEndpointController.text);
    if (mounted) {
      setState(() {
        _isTestingSupertonic = false;
        _supertonicOnline = ok;
      });
    }
  }

  Future<void> _testAligner() async {
    setState(() {
      _isTestingAligner = true;
    });
    final ok = await ServicesConfig.testEndpoint(_alignEndpointController.text);
    if (mounted) {
      setState(() {
        _isTestingAligner = false;
        _alignerOnline = ok;
      });
    }
  }

  @override
  void dispose() {
    _supertonicEndpointController.dispose();
    _alignEndpointController.dispose();
    _sarvamApiKeyController.dispose();
    _sarvamBaseUrlController.dispose();
    super.dispose();
  }

  void _resetToDefaults() {
    setState(() {
      _overrideProjectConfig = true;
      _defaultTtsService = 'supertonic';
      _supertonicEndpointController.text = 'http://127.0.0.1:7788/v1/tts';
      _alignEndpointController.text = 'http://127.0.0.1:7799/align';
      _sarvamApiKeyController.text = '';
      _sarvamBaseUrlController.text = 'https://api.sarvam.ai';
      _alignMode = 'auto';
    });
    _checkInitialEndpoints();
  }

  void _saveAndApply() {
    final updated = widget.currentConfig.copyWith(
      overrideProjectConfig: _overrideProjectConfig,
      defaultTtsService: _defaultTtsService,
      supertonicEndpoint: _supertonicEndpointController.text.trim(),
      alignEndpoint: _alignEndpointController.text.trim(),
      sarvamApiKey: _sarvamApiKeyController.text.trim(),
      sarvamBaseUrl: _sarvamBaseUrlController.text.trim(),
      alignMode: _alignMode,
    );
    updated.saveToDisk();
    Navigator.of(context).pop(updated);
  }

  Widget _buildStatusBadge(bool? online, bool isTesting, VoidCallback onRetry) {
    if (isTesting) {
      return const SizedBox(
        width: 14,
        height: 14,
        child: CircularProgressIndicator(
          strokeWidth: 2,
          color: Color(0xFF00E5FF),
        ),
      );
    }
    if (online == null) return const SizedBox.shrink();

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          width: 8,
          height: 8,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: online ? const Color(0xFF10B981) : const Color(0xFFEF4444),
            boxShadow: [
              BoxShadow(
                color: (online
                        ? const Color(0xFF10B981)
                        : const Color(0xFFEF4444))
                    .withValues(alpha: 0.6),
                blurRadius: 6,
              ),
            ],
          ),
        ),
        const SizedBox(width: 6),
        Text(
          online ? 'Online' : 'Offline',
          style: TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.bold,
            color: online ? const Color(0xFF10B981) : const Color(0xFFEF4444),
          ),
        ),
        const SizedBox(width: 6),
        IconButton(
          icon: const Icon(Icons.refresh_rounded, size: 14),
          padding: EdgeInsets.zero,
          constraints: const BoxConstraints(),
          tooltip: 'Retest endpoint',
          color: const Color(0xFF7F8796),
          onPressed: onRetry,
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    return Dialog(
      backgroundColor: const Color(0xFF16181D),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: const BorderSide(color: Color(0xFF2E333D), width: 1.5),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620, maxHeight: 760),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // Title Header
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 20, 16, 16),
              child: Row(
                children: [
                  Container(
                    padding: const EdgeInsets.all(8),
                    decoration: BoxDecoration(
                      color: const Color(0xFF222731),
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: const Icon(
                      Icons.cloud_sync_rounded,
                      color: Color(0xFF00E5FF),
                      size: 22,
                    ),
                  ),
                  const SizedBox(width: 14),
                  const Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Services & Project Overrides',
                          style: TextStyle(
                            fontSize: 18,
                            fontWeight: FontWeight.bold,
                            color: Colors.white,
                          ),
                        ),
                        SizedBox(height: 2),
                        Text(
                          'Configure TTS & Forced Aligner endpoints for video preview & rendering',
                          style: TextStyle(
                            fontSize: 12,
                            color: Color(0xFF9EA3AE),
                          ),
                        ),
                      ],
                    ),
                  ),
                  IconButton(
                    icon: const Icon(Icons.close_rounded,
                        color: Color(0xFF7F8796)),
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
            ),
            const Divider(color: Color(0xFF2E333D), height: 1),

            // Scrollable Content
            Flexible(
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(24),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    // Master Override Toggle Card
                    Container(
                      padding: const EdgeInsets.all(16),
                      decoration: BoxDecoration(
                        color: _overrideProjectConfig
                            ? const Color(0xFF132238)
                            : const Color(0xFF1E222A),
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(
                          color: _overrideProjectConfig
                              ? const Color(0xFF2979FF)
                              : const Color(0xFF2E333D),
                          width: 1.5,
                        ),
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Icon(
                            Icons.tune_rounded,
                            color: Color(0xFF00E5FF),
                            size: 24,
                          ),
                          const SizedBox(width: 14),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                const Text(
                                  'Override Project Configuration',
                                  style: TextStyle(
                                    fontSize: 14,
                                    fontWeight: FontWeight.bold,
                                    color: Colors.white,
                                  ),
                                ),
                                const SizedBox(height: 4),
                                const Text(
                                  'When enabled, the custom endpoints and settings below take precedence over any "tts" or "meta.tts" defined inside the project (e.g. Docker hostnames like http://supertonic:7788 or http://aligner:7799).',
                                  style: TextStyle(
                                    fontSize: 12,
                                    color: Color(0xFF9EA3AE),
                                    height: 1.4,
                                  ),
                                ),
                              ],
                            ),
                          ),
                          Switch(
                            value: _overrideProjectConfig,
                            activeColor: const Color(0xFF00E5FF),
                            activeTrackColor: const Color(0xFF0D47A1),
                            onChanged: (val) {
                              setState(() {
                                _overrideProjectConfig = val;
                              });
                            },
                          ),
                        ],
                      ),
                    ),

                    const SizedBox(height: 24),

                    // Section 1: Voiceover & Speech (TTS)
                    const Row(
                      children: [
                        Icon(Icons.record_voice_over_rounded,
                            size: 18, color: Color(0xFFBAC0CD)),
                        SizedBox(width: 8),
                        Text(
                          'Speech Synthesis (TTS)',
                          style: TextStyle(
                            fontSize: 15,
                            fontWeight: FontWeight.bold,
                            color: Color(0xFFBAC0CD),
                            letterSpacing: 0.3,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),

                    // Default TTS Provider Dropdown
                    Container(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 14, vertical: 4),
                      decoration: BoxDecoration(
                        color: const Color(0xFF1E222A),
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(color: const Color(0xFF2E333D)),
                      ),
                      child: Row(
                        children: [
                          const Text(
                            'Default Service:',
                            style: TextStyle(
                              fontSize: 13,
                              color: Color(0xFF9EA3AE),
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: DropdownButtonHideUnderline(
                              child: DropdownButton<String>(
                                value: _defaultTtsService,
                                dropdownColor: const Color(0xFF222731),
                                style: const TextStyle(
                                  color: Colors.white,
                                  fontSize: 13,
                                  fontWeight: FontWeight.w600,
                                ),
                                items: const [
                                  DropdownMenuItem(
                                    value: 'supertonic',
                                    child: Text(
                                        'Supertonic (Local Neural Synthesis)'),
                                  ),
                                  DropdownMenuItem(
                                    value: 'sarvam',
                                    child: Text('Sarvam AI (Indic Cloud TTS)'),
                                  ),
                                ],
                                onChanged: (val) {
                                  if (val != null) {
                                    setState(() {
                                      _defaultTtsService = val;
                                    });
                                  }
                                },
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),

                    const SizedBox(height: 14),

                    // Supertonic Endpoint Field
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            const Text(
                              'Supertonic Endpoint URL',
                              style: TextStyle(
                                fontSize: 13,
                                color: Color(0xFF9EA3AE),
                              ),
                            ),
                            _buildStatusBadge(
                              _supertonicOnline,
                              _isTestingSupertonic,
                              _testSupertonic,
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        TextField(
                          controller: _supertonicEndpointController,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 13,
                            fontFamily: 'monospace',
                          ),
                          decoration: InputDecoration(
                            hintText: 'http://127.0.0.1:7788/v1/tts',
                            hintStyle: const TextStyle(color: Color(0xFF555B68)),
                            filled: true,
                            fillColor: const Color(0xFF1E222A),
                            contentPadding: const EdgeInsets.symmetric(
                                horizontal: 14, vertical: 12),
                            border: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF2E333D)),
                            ),
                            enabledBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF2E333D)),
                            ),
                            focusedBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF00E5FF)),
                            ),
                          ),
                          onChanged: (_) => _testSupertonic(),
                        ),
                      ],
                    ),

                    if (_defaultTtsService == 'sarvam') ...[
                      const SizedBox(height: 14),
                      // Sarvam API Key
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Sarvam AI API Key',
                            style: TextStyle(
                              fontSize: 13,
                              color: Color(0xFF9EA3AE),
                            ),
                          ),
                          const SizedBox(height: 6),
                          TextField(
                            controller: _sarvamApiKeyController,
                            obscureText: _obscureSarvamKey,
                            style: const TextStyle(
                              color: Colors.white,
                              fontSize: 13,
                              fontFamily: 'monospace',
                            ),
                            decoration: InputDecoration(
                              hintText: 'Enter Sarvam API key or leave empty for env',
                              hintStyle:
                                  const TextStyle(color: Color(0xFF555B68)),
                              filled: true,
                              fillColor: const Color(0xFF1E222A),
                              contentPadding: const EdgeInsets.symmetric(
                                  horizontal: 14, vertical: 12),
                              suffixIcon: IconButton(
                                icon: Icon(
                                  _obscureSarvamKey
                                      ? Icons.visibility_off_rounded
                                      : Icons.visibility_rounded,
                                  size: 18,
                                  color: const Color(0xFF7F8796),
                                ),
                                onPressed: () {
                                  setState(() {
                                    _obscureSarvamKey = !_obscureSarvamKey;
                                  });
                                },
                              ),
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF2E333D)),
                              ),
                              enabledBorder: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF2E333D)),
                              ),
                              focusedBorder: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF00E5FF)),
                              ),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 14),
                      // Sarvam Base URL
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Sarvam Base URL',
                            style: TextStyle(
                              fontSize: 13,
                              color: Color(0xFF9EA3AE),
                            ),
                          ),
                          const SizedBox(height: 6),
                          TextField(
                            controller: _sarvamBaseUrlController,
                            style: const TextStyle(
                              color: Colors.white,
                              fontSize: 13,
                              fontFamily: 'monospace',
                            ),
                            decoration: InputDecoration(
                              hintText: 'https://api.sarvam.ai',
                              hintStyle:
                                  const TextStyle(color: Color(0xFF555B68)),
                              filled: true,
                              fillColor: const Color(0xFF1E222A),
                              contentPadding: const EdgeInsets.symmetric(
                                  horizontal: 14, vertical: 12),
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF2E333D)),
                              ),
                              enabledBorder: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF2E333D)),
                              ),
                              focusedBorder: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide:
                                    const BorderSide(color: Color(0xFF00E5FF)),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],

                    const SizedBox(height: 28),

                    // Section 2: Forced Alignment
                    const Row(
                      children: [
                        Icon(Icons.sync_alt_rounded,
                            size: 18, color: Color(0xFFBAC0CD)),
                        SizedBox(width: 8),
                        Text(
                          'Forced Alignment (Speech Word Timings)',
                          style: TextStyle(
                            fontSize: 15,
                            fontWeight: FontWeight.bold,
                            color: Color(0xFFBAC0CD),
                            letterSpacing: 0.3,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 12),

                    // Aligner Endpoint Field
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            const Text(
                              'Aligner Endpoint URL',
                              style: TextStyle(
                                fontSize: 13,
                                color: Color(0xFF9EA3AE),
                              ),
                            ),
                            _buildStatusBadge(
                              _alignerOnline,
                              _isTestingAligner,
                              _testAligner,
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        TextField(
                          controller: _alignEndpointController,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 13,
                            fontFamily: 'monospace',
                          ),
                          decoration: InputDecoration(
                            hintText: 'http://127.0.0.1:7799/align',
                            hintStyle: const TextStyle(color: Color(0xFF555B68)),
                            filled: true,
                            fillColor: const Color(0xFF1E222A),
                            contentPadding: const EdgeInsets.symmetric(
                                horizontal: 14, vertical: 12),
                            border: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF2E333D)),
                            ),
                            enabledBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF2E333D)),
                            ),
                            focusedBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(8),
                              borderSide:
                                  const BorderSide(color: Color(0xFF00E5FF)),
                            ),
                          ),
                          onChanged: (_) => _testAligner(),
                        ),
                      ],
                    ),

                    const SizedBox(height: 14),

                    // Alignment Mode Dropdown
                    Container(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 14, vertical: 4),
                      decoration: BoxDecoration(
                        color: const Color(0xFF1E222A),
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(color: const Color(0xFF2E333D)),
                      ),
                      child: Row(
                        children: [
                          const Text(
                            'Alignment Mode:',
                            style: TextStyle(
                              fontSize: 13,
                              color: Color(0xFF9EA3AE),
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: DropdownButtonHideUnderline(
                              child: DropdownButton<String>(
                                value: _alignMode,
                                dropdownColor: const Color(0xFF222731),
                                style: const TextStyle(
                                  color: Colors.white,
                                  fontSize: 13,
                                  fontWeight: FontWeight.w600,
                                ),
                                items: const [
                                  DropdownMenuItem(
                                    value: 'auto',
                                    child: Text(
                                        'Auto (Align when @word: refs exist)'),
                                  ),
                                  DropdownMenuItem(
                                    value: 'estimate',
                                    child: Text(
                                        'Estimate (Offline fast estimation)'),
                                  ),
                                  DropdownMenuItem(
                                    value: 'forced',
                                    child: Text(
                                        'Forced (Require aligner service)'),
                                  ),
                                  DropdownMenuItem(
                                    value: 'none',
                                    child: Text('None (Disable word timing)'),
                                  ),
                                ],
                                onChanged: (val) {
                                  if (val != null) {
                                    setState(() {
                                      _alignMode = val;
                                    });
                                  }
                                },
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),

            const Divider(color: Color(0xFF2E333D), height: 1),

            // Actions Footer
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
              child: Row(
                children: [
                  TextButton.icon(
                    onPressed: _resetToDefaults,
                    icon: const Icon(Icons.restore_rounded, size: 16),
                    label: const Text('Reset Defaults'),
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xFF9EA3AE),
                    ),
                  ),
                  const Spacer(),
                  OutlinedButton(
                    onPressed: () => Navigator.of(context).pop(),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: const Color(0xFFBAC0CD),
                      side: const BorderSide(color: Color(0xFF383E4C)),
                      padding: const EdgeInsets.symmetric(
                          horizontal: 16, vertical: 12),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(8),
                      ),
                    ),
                    child: const Text('Cancel'),
                  ),
                  const SizedBox(width: 12),
                  ElevatedButton.icon(
                    onPressed: _saveAndApply,
                    icon: const Icon(Icons.check_rounded, size: 16),
                    label: const Text('Save & Apply'),
                    style: ElevatedButton.styleFrom(
                      backgroundColor: const Color(0xFF2979FF),
                      foregroundColor: Colors.white,
                      padding: const EdgeInsets.symmetric(
                          horizontal: 20, vertical: 12),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(8),
                      ),
                      elevation: 2,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
