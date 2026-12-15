import java.util.TreeMap

// `hashCode()` of a platform `Int!` entry value read from a Java map's `entries` in a `for` loop (row 15u39e10a2b2aaaaaaa):
// `checkcast Integer; invokevirtual Object.hashCode`. The Kotlin map's erased `Int` keeps `Number` (`LinkedHashMap`).
fun javaSum(m: HashMap<String, Int>): Int {
    var total = 0
    for (e in m.entries) {
        total += e.value.hashCode()
    }
    return total
}

fun kotlinSum(m: LinkedHashMap<String, Int>): Int {
    var total = 0
    for (e in m.entries) {
        total += e.value.hashCode()
    }
    return total
}

fun treeSum(m: TreeMap<String, Long>): Long {
    var total = 0L
    for (e in m.entries) {
        total += e.value.hashCode().toLong()
    }
    return total
}

fun main() {
    val h = HashMap<String, Int>()
    h["a"] = 1
    h["b"] = 2
    h["c"] = -7
    println(javaSum(h))
    val l = LinkedHashMap<String, Int>()
    l["x"] = 10
    l["y"] = 20
    println(kotlinSum(l))
    val t = TreeMap<String, Long>()
    t["p"] = 5L
    t["q"] = 6000000000L
    println(treeSum(t))
}
