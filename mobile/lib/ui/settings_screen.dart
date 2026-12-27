import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../core/api.dart';
import '../core/config.dart';
import '../core/models.dart';
import '../secrets.dart';
import '../theme.dart';
import 'aurora.dart';
import 'glass.dart';

class SettingsScreen extends StatefulWidget {
  const SettingsScreen({super.key, required this.config});

  final Config config;

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  late final TextEditingController _server =
      TextEditingController(text: widget.config.server);
  late final TextEditingController _token =
      TextEditingController(text: widget.config.token);
  late final TextEditingController _model =
      TextEditingController(text: widget.config.model);

  bool _obscure = true;
  bool _checking = false;
  String? _checkError;
  HealthInfo? _health;
  bool _dirty = false;

  final TextEditingController _pairCode = TextEditingController();
  bool _pairing = false;
  String? _pairStatus;
  List<Map<String, dynamic>> _pairings = const [];

  Timer? _remoteTimer;

  @override
  void initState() {
    super.initState();
    for (final controller in [_server, _token, _model]) {
      controller.addListener(_markDirty);
    }
    _loadPairings();
    _remoteTimer = Timer.periodic(const Duration(seconds: 4), (_) => _pollRemote());
  }

  void _markDirty() {
    if (!_dirty) setState(() => _dirty = true);
  }

  @override
  void dispose() {
    _remoteTimer?.cancel();
    _server.dispose();
    _token.dispose();
    _model.dispose();
    _pairCode.dispose();
    super.dispose();
  }

  AtlasApi _api() => AtlasApi(baseUrl: normalizeServer(_server.text), token: _token.text.trim());

  Future<void> _loadPairings() async {
    try {
      final list = await _api().pairings();
      if (!mounted) return;
      setState(() => _pairings = list);
    } catch (_) {}
  }

  Future<void> _completePairing() async {
    final code = _pairCode.text.trim();
    if (code.length < 4) {
      setState(() => _pairStatus = 'Введите 6-значный код');
      return;
    }
    setState(() { _pairing = true; _pairStatus = null; });
    try {
      final res = await _api().pairingComplete(code, nickname: 'Телефон');
      if (!mounted) return;
      setState(() {
        _pairing = false;
        _pairStatus = 'Пара создана: ' + ((res['with'] as String?) ?? '');
        _pairCode.clear();
      });
      await _loadPairings();
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() { _pairing = false; _pairStatus = e.message; });
    }
  }

  Future<void> _deletePairing(String id) async {
    try {
      await _api().pairingDelete(id);
      await _loadPairings();
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() => _pairStatus = e.message);
    }
  }

  Future<void> _pushClipboard() async {
    final data = await Clipboard.getData('text/plain');
    final text = data?.text ?? '';
    if (text.trim().isEmpty) { setState(() => _pairStatus = 'Буфер обмена пуст'); return; }
    try {
      await _api().setClipboard(text);
      if (!mounted) return;
      setState(() => _pairStatus = 'Буфер обмена отправлен на сервер');
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() => _pairStatus = e.message);
    }
  }

  Future<void> _pullClipboard() async {
    try {
      final text = await _api().getClipboard();
      if (!mounted) return;
      await Clipboard.setData(ClipboardData(text: text));
      setState(() => _pairStatus = text.trim().isEmpty ? 'Буфер пуст' : 'Буфер обмена получен');
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() => _pairStatus = e.message);
    }
  }

  Future<void> _pollRemote() async {
    try {
      final cmds = await _api().remotePending();
      for (final cmd in cmds) {
        final id = (cmd['id'] as String?) ?? '';
        final tool = (cmd['tool'] as String?) ?? '';
        String result = '';
        String status = 'ok';
        if (tool == 'get_clipboard') {
          final data = await Clipboard.getData('text/plain');
          result = data?.text ?? '';
        } else if (tool == 'device_info') {
          result = 'Android device (Atlas mobile)';
        } else {
          status = 'error';
          result = 'Команда не поддерживается на телефоне: ' + tool;
        }
        await _api().remotePostResult(id, status: status, result: result);
      }
    } catch (_) {}
  }

  Future<void> _remoteSysInfo() async {
    if (_pairings.isEmpty) { setState(() => _pairStatus = 'Сначала создайте пару'); return; }
    final id = (_pairings.first['id'] as String?) ?? '';
    setState(() => _pairStatus = 'Запрос отправлен...');
    try {
      final res = await _api().remoteExec(id, 'system_info', {});
      final cmdId = (res['id'] as String?) ?? '';
      for (int i = 0; i < 15; i++) {
        await Future<void>.delayed(const Duration(seconds: 1));
        final r = await _api().remoteResult(cmdId);
        if (r['status'] != 'pending') {
          if (!mounted) return;
          setState(() => _pairStatus = (r['result'] as String?) ?? '');
          return;
        }
      }
      if (!mounted) return;
      setState(() => _pairStatus = 'Нет ответа от устройства');
    } on ApiException catch (e) {
      if (!mounted) return;
      setState(() => _pairStatus = e.message);
    }
  }

  Future<void> _check() async {
    FocusScope.of(context).unfocus();
    setState(() {
      _checking = true;
      _checkError = null;
      _health = null;
    });
    final api = AtlasApi(
      baseUrl: normalizeServer(_server.text),
      token: _token.text.trim(),
    );
    try {
      final health = await api.health(server: _server.text);
      if (!mounted) return;
      setState(() {
        _health = health;
        _checking = false;
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() {
        _checkError = error.message;
        _checking = false;
      });
    }
  }

  Future<void> _save() async {
    final token = _token.text.trim();
    if (token.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('РќСѓР¶РµРЅ API-С‚РѕРєРµРЅ', style: AtlasText.bodySoft),
        ),
      );
      return;
    }
    widget.config
      ..server = normalizeServer(_server.text)
      ..token = token
      ..model = _model.text.trim();
    await widget.config.save();
    if (!mounted) return;
    Navigator.pop(context, true);
  }

  void _reset() {
    setState(() {
      _server.text = Config.defaultServer;
      _token.text = kApiToken;
      _model.text = Config.defaultModel;
      _dirty = true;
      _health = null;
      _checkError = null;
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AtlasColors.bg,
      resizeToAvoidBottomInset: true,
      body: AuroraBackground(
        child: SafeArea(
          bottom: false,
          child: Column(
            children: [
              _header(context),
              Expanded(
                child: ListView(
                  padding: const EdgeInsets.fromLTRB(20, 8, 20, 24),
                  physics: const BouncingScrollPhysics(),
                  children: [
                    const SizedBox(height: 8),
                    const _SectionLabel('РџРћР”РљР›Р®Р§Р•РќРР•'),
                    const SizedBox(height: 12),
                    GlassPanel(
                      radius: 22,
                      padding: const EdgeInsets.all(6),
                      child: Column(
                        children: [
                          _Field(
                            label: 'РЎР•Р Р’Р•Р ',
                            hint: 'https://вЂ¦ts.net',
                            controller: _server,
                            keyboardType: TextInputType.url,
                            icon: Icons.public_rounded,
                          ),
                          Divider(height: 1, color: AtlasColors.lineSoft),
                          _Field(
                            label: 'API-РўРћРљР•Рќ',
                            hint: 'ATLAS_API_TOKEN',
                            controller: _token,
                            obscure: _obscure,
                            icon: Icons.key_rounded,
                            trailing: IconButton(
                              onPressed: () =>
                                  setState(() => _obscure = !_obscure),
                              tooltip: _obscure ? 'РџРѕРєР°Р·Р°С‚СЊ' : 'РЎРєСЂС‹С‚СЊ',
                              icon: Icon(
                                _obscure
                                    ? Icons.visibility_outlined
                                    : Icons.visibility_off_outlined,
                                size: 19,
                                color: AtlasColors.muted,
                              ),
                            ),
                          ),
                          Divider(height: 1, color: AtlasColors.lineSoft),
                          _Field(
                            label: 'РњРћР”Р•Р›Р¬',
                            hint: 'РїРѕ СѓРјРѕР»С‡Р°РЅРёСЋ СЃ СЃРµСЂРІРµСЂР°',
                            controller: _model,
                            icon: Icons.memory_rounded,
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        Icon(
                          _token.text.trim() == kApiToken
                              ? Icons.verified_rounded
                              : Icons.info_outline_rounded,
                          size: 13,
                          color: _token.text.trim() == kApiToken
                              ? AtlasColors.mint
                              : AtlasColors.muted,
                        ),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(
                            _token.text.trim() == kApiToken
                                ? 'РўРѕРєРµРЅ СѓР¶Рµ РІС€РёС‚ РІ СЃР±РѕСЂРєСѓ вЂ” РјРµРЅСЏС‚СЊ РЅРµ РЅСѓР¶РЅРѕ.'
                                : 'РўРѕРєРµРЅ С…СЂР°РЅРёС‚СЃСЏ С‚РѕР»СЊРєРѕ РЅР° СЌС‚РѕРј С‚РµР»РµС„РѕРЅРµ.',
                            style: AtlasText.monoSmall.copyWith(
                              color: _token.text.trim() == kApiToken
                                  ? AtlasColors.mint.withValues(alpha: 0.85)
                                  : AtlasColors.faint,
                              letterSpacing: 0.6,
                              height: 1.5,
                            ),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 22),
                    OutlineButton(
                      label: _checking ? 'РџР РћР’Р•Р РЇР®вЂ¦' : 'РџР РћР’Р•Р РРўР¬ РЎР’РЇР—Р¬',
                      icon: Icons.wifi_tethering_rounded,
                      loading: _checking,
                      onTap: _check,
                    ),
                    if (_health != null) ...[
                      const SizedBox(height: 12),
                      _HealthCard(health: _health!),
                    ],
                    if (_checkError != null) ...[
                      const SizedBox(height: 12),
                      GlassPanel(
                        radius: 18,
                        borderColor:
                            AtlasColors.danger.withValues(alpha: 0.4),
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Icon(
                              Icons.error_outline_rounded,
                              size: 18,
                              color: AtlasColors.danger,
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                _checkError!,
                                style: AtlasText.bodySoft.copyWith(
                                  color: const Color(0xFFFFB6C3),
                                  fontSize: 13.5,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                    const SizedBox(height: 26),
                    const _SectionLabel('СОПРЯЖЕНИЕ'),
                    const SizedBox(height: 12),
                    GlassPanel(
                      radius: 22,
                      padding: const EdgeInsets.all(14),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text('Введите 6-значный код с компьютера, чтобы связать устройства.',
                              style: AtlasText.bodySoft.copyWith(fontSize: 13.5)),
                          const SizedBox(height: 10),
                          _Field(
                            label: 'КОД',
                            hint: '000000',
                            controller: _pairCode,
                            keyboardType: TextInputType.number,
                            icon: Icons.link_rounded,
                          ),
                          const SizedBox(height: 10),
                          Row(children: [
                            Expanded(child: OutlineButton(
                              label: _pairing ? 'ПОДКЛЮЧАЮ...' : 'ПОДКЛЮЧИТЬ',
                              icon: Icons.phonelink_rounded,
                              loading: _pairing,
                              onTap: _completePairing,
                            )),
                            const SizedBox(width: 10),
                            Expanded(child: OutlineButton(
                              label: 'ОБНОВИТЬ ПАРЫ',
                              icon: Icons.refresh_rounded,
                              onTap: _loadPairings,
                            )),
                          ]),
                          if (_pairStatus != null) ...[
                            const SizedBox(height: 10),
                            Text(_pairStatus!, style: AtlasText.bodySoft.copyWith(color: AtlasColors.cyanSoft, fontSize: 12.5)),
                          ],
                          if (_pairings.isNotEmpty) ...[
                            const SizedBox(height: 10),
                            for (final p in _pairings)
                              Padding(
                                padding: const EdgeInsets.only(bottom: 6),
                                child: Row(children: [
                                  Expanded(child: Text('Пара: ' + ((p['with'] as String?) ?? ''), style: AtlasText.body.copyWith(fontSize: 13.5))),
                                  TextButton(onPressed: () => _deletePairing((p['id'] as String?) ?? ''), child: const Text('Отключить')),
                                ]),
                              ),
                          ],
                          const SizedBox(height: 8),
                          const Divider(height: 1),
                          const SizedBox(height: 10),
                          Text('Общий буфер обмена', style: AtlasText.body.copyWith(fontSize: 14)),
                          const SizedBox(height: 8),
                          Row(children: [
                            Expanded(child: OutlineButton(label: 'ОТПРАВИТЬ', icon: Icons.upload_rounded, onTap: _pushClipboard)),
                            const SizedBox(width: 10),
                            Expanded(child: OutlineButton(label: 'ПОЛУЧИТЬ', icon: Icons.download_rounded, onTap: _pullClipboard)),
                          ]),
                          const SizedBox(height: 10),
                          OutlineButton(label: 'ИНФО О ПК (УДАЛЁННО)', icon: Icons.computer_rounded, onTap: _remoteSysInfo),
                        ],
                      ),
                    ),
                    const SizedBox(height: 18),
                    TextButton(
                      onPressed: _reset,
                      style: TextButton.styleFrom(
                        foregroundColor: AtlasColors.muted,
                        padding: EdgeInsets.zero,
                        alignment: Alignment.centerLeft,
                      ),
                      child: const Text(
                        'Р’Р•Р РќРЈРўР¬ Р’РЎРўР РћР•РќРќР«Р• Р—РќРђР§Р•РќРРЇ',
                        style: TextStyle(
                          fontFamily: 'JetBrainsMono',
                          fontSize: 9.5,
                          letterSpacing: 1.6,
                          color: AtlasColors.muted,
                        ),
                      ),
                    ),
                    const SizedBox(height: 30),
                    Center(
                      child: Text(
                        'ATLAS ANDROID В· $kAppVersion',
                        style: AtlasText.monoSmall.copyWith(
                          color: AtlasColors.faint.withValues(alpha: 0.7),
                          letterSpacing: 2,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              Padding(
                padding: EdgeInsets.fromLTRB(
                  20,
                  8,
                  20,
                  MediaQuery.paddingOf(context).bottom + 14,
                ),
                child: GradientButton(
                  label: 'РЎРћРҐР РђРќРРўР¬',
                  icon: Icons.check_rounded,
                  onTap: _save,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _header(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 8, 20, 8),
      child: Row(
        children: [
          GlassIconButton(
            icon: Icons.arrow_back_rounded,
            label: 'РќР°Р·Р°Рґ',
            onTap: () => Navigator.pop(context),
          ),
          const SizedBox(width: 14),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text('РќРђРЎРўР РћР™РљР', style: AtlasText.label),
              const SizedBox(height: 3),
              Text(
                _dirty ? 'РµСЃС‚СЊ РёР·РјРµРЅРµРЅРёСЏ' : 'РІСЃС‘ СЃРѕС…СЂР°РЅРµРЅРѕ',
                style: AtlasText.monoSmall.copyWith(
                  color: _dirty ? AtlasColors.warn : AtlasColors.faint,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _SectionLabel extends StatelessWidget {
  const _SectionLabel(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Container(
          width: 22,
          height: 1,
          color: AtlasColors.cyan.withValues(alpha: 0.6),
        ),
        const SizedBox(width: 8),
        Text(text, style: AtlasText.label),
      ],
    );
  }
}

class _Field extends StatelessWidget {
  const _Field({
    required this.label,
    required this.hint,
    required this.controller,
    required this.icon,
    this.obscure = false,
    this.trailing,
    this.keyboardType,
  });

  final String label;
  final String hint;
  final TextEditingController controller;
  final IconData icon;
  final bool obscure;
  final Widget? trailing;
  final TextInputType? keyboardType;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 10, 10, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: AtlasText.monoSmall.copyWith(letterSpacing: 1.8)),
          const SizedBox(height: 2),
          Row(
            children: [
              Icon(icon, size: 16, color: AtlasColors.cyan.withValues(alpha: 0.6)),
              const SizedBox(width: 10),
              Expanded(
                child: TextField(
                  controller: controller,
                  obscureText: obscure,
                  keyboardType: keyboardType,
                  autocorrect: false,
                  enableSuggestions: false,
                  style: AtlasText.body.copyWith(fontSize: 14.5),
                  cursorColor: AtlasColors.cyan,
                  decoration: InputDecoration(
                    isDense: true,
                    border: InputBorder.none,
                    hintText: hint,
                    hintStyle: AtlasText.bodySoft.copyWith(
                      color: AtlasColors.faint,
                      fontSize: 14,
                    ),
                    contentPadding: const EdgeInsets.symmetric(vertical: 8),
                  ),
                ),
              ),
              if (trailing != null) trailing!,
            ],
          ),
        ],
      ),
    );
  }
}

class _HealthCard extends StatelessWidget {
  const _HealthCard({required this.health});

  final HealthInfo health;

  @override
  Widget build(BuildContext context) {
    final ok = health.healthy;
    final color = ok ? AtlasColors.mint : AtlasColors.warn;
    return GlassPanel(
      radius: 18,
      borderColor: color.withValues(alpha: 0.36),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(
                ok ? Icons.check_circle_rounded : Icons.warning_amber_rounded,
                size: 18,
                color: color,
              ),
              const SizedBox(width: 9),
              Text(
                ok ? 'РЎР•Р Р’Р•Р  Р”РћРЎРўРЈРџР•Рќ' : 'РЎР•Р Р’Р•Р  РћРўР’Р•Р§РђР•Рў, РќРћвЂ¦',
                style: AtlasText.monoStrong.copyWith(color: color, fontSize: 9.5),
              ),
            ],
          ),
          const SizedBox(height: 10),
          _line('Р±Р°Р·Р° РґР°РЅРЅС‹С…', health.databaseOk ? 'ok' : 'РѕС€РёР±РєР°',
              health.databaseOk),
          const SizedBox(height: 4),
          _line(
            'РјРѕРґРµР»СЊ',
            health.model.isEmpty
                ? 'РЅРµРёР·РІРµСЃС‚РЅР°'
                : '${health.model} В· ${health.modelReady ? 'РіРѕС‚РѕРІР°' : 'РЅРµ РіРѕС‚РѕРІР°'}',
            health.modelReady && health.model.isNotEmpty,
          ),
          if (health.error != null) ...[
            const SizedBox(height: 8),
            Text(
              health.error!,
              style: AtlasText.monoSmall.copyWith(
                color: AtlasColors.danger,
                height: 1.5,
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _line(String label, String value, bool ok) {
    return Row(
      children: [
        Text(
          '$label: ',
          style: AtlasText.monoSmall.copyWith(color: AtlasColors.muted),
        ),
        Flexible(
          child: Text(
            value,
            overflow: TextOverflow.ellipsis,
            style: AtlasText.monoSmall.copyWith(
              color: ok ? AtlasColors.textSoft : AtlasColors.warn,
            ),
          ),
        ),
      ],
    );
  }
}


