import java.net.URLDecoder

class Cred(val user: String, val password: String)

fun cred(info: String): Cred? {
    if (info.isEmpty()) return null
    val parts = info.split(":", limit = 2)
    return Cred(
        user = URLDecoder.decode(parts[0], "UTF-8"),
        password = URLDecoder.decode(parts.getOrElse(1) { "" }, "UTF-8")
    )
}

fun main() {
    println(cred("a:b")?.password)
}
