class Registry {
    private val entries = LinkedHashMap<String, Int>()

    fun register(name: String): Int {
        val id = entries.getOrPut(name) { entries.size + 1 }
        return id
    }
}

fun parse(text: String): Pair<String, String> {
    val (whole, frac) = text.split('.').let { it[0] to it.getOrElse(1) { "0" } }
    return Pair(whole, frac)
}

fun main() {
    println(Registry().register("a"))
    println(parse("1.2"))
}
