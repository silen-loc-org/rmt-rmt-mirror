// Nested ?.let / ?: chains: safe calls on a linked structure, takeIf and trim on String?, a three-step elvis chain.
class Node(val name: String, val next: Node?, val weight: Int?)

fun lookup(m: Map<String, Node>, k: String): Int {
    return m[k]?.next?.let { n -> n.weight?.let { it * 2 } ?: n.name.length } ?: -1
}

fun parseAll(xs: List<String?>): Int {
    var acc = 0
    for (s in xs) {
        acc += s?.trim()?.takeIf { it.isNotEmpty() }?.toIntOrNull()?.let { it + 100 } ?: 1
    }
    return acc
}

fun main() {
    val tail = Node("tail", null, 7)
    val mid = Node("mid", tail, null)
    val head = Node("head", mid, 3)
    val m = mapOf("h" to head, "m" to mid, "t" to tail)
    println(lookup(m, "h"))
    println(lookup(m, "m"))
    println(lookup(m, "t"))
    println(lookup(m, "zz"))
    println(parseAll(listOf("5", null, " ", "x", " 12 ")))
    val name: String? = null
    val len = name?.length ?: head.next?.name?.length ?: -5
    println(len)
    val deep = head.next?.next?.next?.weight ?: 0
    println(deep)
    println(head.next?.next?.weight?.plus(1) ?: 0)
    println(listOf(head, mid, tail).mapNotNull { it.next?.weight })
    println(m["h"]?.weight?.takeIf { it > 2 }?.let { "heavy $it" } ?: "light")
}
