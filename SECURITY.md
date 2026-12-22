# Política de seguridad

RH Salud maneja datos personales sensibles —plantilla, carnets y salarios— que
viven solo en la PC de cada usuario, en una base SQLite local. Este
repositorio público nunca contiene datos reales, solo código y datos ficticios
de prueba.

## Reportar una vulnerabilidad

Si encuentras un fallo de seguridad, **no abras un issue público** con los
detalles. Escríbele en privado al mantenedor a través de su perfil de GitHub,
[@willljp93](https://github.com/willljp93), describiendo el problema y cómo
reproducirlo con datos ficticios.

Nunca incluyas datos reales de trabajadores en un reporte, una captura o un
archivo adjunto.

## Alcance

- Autenticación local con roles Administrador y Solo lectura; contraseñas con
  hash fuerte (Argon2), nunca en claro.
- El permiso de exportar de un usuario de solo lectura lo decide un
  administrador, usuario por usuario.
- Sin nube ni telemetría: la app trabaja sin conexión. Un futuro servidor web
  local, si llega, será opcional, apagado por defecto y solo para la red local.
- Las dependencias se revisan con Dependabot y el CI compila con Clippy en
  modo estricto.

## Versiones con soporte

Solo la última versión publicada recibe correcciones de seguridad.
