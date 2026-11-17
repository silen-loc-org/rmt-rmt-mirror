enum class SameSite {
    Strict, Lax, None
}

fun parse(text: String): SameSite? = try {
    SameSite.valueOf(text)
} catch (_: IllegalArgumentException) {
    null
}

fun names(): Array<SameSite> = SameSite.values()

fun main(args: Array<String>) {
    println(parse("Lax"))
    println(names().size)
}
