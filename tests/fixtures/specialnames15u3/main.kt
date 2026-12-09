// Built-in members whose JVM name differs from their Kotlin name: `removeAt` is `remove(int)`, `get` of a
// `CharSequence` is `charAt`, `length`, `size`, `keys`, `values`, `entries`, `name` and `ordinal` are methods.
enum class Color { RED, GREEN }

fun main() {
    val ml: MutableList<Int> = mutableListOf(1, 2, 3)
    println(ml.removeAt(0))
    val sb = StringBuilder("hello")
    println(sb.length)
    println(sb[1])
    val cs: CharSequence = "xyz"
    println(cs.length)
    println(cs[2])
    val ms: MutableMap<String, Int> = hashMapOf("a" to 1)
    println(ms.size)
    println(ms.keys)
    println(ms.values)
    println(ms.entries)
    val hm = HashMap<String, Int>()
    hm["k"] = 2
    println(hm.size)
    println(hm.keys)
    println(Color.GREEN.name)
    println(Color.GREEN.ordinal)
    println(RuntimeException("boom").message)
}
