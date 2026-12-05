import java.time.Instant

fun f(s: String): Instant? = if (s.isEmpty()) null else Instant.parse(s)

fun String?.a(): Instant? = this?.let { f(it) }

fun String?.b(): Instant? = this?.let { listOf(it).firstOrNull()?.let { f(it) } }

fun String?.c(): Any? = this?.let { runCatching { f(it) }.getOrNull() }

fun String?.d(): String? = this?.let { it.trim() }

fun String?.parsed(): Instant? =
    this?.let { runCatching { Instant.parse(it) }.getOrNull() }

fun main() {
    println("2020-01-01T00:00:00Z".parsed())
    println("x".parsed())
    println(" y ".d() + "".a() + null.b() + "z".c())
}
