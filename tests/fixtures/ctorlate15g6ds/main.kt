package p

import java.nio.charset.Charset
import java.util.Locale.ROOT

class CT(val value: String, val directives: List<Pair<String, String>>)

fun text(value: String, charset: Charset? = Charsets.UTF_8) = CT(value, listOfNotNull(charset?.let {
    "charset" to charset.name().lowercase(ROOT)
}))

fun two(a: String, xs: List<String>) = CT(a, xs.map { it to it })
