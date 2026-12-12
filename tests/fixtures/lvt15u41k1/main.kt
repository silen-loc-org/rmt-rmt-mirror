class Registry {
    private val entries = LinkedHashMap<String, Int>()

    fun register(name: String): Int {
        val id = entries.getOrPut(name) { entries.size + 1 }
        return id
    }

    fun first(xs: List<Int>): Int {
        val v = xs.first { it > 1 }
        return v
    }

    fun let1(s: String): Int {
        val v = s.let { 1 }
        return v
    }

    fun ref(m: MutableMap<String, String>): String {
        val v = m.getOrPut("a") { "x" }
        return v
    }
}

fun main() {
    println(Registry().register("a"))
    println(Registry().first(listOf(1, 2)))
    println(Registry().let1("q"))
    println(Registry().ref(mutableMapOf()))
}
