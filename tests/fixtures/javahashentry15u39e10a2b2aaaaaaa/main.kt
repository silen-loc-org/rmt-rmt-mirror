import java.util.HashMap

fun entryHash(m: HashMap<String, Int>): Int {
    var total = 0
    for (e in m.entries) {
        total += e.value.hashCode()
    }
    return total
}

fun main() {
    val m = HashMap<String, Int>()
    m["a"] = 1
    m["b"] = 2
    println(entryHash(m))
}
