import 'dart:io';

/// Запускает HTTP-сервер на 0.0.0.0:8080.
/// По GET /?cmd=<name> приходит команда (например, power, volume_up).
/// Колбэк вызывается для каждой команды.
void startTvControlServer(void Function(String command) onCommand) {
  HttpServer.bind(InternetAddress.anyIPv4, 8080).then((server) {
    server.listen((request) async {
      final uri = request.uri;
      if (uri.queryParameters['cmd'] != null) {
        final cmd = uri.queryParameters['cmd']!;
        onCommand(cmd);
        request.response.statusCode = 200;
        request.response.write('OK');
        await request.response.close();
      }
    });
  });
}
