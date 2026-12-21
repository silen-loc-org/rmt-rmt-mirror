val prop = arrayOf("p", "q")

fun paramCopy(d: Array<String>): Int {
    val e = d.copyOf()
    return e.size
}

fun annCopy(): Int {
    val ann = String::class.java.annotations
    val e = ann.copyOf()
    return e.size
}

fun main() {
    val d = arrayOf("a", "b")
    val e = d.copyOf()
    println(e.size)
    println(e[0])
    println(paramCopy(d))
    val p = prop.copyOf()
    println(p.size)
    println(annCopy())
    val ints = intArrayOf(1, 2, 3)
    val i = ints.copyOf()
    println(i.size)
    val n = d.copyOf(3)
    println(n.size)
    val g = d.copyOfRange(0, 1)
    println(g.size)
    val r = ints.copyOfRange(1, 3)
    println(r[0])
}
