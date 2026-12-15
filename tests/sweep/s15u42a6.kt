// Generic and concrete HashMap subclasses: their inherited collection getters (`getValues`, `getKeys`,
// `getEntries`) carry the substituted, erased generic signature (row 15u42a6).
class M<K, V> : HashMap<K, V>()

class S : HashMap<String, Int>()

fun main() {
    val m = M<String, Int>()
    m["a"] = 1
    m["b"] = 2
    println(m.keys.sorted())
    println(m.values.sum())
    println(m.size)
    val s = S()
    s["x"] = 10
    println(s.entries.map { it.key + it.value })
    println(s.keys.toList())
}
