import java.net.URLDecoder
import java.nio.charset.StandardCharsets

class Cookie(val name: String, val value: String?)

class Req(val cookies: List<Cookie>) {
    fun cookie(name: String): Cookie? = cookies.find { it.name == name }
}

fun Req.flash(): String? = cookie("flash")?.value
    ?.let { URLDecoder.decode(it, StandardCharsets.UTF_8) }

fun Req.flash2(): String? = cookies.firstOrNull { it.name == "flash" }?.value
    ?.let { URLDecoder.decode(it, StandardCharsets.UTF_8) }

fun main() {
    val r = Req(listOf(Cookie("flash", "a%20b")))
    println(r.flash())
    println(r.flash2())
    println(Req(emptyList()).flash())
}
