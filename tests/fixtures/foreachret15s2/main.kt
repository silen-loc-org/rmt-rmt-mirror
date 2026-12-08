fun parse(header: String?): Map<String, String?> {
    val parsed = mutableMapOf<String, String?>()
    header?.split(",")?.forEach { token ->
        val name = token.substringBefore('=').trim()
        if (name.isEmpty()) return@forEach
        val value = token.substringAfter('=', "").trim()
        parsed[name] = value.ifEmpty { null }
    }
    return parsed
}

fun main() {
    println(parse("a=1,b,=c"))
}
