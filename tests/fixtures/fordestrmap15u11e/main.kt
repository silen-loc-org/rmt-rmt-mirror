// A `for` over HashMap, LinkedHashMap and TreeMap values: kotlinc casts the map to `Map` for the inline
// `Map.iterator()` (`entrySet().iterator()`), and reads each `Map.Entry` component inline.
fun sum(m: HashMap<Int, Int>): Int {
    var total = 0
    for ((k, v) in m) total += k * v
    return total
}

fun keys(m: LinkedHashMap<String, Int>): String {
    var out = ""
    for ((k, _) in m) out += k
    return out
}

fun values(m: java.util.TreeMap<String, Int>) {
    for ((_, v) in m) println(v)
}

fun entries(m: HashMap<Int, String>) {
    for (e in m) println(e.value)
}

fun main() {
    println(sum(hashMapOf(3 to 4, 5 to 6)))
    println(keys(linkedMapOf("x" to 1, "y" to 2)))
    val tree = java.util.TreeMap<String, Int>()
    tree["q"] = 5
    values(tree)
    entries(hashMapOf(7 to "s"))
}
