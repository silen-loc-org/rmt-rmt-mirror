// Nullability: elvis, safe calls, !!, scope functions, smart casts, and platform values.
class Node(val value: String, var next: Node? = null)

fun lengthOrZero(s: String?): Int = s?.length ?: 0

fun lastValue(n: Node?): String? {
    var cur = n
    while (cur?.next != null) cur = cur.next
    return cur?.value
}

fun main() {
    println(lengthOrZero(null) + lengthOrZero("abcd"))
    val chain = Node("a", Node("b", Node("c")))
    println(lastValue(chain))
    println(lastValue(null) ?: "none")
    val maybe: String? = System.getProperty("rmt.sweep.absent")
    println(maybe?.uppercase())
    println(maybe == null)
    val fromJava: String = System.getProperty("line.separator") ?: "?"
    println(fromJava.length)
    val n: Node? = chain.next
    val v = n?.let { it.value + "!" }?.also { println("also $it") }
    println(v)
    println(chain.next?.next?.next?.value ?: "end")
    val built = StringBuilder().apply {
        append("x")
        append(1)
    }.toString()
    println(built)
    println(with(chain) { value.repeat(3) })
    println(run { val t = chain.value; t.length })
    val parsed: Int? = "12x".toIntOrNull()
    println(parsed ?: -1)
    val s: Any = "smart"
    if (s is String && s.length > 3) println(s.substring(1))
    val opt: String? = if (parsed == null) "fallback" else null
    println(opt!!.length)
    try {
        println(maybe!!.length)
    } catch (e: NullPointerException) {
        println("npe caught")
    }
    println(chain.next!!.next!!.value)
}
