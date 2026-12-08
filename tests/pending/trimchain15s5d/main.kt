class Credentials(val user: String, val password: String)

fun basic(value: String): Credentials? =
    value.trim()
        .takeIf { it.startsWith("Basic") }
        ?.substringAfter("Basic")
        ?.trim()
        ?.split(":", ignoreCase = false, limit = 2)
        ?.takeIf { it.size == 2 }
        ?.let { Credentials(it[0], it[1]) }

fun main() {
    println(basic("Basic a:b")?.user)
}
